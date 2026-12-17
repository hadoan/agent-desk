"""Compare offline schedule, cancellation, draft edit and workflow writes."""

import argparse
import hashlib
import json
import shutil
import sqlite3
import statistics
import tempfile
import time
from contextlib import closing
from pathlib import Path
from uuid import UUID

if __package__:
    from . import inbox, large_ledger, run_search, run_writes, search
    from .cold import CANDIDATE, call, versions
else:
    import inbox
    import large_ledger
    import run_search
    import run_writes
    import search
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.16/agentdesk.exe").resolve()
STAGES = ("scheduled", "cancel", "edit", "flow_create", "flow_advance", "flow_cancel")
STEPS = [
    dict(id="gate", actor="owner", title="Review", gate=True),
    dict(
        id="join", actor="owner", title="Collect", after=["gate"], automation="collect"
    ),
    dict(id="hold", actor="owner", title="Wait for release", after=["join"]),
]
EDIT = "Revised offline draft · Straße"


def prepare(root):
    run_search.seed(root, BASELINE, "0.1.16", 12)
    call(BASELINE, root, "resume")
    digest = run_writes.archive(root, 3)
    started, _ = call(
        BASELINE,
        root,
        "run",
        "start",
        "--agent",
        run_search.AGENT,
        "--task",
        run_search.TASK,
        "--runtime",
        "demo",
        "--key",
        "prior",
    )
    done, _ = call(BASELINE, root, "worker", "once")
    assert done == dict(started, status="succeeded")
    result, _ = call(BASELINE, root, *run_search.QUERY)
    assert result["runs"][0]["decision"] == "pending"
    prior = run_search.detail((BASELINE, root), result)
    return digest, prior


def schedule(root):
    # Each trial starts from the same resumed archive after one draft. Simulate
    # waking up just after an interval slot without changing the system clock.
    due = int(time.time()) - 10
    call(
        BASELINE,
        root,
        "action",
        "schedule",
        "id=fixture",
        f"agent={run_search.AGENT}",
        f"task={run_search.TASK}",
        "enabled=true",
        "time=00:00",
        "zone=UTC",
        f"rule=interval:1440:{due}",
    )
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        changed = db.execute(
            """UPDATE workspace_fields SET payload=?
               WHERE slug='large' AND kind='due' AND field='fixture' AND payload=?""",
            (str(due), str(due + 86400)),
        )
        assert changed.rowcount == 1
        db.commit()
        counts = db.execute(
            "SELECT counts FROM workspace_layout WHERE slug='large'"
        ).fetchone()[0]
    return due, json.loads(counts)


def changed(root, stage, counts):
    version = 8 + STAGES.index(stage)
    actor = "scheduler" if stage == "scheduled" else "owner"
    with run_writes.reader(root) as db:
        head = db.execute(
            """SELECT version,json_extract(snapshot,'$.data.used'),idle,paused,counts
               FROM spaces JOIN workspace_layout USING(slug) WHERE slug='large'"""
        ).fetchone()
        assert head[:4] == (version, 2, 0, 0) and json.loads(head[4]) == counts
        audit = db.execute(
            "SELECT actor,action,at FROM audit WHERE slug='large' AND version=?",
            (version,),
        ).fetchall()
        assert len(audit) == 1 and audit[0][:2] == (actor, stage)
        records = {
            (kind, position, record_id): json.loads(raw)
            for kind, position, record_id, raw in db.execute(
                """SELECT kind,position,record_id,payload FROM workspace_records
                   WHERE slug='large' AND revision=?""",
                (version,),
            )
        }
        fields = {
            (kind, field): json.loads(raw)
            for kind, field, raw in db.execute(
                """SELECT kind,field,payload FROM workspace_fields
                   WHERE slug='large' AND revision=?""",
                (version,),
            )
        }
    if stage != "scheduled" and not (stage == "edit" and counts.get("draft_history")):
        assert not fields
    return records, fields, audit[0][2]


def check_writes(client, due, counts, prior, times):
    root = client[1]
    reply, times["scheduled"] = call(*client, "worker", "once")
    assert reply == "scheduled"
    for kind in ("runs", "scheduled", "bindings", "context_notes", "keys", "pins"):
        counts[kind] += 1
    records, fields, at = changed(root, "scheduled", counts)
    rid = records.pop(("scheduled", 0, ""))
    assert UUID(rid).version == 4
    queued = records.pop(("runs", 10001, rid))
    assert not records and queued["id"] == rid and queued["status"] == "queued"
    assert due <= queued["created"] == at < due + 300
    assert queued["agent"] == run_search.AGENT and queued["task"] == run_search.TASK
    draft = prior["runs"][0]
    assert queued["input"] == draft["input"]
    assert fields.pop(("due", "fixture")) == due + 86400
    assert fields.pop(("bindings", rid)) == "brief"
    assert fields.pop(("pins", rid)) == prior["attempts"][0]["skill_digest"]
    assert fields.pop(("context_notes", rid)) == {}
    key_hash, bound = fields.pop(("keys", f"schedule:fixture:2:{due}"))
    assert bound == rid and len(bytes.fromhex(key_hash)) == 32 and not fields
    reply, times["cancel"] = call(*client, "action", "cancel", f"id={rid}")
    assert reply == {"ok": True}
    cancelled = dict(queued, status="cancelled")
    assert changed(root, "cancel", counts)[0] == {("runs", 10001, rid): cancelled}
    reply, times["edit"] = call(
        *client,
        "action",
        "edit",
        f"id={draft['id']}",
        f"text={EDIT}",
        "destination=Owner review",
        f"fingerprint={draft['fingerprint']}",
    )
    assert reply == {"ok": True}
    if client[0] == CANDIDATE:
        counts["draft_history"] = 1
    records, fields, at = changed(root, "edit", counts)
    edited = records.pop(("runs", 10000, draft["id"]))
    if client[0] == CANDIDATE:
        assert fields.pop(("draft_history", draft["id"])) == {
            "id": draft["id"],
            "fingerprint": edited["fingerprint"],
            "revisions": [
                dict(
                    text=draft["text"],
                    destination=draft["destination"],
                    fingerprint=draft["fingerprint"],
                    decision="pending",
                    edited_at=at,
                    editor="owner",
                )
            ],
        }
        assert not fields
    assert not records and edited["fingerprint"] != draft["fingerprint"]
    assert len(bytes.fromhex(edited["fingerprint"])) == 32
    assert edited == dict(
        draft,
        text=EDIT,
        destination="Owner review",
        expires=at + 86400,
        fingerprint=edited["fingerprint"],
    )
    return cancelled, edited


def workflow(client, counts, times):
    reply, times["flow_create"] = call(
        *client,
        "action",
        "flow_create",
        "name=Local review",
        "steps=" + json.dumps(STEPS),
    )
    assert reply == {"id": "flow-1", "revision": 1}
    counts["flows"] += 1

    def flow(stage):
        records, _, _ = changed(client[1], stage, counts)
        assert len(records) == 1
        return records["flows", 0, "flow-1"]

    created = flow("flow_create")
    assert [s["status"] for s in created["steps"]] == ["ready", "waiting", "waiting"]
    reply, times["flow_advance"] = call(
        *client,
        "action",
        "flow_advance",
        "id=flow-1",
        "revision=1",
        "step=gate",
        "decision=approve",
        "evidence=Verified",
    )
    assert reply == {"id": "flow-1", "revision": 2, "status": "active"}
    active = flow("flow_advance")
    gate, join, hold = active["steps"]
    assert gate["status"] == "done" and gate["recorded_by"] == "owner"
    assert gate["evidence"] == "Verified" and gate["updated"] == join["updated"] > 0
    assert join["status"] == "done" and join["recorded_by"] == "local-rule"
    evidence = json.dumps(["Verified", gate["updated"], "owner"], separators=(",", ":"))
    digest = hashlib.sha256(evidence.encode()).hexdigest()
    assert join["evidence"] == f"gate · {digest}" and hold["status"] == "ready"
    reply, times["flow_cancel"] = call(
        *client, "action", "flow_cancel", "id=flow-1", "revision=2"
    )
    assert reply == {"id": "flow-1", "revision": 3, "status": "cancelled"}
    assert flow("flow_cancel") == dict(active, revision=3, status="cancelled")
    # Verify the full graph across versions after checking time-dependent evidence.
    gate["updated"] = join["updated"] = 0
    join["evidence"] = ""
    return created, active


def cycle(client, due, counts, digest, prior):
    times = {}
    cancelled, edited = check_writes(client, due, counts, prior, times)
    graph = workflow(client, counts, times)
    assert call(*client, "worker", "once")[0] == "idle"
    assert versions(client[1]) == (12, 13)
    assert run_writes.archive(client[1], 3) == digest
    reply, _ = call(*client, *run_search.QUERY)
    assert (
        reply["runs"] == [cancelled, edited] and reply["attempts"] == prior["attempts"]
    )
    detail, _ = call(*client, "action", "state", "view=run", f"record={edited['id']}")
    assert detail == dict(
        prior,
        runs=[edited],
        used=2,
        window=dict(prior["window"], token=reply["window"]["token"]),
    )
    reply["runs"] = [
        dict(cancelled, id="", created=0),
        dict(edited, expires=0, fingerprint=""),
    ]
    return times, (reply, graph)


def compare(directory, control):
    seed = directory / "seed"
    digest, prior = prepare(seed)
    cli = BASELINE if control else CANDIDATE
    samples = {stage: [[], []] for stage in STAGES}
    for i in range(7):
        with tempfile.TemporaryDirectory(dir=directory) as trial:
            left = Path(trial) / "baseline"
            right = Path(trial) / "candidate"
            shutil.copytree(seed, left)
            due, counts = schedule(left)
            shutil.copytree(left, right)
            pair = ((BASELINE, left), (cli, right))
            info, _ = call(cli, right, "doctor")
            assert info["version"] == ("0.1.16" if control else "0.1.23")
            assert info["health"] == "ok" and versions(right) == versions(left) == (
                12,
                7,
            )
            replies = []
            for side in (i % 2, 1 - i % 2):
                times, reply = cycle(pair[side], due, counts.copy(), digest, prior)
                replies.append(reply)
                if i:
                    for key in STAGES:
                        samples[key][side].append(times[key])
            assert replies[0] == replies[1]
            if i == 6:
                historical = inbox.identical(pair, "search", search.PROBE)
                large_ledger.check(historical, "search", search.PROBE)
    for stage, times in samples.items():
        print(
            stage,
            "baseline and control median ms"
            if control
            else "baseline and candidate median ms",
            *(round(statistics.median(t), 1) for t in times),
        )
    print(
        "PASS schedule, next slot, cancellation, draft edit, gate, join and flow cancellation"
    )
    print(
        "PASS changed rows, audit, manifest, archive digest, spending, evidence and cold restart"
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.16 on both copies."
    )
    with tempfile.TemporaryDirectory(prefix="desk-transitions-") as directory:
        compare(Path(directory).resolve(), parser.parse_args().control)
