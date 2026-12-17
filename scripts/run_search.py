"""Compare resident global search after offline demo runs and human decisions."""

import argparse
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
    from . import inbox, large_ledger, search, unread
    from .cold import CANDIDATE, call, versions
else:
    import inbox
    import large_ledger
    import search
    import unread
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.14/agentdesk.exe").resolve()
AGENT = "offline-producer"
TASK = "runprobe"
DECISIONS = ["changes"] + ["approved", "rejected", "changes"] * 2
QUERY = unread.command("search", f"query={TASK}")


def seed(root, source=BASELINE, version="0.1.14", schema=11):
    """Build a paused, normalized history. Only the new demo role will dispatch."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(source, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == (version, schema, "ok")
    call(source, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        raw = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[0]
        state = json.loads(raw)
        large_ledger.populate(state)
        data = state["data"]
        # The archive has a live manual handoff for cpo. Use an independent
        # producer with no connection, schedule or pending run.
        agent = next(a for a in data["agents"] if a["id"] == "cpo")
        data["agents"].append(dict(agent, id=AGENT, name=AGENT, runtime="demo"))
        data["tasks"].append(
            dict(data["tasks"][0], id=TASK, title="Offline proof", owner=AGENT)
        )
        assert not state["due"] and not any(s["enabled"] for s in data["schedules"])
        for message in data["messages"]:
            message["ack"] = message["id"] in unread.ACKED
        data["messages"][6788]["text"] += " Straße ΛΟΣ ĐIỆN %_"
        note = dict(
            scope="workspace", source="fixture", confidence="high", pinned=False
        )
        data["notes"].extend(
            [
                dict(
                    note,
                    id="masked",
                    status="active",
                    text="password=" + "synthetic-only-marker",
                ),
                dict(note, id="hidden", status="deleted", text="retired-only-marker"),
            ]
        )
        raw = json.dumps(state, separators=(",", ":"), ensure_ascii=False)
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    call(source, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts, paused, idle = db.execute(
            "SELECT counts,paused,idle FROM workspace_layout WHERE slug='large'"
        ).fetchone()
        counts = json.loads(counts)
        assert paused and idle and counts["tasks"] == 1001
        assert (
            counts["entries"] == 40000 and counts["runs"] == counts["messages"] == 10000
        )
    print(
        "1,001 tasks, 10,000 messages, 10,000 runs, 40,000 charges,",
        len(raw.encode()),
        "source bytes",
    )


def wait_for_draft(root, expected_schema, revision):
    # Wait outside the broker without warming or replacing its search cache.
    # A successful run advances the revision at enqueue, lease and completion.
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        schema, current = versions(root)
        assert schema == expected_schema and current <= revision
        if current == revision:
            return
        time.sleep(0.05)
    raise RuntimeError("Demo worker did not finish in time")


def measure(client, expected, samples, index, stage, warmup):
    first, latency = call(*client, *QUERY)
    again, repeat = call(*client, *QUERY)
    assert first == again
    assert versions(client[1]) == expected
    assert first["window"]["token"].startswith(f"large.{expected[1]}.")
    if not warmup:
        samples[f"first search after {stage}"][index].append(latency)
        samples[f"repeat after {stage}"][index].append(repeat)
    return first


def canonical(reply, ids, decisions):
    # Compare every deterministic field across independent brokers. The
    # actual UUID, draft fingerprint and clocks must survive decision and restart.
    assert reply["used"] == len(ids)
    assert reply["window"]["total"] == 1 + len(ids)
    assert [t["id"] for t in reply["tasks"]] == [TASK]
    assert [r["id"] for r in reply["runs"]] == ids[::-1]
    assert [a["run"] for a in reply["attempts"]] == ids
    assert not reply["transmissions"]
    runs = []
    attempts = []
    for i, (run, attempt, decision) in enumerate(
        zip(reversed(reply["runs"]), reply["attempts"], decisions, strict=True)
    ):
        assert (run["agent"], run["task"], run["status"], run["decision"]) == (
            AGENT,
            TASK,
            "succeeded",
            decision,
        )
        assert (
            run["text"]
            and run["input"]
            and len(bytes.fromhex(run["fingerprint"])) == 32
        )
        assert run["created"] <= attempt["started"] <= attempt["ended"]
        assert run["expires"] == attempt["started"] + 86400
        assert (
            run["attempt"] == attempt["number"] == 1
            and attempt["outcome"] == "succeeded"
        )
        runs.append(dict(run, id=i, created=0, expires=0, fingerprint=""))
        attempts.append(dict(attempt, run=i, started=0, ended=0))
    return dict(reply, runs=runs, attempts=attempts)


def detail(client, reply):
    run = reply["runs"][0]
    rid = run["id"]
    result, _ = call(*client, "action", "state", "view=run", f"record={rid}")
    assert result["runs"] == [run] and result["attempts"] == reply["attempts"][-1:]
    assert result["skillBindings"] == {rid: "brief"}
    assert any(
        s["id"] == "brief"
        and s["digest"] == result["attempts"][0]["skill_digest"]
        and s["reviewed"]
        for s in result["skills"]
    )
    return result


def resident(pair, schemas, control):
    samples = {
        f"{kind} after {stage}": [[], []]
        for stage in ("run", "decision")
        for kind in ("first search", "repeat")
    }
    ids = [[], []]
    final = [None, None]
    for client in pair:
        call(*client, "resume")
    with search.worker(pair[0]) as old, search.worker(pair[1]) as new:
        assert old.pid != new.pid
        revision = versions(pair[0][1])[1]
        assert versions(pair[1][1]) == (schemas[1], revision)
        evidence = search.check_probes(pair, unread.ACKED)
        archive = inbox.identical(pair, "search", search.PROBE)
        large_ledger.check(archive, "search", search.PROBE)
        assert inbox.identical(pair, "search", f"query={TASK}")["window"]["total"] == 1
        # One unmeasured cycle then six measured in alternating order.
        for i, decision in enumerate(DECISIONS):
            order = (i % 2, 1 - i % 2)
            for index in order:
                # Leave the measured query active before each transition.
                # Retain exact UUIDs, attempt times and fingerprints across cycles.
                if i:
                    assert call(*pair[index], *QUERY)[0] == final[index]
                reply, _ = call(
                    *pair[index],
                    "run",
                    "start",
                    "--agent",
                    AGENT,
                    "--task",
                    TASK,
                    "--runtime",
                    "demo",
                    "--key",
                    f"trial-{i}",
                )
                rid = reply["id"]
                assert UUID(rid).version == 4 and rid not in ids[index]
                ids[index].append(rid)
            revision += 3
            for client, schema in zip(pair, schemas, strict=True):
                wait_for_draft(client[1], schema, revision)
            pending = []
            decided = []
            for index in order:
                client = pair[index]
                draft = measure(
                    client, (schemas[index], revision), samples, index, "run", i == 0
                )
                if i:
                    assert draft["runs"][1:] == final[index]["runs"]
                    assert draft["attempts"][:-1] == final[index]["attempts"]
                pending.append(
                    canonical(draft, ids[index], DECISIONS[:i] + ["pending"])
                )
                before = detail(client, draft)
                hits, _ = call(*client, *unread.command("search", "query=pending"))
                assert hits["runs"][0] == draft["runs"][0]
                assert call(*client, *QUERY)[0] == draft
                run = draft["runs"][0]
                reply, _ = call(
                    *client,
                    "action",
                    "decide",
                    f"id={run['id']}",
                    f"fingerprint={run['fingerprint']}",
                    f"decision={decision}",
                )
                assert reply == {"ok": True}
                after = measure(
                    client,
                    (schemas[index], revision + 1),
                    samples,
                    index,
                    "decision",
                    i == 0,
                )
                token = after["window"]["token"]
                for prior in (draft, before):
                    prior["window"]["token"] = token
                    prior["runs"][0]["decision"] = decision
                assert after == draft and detail(client, after) == before
                decided.append(canonical(after, ids[index], DECISIONS[: i + 1]))
                hits, _ = call(*client, *unread.command("search", f"query={decision}"))
                assert hits["runs"][0] == after["runs"][0]
                final[index] = after
            assert pending[0] == pending[1] and decided[0] == decided[1]
            revision += 1
            hits = inbox.identical(pair, "search", "query=pending")
            assert [r["id"] for r in hits["runs"]] == ["R-09005", "R-00003"]
        for before in (evidence, archive):
            before["window"]["token"] = token
            before["used"] = len(DECISIONS)
        assert search.check_probes(pair, unread.ACKED) == evidence
        assert inbox.identical(pair, "search", search.PROBE) == archive
    for key, times in samples.items():
        print(
            "resident",
            key,
            "baseline and control median ms"
            if control
            else "baseline and candidate median ms",
            *(round(statistics.median(t), 1) for t in times),
        )
    print(
        "PASS separate brokers, demo runs, attempts, decisions, search membership and review evidence"
    )
    for client, prior, schema in zip(pair, final, schemas, strict=True):
        assert versions(client[1]) == (schema, revision + 1)
        fresh, _ = call(*client, *QUERY)
        prior["window"]["token"] = fresh["window"]["token"]
        assert fresh == prior
        detail(client, fresh)
    search.check_probes(pair, unread.ACKED)
    print("PASS cold restart, Unicode, redaction and exact per-worker result parity")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.14 on both copies."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-run-search-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        info, _ = call(cli, candidate, "doctor")
        schemas = (11, 11 if control else 12)
        assert info["version"] == ("0.1.14" if control else "0.1.23")
        assert (info["schema"], info["health"]) == (schemas[1], "ok")
        assert versions(baseline) == (schemas[0], 2)
        assert versions(candidate) == (schemas[1], 2)
        resident(((BASELINE, baseline), (cli, candidate)), schemas, control)
