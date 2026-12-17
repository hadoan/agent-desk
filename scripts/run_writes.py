"""Time enqueue, worker once and review on two isolated offline archives."""

import argparse
import hashlib
import json
import shutil
import sqlite3
import statistics
import tempfile
from contextlib import closing
from pathlib import Path
from uuid import UUID

if __package__:
    from . import inbox, large_ledger, run_search, search
    from .cold import CANDIDATE, call, versions
else:
    import inbox
    import large_ledger
    import run_search
    import search
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.15/agentdesk.exe").resolve()
DECISIONS = run_search.DECISIONS


def reader(root):
    uri = (root / "desk.sqlite").as_uri() + "?mode=ro"
    return closing(sqlite3.connect(uri, uri=True))


def archive(root, revision):
    # Hash every original record and field including ledger entries and holds.
    # A rewritten original at a newer revision disappears from this digest.
    digest = hashlib.sha256()
    with reader(root) as db:
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        for table, key in [
            ("workspace_records", "position,record_id"),
            ("workspace_fields", "field"),
        ]:
            for row in db.execute(
                f"SELECT kind,{key},payload,revision FROM {table}"
                f" WHERE slug='large' AND revision<=? ORDER BY kind,{key}",
                (revision,),
            ):
                digest.update(json.dumps(row).encode())
    return digest.digest()


def check_write(root, counts, base, rid, key, step, history=False):
    # No scheduler is running. Each process exits before this read-only check.
    # The worker commits running and succeeded in separate transactions.
    with reader(root) as db:
        version, used, idle, safe, current = db.execute(
            """SELECT version,json_extract(snapshot,'$.data.used'),idle,task_safe,counts
               FROM spaces JOIN workspace_layout USING(slug) WHERE slug='large'"""
        ).fetchone()
        assert version == base + step and safe and idle == (step >= 3)
        assert used == counts["keys"] + 1
        audit = db.execute(
            """SELECT version,actor,action FROM audit
               WHERE slug='large' AND version>? ORDER BY version""",
            (base,),
        ).fetchall()
        assert (
            audit
            == [
                (base + 1, "owner", "start"),
                (base + 2, "worker", "running"),
                (base + 3, "worker", "succeeded"),
                (base + 4, "owner", "decide"),
            ][:step]
        )
        records = {
            (kind, position, record_id, rev): json.loads(raw)
            for kind, position, record_id, rev, raw in db.execute(
                """SELECT kind,position,record_id,revision,payload FROM workspace_records
                   WHERE slug='large' AND revision>?""",
                (base,),
            )
        }
        fields = {
            (kind, field, rev): json.loads(raw)
            for kind, field, rev, raw in db.execute(
                """SELECT kind,field,revision,payload FROM workspace_fields
                   WHERE slug='large' AND revision>?""",
                (base,),
            )
        }
    if history and step == 4:
        evidence = fields.pop(("draft_history", rid, version))
        record = records[("runs", counts["runs"], rid, version)]
        assert (
            evidence["id"] == rid and evidence["fingerprint"] == record["fingerprint"]
        )
        assert evidence["revisions"] == []
        assert evidence["review"]["actor"] == "owner"
        assert evidence["review"]["decision"] == record["decision"]
    actual = json.loads(current)
    if history:
        assert actual.pop("draft_history", 0) == counts["keys"] + int(step == 4)
    updated = counts.copy()
    for kind, *_ in [*records, *fields]:
        updated[kind] += 1
    assert updated == actual
    run = records.pop(("runs", counts["runs"], rid, version))
    assert run["id"] == rid and run["task"] == run_search.TASK
    assert fields.pop(("bindings", rid, base + 1)) == "brief"
    assert fields.pop(("context_notes", rid, base + 1)) == {}
    pin = fields.pop(("pins", rid, base + 1))
    request_hash, bound = fields.pop(("keys", key, base + 1))
    assert bound == rid and len(bytes.fromhex(request_hash)) == 32
    if step == 1:
        assert run["status"] == "queued" and run["attempt"] == 0
    else:
        attempt = records.pop(("attempts", counts["attempts"], "", base + 3))
        assert attempt["run"] == rid and attempt["skill_digest"] == pin
        assert fields.pop(("leases", rid, base + 2)) == attempt["started"] + 30
        assert run["status"] == "succeeded" and attempt["outcome"] == "succeeded"
        if step == 3:
            assert run["decision"] == "pending"
        else:
            assert fields.pop(("deciders", rid, version)) == "owner"
    assert not fields and not records
    return run, updated


def cycle(client, base, counts, index, decision):
    key = f"write-{index}"
    request = (
        "run",
        "start",
        "--agent",
        run_search.AGENT,
        "--task",
        run_search.TASK,
        "--runtime",
        "demo",
        "--key",
        key,
    )
    started, enqueue_ms = call(*client, *request)
    rid = started["id"]
    assert UUID(rid).version == 4
    history = client[0] == CANDIDATE
    queued, _ = check_write(client[1], counts, base, rid, key, 1, history)
    result, worker_ms = call(*client, "worker", "once")
    assert result == {"id": rid, "status": "succeeded"}
    draft, _ = check_write(client[1], counts, base, rid, key, 3, history)
    assert queued["input"] == draft["input"]
    reply, decision_ms = call(
        *client,
        "action",
        "decide",
        f"id={rid}",
        f"fingerprint={draft['fingerprint']}",
        f"decision={decision}",
    )
    assert reply == {"ok": True}
    reviewed, updated = check_write(client[1], counts, base, rid, key, 4, history)
    assert reviewed == dict(draft, decision=decision)
    if index == 0:
        assert call(*client, *request)[0] == started
        assert versions(client[1])[1] == base + 4
    return reviewed, updated, (enqueue_ms, worker_ms, decision_ms)


def measure(pair, control):
    schemas = (11, 11 if control else 12)
    for (cli, root), schema, version in zip(
        pair, schemas, ("0.1.15", "0.1.15" if control else "0.1.23"), strict=True
    ):
        info, _ = call(cli, root, "doctor")
        assert (info["version"], info["schema"], info["health"]) == (
            version,
            schema,
            "ok",
        )
        assert versions(root) == (schema, 2)
        call(cli, root, "resume")
        assert versions(root) == (schema, 3)
    with reader(pair[0][1]) as db:
        counts = json.loads(
            db.execute(
                "SELECT counts FROM workspace_layout WHERE slug='large'"
            ).fetchone()[0]
        )
    assert counts["attempts"] == 11003 and counts["keys"] == 0
    first = archive(pair[0][1], 3)
    assert archive(pair[1][1], 3) == first
    samples = {kind: [[], []] for kind in ("enqueue", "worker once", "decision")}
    runs = [[], []]
    revision = 3
    for i, decision in enumerate(DECISIONS):
        sizes = []
        for side in (i % 2, 1 - i % 2):
            run, updated, times = cycle(pair[side], revision, counts, i, decision)
            runs[side].append(run)
            sizes.append(updated)
            if i:
                for sample, t in zip(samples.values(), times, strict=True):
                    sample[side].append(t)
        assert sizes[0] == sizes[1]
        counts = sizes[0]
        revision += 4
    results = []
    for client, schema, reviewed in zip(pair, schemas, runs, strict=True):
        assert archive(client[1], 3) == first
        reply, _ = call(*client, *run_search.QUERY)
        assert reply["runs"] == reviewed[::-1]
        ids = [run["id"] for run in reviewed]
        results.append(run_search.canonical(reply, ids, DECISIONS))
        run_search.detail(client, reply)
        assert call(*client, "worker", "once")[0] == "idle"
        assert versions(client[1]) == (schema, revision)
    assert results[0] == results[1]
    historical = inbox.identical(pair, "search", search.PROBE)
    large_ledger.check(historical, "search", search.PROBE)
    for kind, times in samples.items():
        print(
            kind,
            "baseline and control median ms"
            if control
            else "baseline and candidate median ms",
            *(round(statistics.median(t), 1) for t in times),
        )
    print(
        "PASS exact changed rows, counts, audit, replay, lease, completion and decision"
    )
    print(
        "PASS archive digest, spending, cold search, skill and attempt parity, idle restart"
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.15 on both copies."
    )
    control = parser.parse_args().control
    with tempfile.TemporaryDirectory(prefix="desk-run-writes-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        run_search.seed(baseline, BASELINE, "0.1.15")
        shutil.copytree(baseline, candidate)
        measure(
            ((BASELINE, baseline), (BASELINE if control else CANDIDATE, candidate)),
            control,
        )
