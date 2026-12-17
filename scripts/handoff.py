"""Compare global search after a combined task reassignment and message append."""

import argparse
import json
import shutil
import sqlite3
import statistics
import tempfile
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

BASELINE = Path("target/baseline-0.1.13/agentdesk.exe").resolve()
TASKS = [f"route-{n:02}" for n in range(1, 8)]
ORIGIN, TARGET = "relay-from", "relay-to"
DUE = "2031-02-01"


def seed(root):
    """Create a paused schema 10 desk with seven synthetic owner transfers available."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.13", 10, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        large_ledger.populate(state)
        data = state["data"]
        agent = next(a for a in data["agents"] if a["id"] == "cpo")
        for name in (ORIGIN, TARGET):
            data["agents"].append(dict(agent, id=name, name=name, runtime="manual"))
        for task in TASKS:
            data["tasks"].append(
                dict(
                    data["tasks"][0],
                    id=task,
                    title=f"Receive {task}",
                    owner=ORIGIN,
                    criteria="Two findings",
                )
            )
        for message in data["messages"]:
            message["ack"] = message["id"] in unread.ACKED
        data["messages"][6788]["text"] += " Straße ΛΟΣ ĐIỆN %_"
        # Same synthetic probes as search.check_probes, with no usable credentials.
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
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts, paused, idle, safe, bound = db.execute(
            "SELECT counts, paused, idle, task_safe, "
            "json_extract(snapshot,'$.workspace')=slug AND json_extract(snapshot,'$.board.workspace')=slug "
            "FROM workspace_layout JOIN spaces USING(slug) WHERE slug='large'"
        ).fetchone()
        counts = json.loads(counts)
        assert paused and idle and safe and bound
        assert counts["tasks"] == 1007 and counts["runs"] == counts["messages"] == 10000
        assert counts["entries"] == 40000
    print(
        "1,007 tasks, 10,000 messages, 10,000 runs, 40,000 charges,",
        len(raw.encode()),
        "source bytes",
    )


def canonical(reply, ids, *, enriched):
    # Match the generated UUID by its originating task. Leave every other field
    # intact, and make any change to an ID on later reads fail the comparison.
    for msg in reply["messages"]:
        task = msg["task"]
        if task in TASKS:
            assert msg["id"] == ids[task]
            if enriched:
                assert msg.pop("sender") == ORIGIN
                assert msg.pop("correlation") == msg["id"]
                assert msg.pop("depth") == 1
                assert msg.pop("criteria") == "Two findings"
            msg["id"] = task
    return reply


def check_target(reply, tasks, acknowledged):
    assert reply["window"]["total"] == 1 + 2 * len(tasks)
    assert [a["id"] for a in reply["agents"]] == [TARGET]
    assert [t["id"] for t in reply["tasks"]] == tasks
    assert all(
        t["owner"] == TARGET and t["status"] == "claimed" for t in reply["tasks"]
    )
    assert reply["messages"] == [
        dict(
            id=task,
            task=task,
            agent=TARGET,
            text=f"Hà Nội transfer {task}",
            due=DUE,
            ack=task in acknowledged,
        )
        for task in sorted(tasks, key=acknowledged.__contains__)
    ]


def compare(pair, generated, *fields):
    replies = [
        canonical(
            call(*client, "action", "state", *fields)[0],
            ids,
            enriched=client[0] == CANDIDATE,
        )
        for client, ids in zip(pair, generated, strict=True)
    ]
    assert replies[0] == replies[1], fields
    return replies[0]


def check_order(pair, generated, acknowledged):
    target = compare(pair, generated, "view=search", f"query={TARGET}")
    check_target(target, TASKS, acknowledged)
    tail = compare(pair, generated, "view=handoffs", "offset=9997")
    assert tail["window"]["total"] == 10000 + len(TASKS)
    assert [m["id"] for m in tail["messages"]] == (
        [t for t in TASKS if t not in acknowledged]
        + sorted(unread.ACKED)
        + [t for t in TASKS if t in acknowledged]
    )
    unicode_hits = compare(pair, generated, "view=search", "query=HÀ NỘI")
    assert unicode_hits["messages"] == target["messages"]
    return target["window"]["token"]


def resident(pair, control):
    generated = [{}, {}]
    samples = {
        key: [[], []]
        for key in ["handoff", "first search after handoff", "repeat search"]
    }
    query = unread.command("search", f"query={TARGET}")
    acknowledged = {TASKS[1], TASKS[-1]}
    with search.worker(pair[0]) as old, search.worker(pair[1]) as new:
        assert old.pid != new.pid
        initial = [versions(root) for _, root in pair]
        assert initial[0][1] == initial[1][1]
        detail = search.check_probes(pair, unread.ACKED)
        archive = inbox.identical(pair, "search", search.PROBE)
        large_ledger.check(archive, "search", search.PROBE)
        check_target(inbox.identical(pair, "search", f"query={TARGET}"), [], set())
        # Warm up one transfer, then alternate which worker goes first.
        for i, task in enumerate(TASKS):
            replies = []
            for index in (i % 2, 1 - i % 2):
                client = pair[index]
                result, write_ms = call(
                    *client,
                    "action",
                    "handoff",
                    f"task={task}",
                    f"agent={TARGET}",
                    f"text=Hà Nội transfer {task}",
                    f"due={DUE}",
                )
                assert result == {"ok": True}
                first, search_ms = call(*client, *query)
                repeat, repeat_ms = call(*client, *query)
                assert first == repeat
                mid = first["messages"][-1]["id"]
                assert UUID(mid).version == 4 and mid not in generated[index].values()
                generated[index][task] = mid
                replies.append(
                    canonical(
                        first, generated[index], enriched=index == 1 and not control
                    )
                )
                if i:
                    for values, duration in zip(
                        samples.values(), [write_ms, search_ms, repeat_ms], strict=True
                    ):
                        values[index].append(duration)
                schema, revision = initial[index]
                expected_revision = revision + i + 1
                assert versions(client[1]) == (schema, expected_revision)
                assert first["window"]["token"].startswith(
                    f"large.{expected_revision}."
                )
            assert replies[0] == replies[1]
            check_target(replies[0], TASKS[: i + 1], set())
            origin, updated = [
                call(*client, *unread.command("search", f"query={ORIGIN}"))[0]
                for client in pair
            ]
            if not control:
                # The prior owner is now searchable on the new handoffs.
                canonical(updated, generated[1], enriched=True)
                assert updated["messages"] == replies[0]["messages"]
                updated["messages"] = []
                updated["window"]["total"] -= i + 1
            assert updated == origin
            assert [t["id"] for t in origin["tasks"]] == TASKS[i + 1 :]
            assert all(
                t["owner"] == ORIGIN and t["status"] == "claimed"
                for t in origin["tasks"]
            )
            assert origin["window"]["total"] == len(TASKS) - i
        check_order(pair, generated, set())
        # Acknowledge in reverse order. Display order still follows storage.
        for task in (TASKS[-1], TASKS[1]):
            for client, ids in zip(pair, generated, strict=True):
                result, _ = call(*client, "action", "ack", f"id={ids[task]}")
                assert result == {"ok": True}
        token = check_order(pair, generated, acknowledged)
        for before in (detail, archive):
            before["window"]["token"] = token
        assert inbox.identical(pair, "search", search.PROBE) == archive
        assert search.check_probes(pair, unread.ACKED) == detail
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
        "PASS distinct brokers, owner changes, append order, acknowledgements and review evidence"
    )
    for client, (schema, revision) in zip(pair, initial, strict=True):
        assert versions(client[1]) == (
            schema,
            revision + len(TASKS) + len(acknowledged) + 1,
        )
    check_order(pair, generated, acknowledged)
    print("PASS workers stopped, revisions verified and cold search parity")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.13 on both copies."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-handoff-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 10 and versions(candidate) == (schema, revision)
        info, _ = call(cli, candidate, "doctor")
        version, target = ("0.1.13", 10) if control else ("0.1.22", 12)
        assert (info["version"], info["schema"], info["health"]) == (
            version,
            target,
            "ok",
        )
        assert versions(candidate) == (target, revision)
        print(version, "schema", schema, "->", target)
        resident(((BASELINE, baseline), (cli, candidate)), control)
