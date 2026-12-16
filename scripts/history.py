"""Compare process-cold Today reads over a synthetic run and message archive."""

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

if __package__:
    from .cold import CANDIDATE, call, versions
else:
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.7/agentdesk.exe").resolve()
TODAY = ("action", "state", "view=overview")


def archive(data, *, retry_heavy=False):
    task = data["tasks"][0]
    data["tasks"] = [
        dict(
            task,
            id=f"T-{i:04d}",
            title=f"Review delivery {i:04d}",
            status="claimed" if i in (1, 3, 4, 5) else "done",
        )
        for i in range(1, 1001)
    ]
    now = int(time.time())
    # Ten rounds per task. T-0003 has a successful retry, T-0002 is already
    # done and only T-0001 should still have an actionable failure.
    for i in range(1, 10001):
        task_id = data["tasks"][(i - 1) % 1000]["id"]
        # Leave the early pending review and the archive search probe intact.
        failed = i in (1003, 9001, 9002) or (
            retry_heavy and i <= 9000 and i not in (3, 6789)
        )
        manual = i == 9004
        pending = i in (3, 9005)  # Keep a pending review even after newer runs.
        marker = "archiveprobe" if i == 6789 else ""
        created = now - (10000 - i)
        data["runs"].append(
            dict(
                id=f"R-{i:05d}",
                agent="cpo",
                task=task_id,
                runtime="manual" if manual else "demo",
                status="failed" if failed else "manual" if manual else "succeeded",
                input=f"Review {task_id}. " + "Check the delivery record. " * 22,
                text=""
                if manual or failed
                else f"Result {i} {marker}" + " Draft." * 88,
                destination="Manual handoff",
                fingerprint=""
                if failed or manual
                else hashlib.sha256(str(i).encode()).hexdigest(),
                decision=""
                if failed or manual
                else "pending"
                if pending
                else "rejected",
                receipt="",
                created=created,
                expires=0 if manual or failed else created + 86400,
                attempt=2 if i == 2003 else 1,
            )
        )
        data["messages"].append(
            dict(
                id=f"M-{i:05d}",
                task=task_id,
                agent="cpo",
                text=f"Handoff {i} {marker}" + " Verify the delivery date." * 22,
                due="",
                ack=i not in (1, 5002, 10000),
            )
        )


def seed(root, *, retry_heavy=False):
    """Create a paused, normalized 0.1.7 workspace in an empty directory."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"]) == ("0.1.7", 6)
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        archive(state["data"], retry_heavy=retry_heavy)
        failures = sum(r["status"] == "failed" for r in state["data"]["runs"])
        assert failures == (9000 if retry_heavy else 3)
        print(f"{failures:,} failed attempts")
        raw = json.dumps(state, separators=(",", ":"))
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    # Let the old engine populate all normalized records and indexes.
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts = dict(
            db.execute(
                "SELECT kind,count(*) FROM workspace_records WHERE slug='large' GROUP BY kind"
            )
        )
        assert counts["runs"] == counts["messages"] == 10000
    print(
        "10,000 runs and 10,000 messages from",
        len(raw.encode()),
        "bytes of source JSON",
    )


def compare(pair):
    # Discard one warmup per executable. Each request gets a new engine.
    expected, _ = call(*pair[0], *TODAY)
    assert expected["window"]["open_tasks"] == 4
    assert expected["window"]["failures"] == ["R-09001"]
    assert [r["id"] for r in expected["runs"]] == [
        "R-00003",
        "R-09001",
        "R-09004",
        "R-09005",
    ]
    assert [m["id"] for m in expected["messages"]] == ["M-00001", "M-05002", "M-10000"]
    assert call(*pair[1], *TODAY)[0] == expected
    samples = [[], []]
    for i in range(6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *TODAY)
            assert reply == expected, (index, i)
            samples[index].append(ms)
    for label, times in zip(("baseline", "candidate"), samples):
        print(
            label,
            "median ms",
            round(statistics.median(times), 1),
            list(map(round, times)),
        )

    # These two rows are absent from Today but must remain searchable.
    search = ("action", "state", "view=search", "query=archiveprobe")
    hits, _ = call(*pair[0], *search)
    assert hits["window"]["total"] == 2
    assert hits["runs"][0]["id"] == "R-06789"
    assert hits["messages"][0]["id"] == "M-06789"
    assert call(*pair[1], *search)[0] == hits


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Run both copies with 0.1.7."
    )
    parser.add_argument(
        "--retry-heavy",
        action="store_true",
        help="Exercise 9,000 failures with the same visible review and handoff order.",
    )
    args = parser.parse_args()
    control = args.control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-history-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline, retry_heavy=args.retry_heavy)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 6 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        target = 6 if control else 10
        assert info["health"] == "ok" and info["schema"] == target
        assert versions(candidate) == (target, revision)
        _, repeat_ms = call(cli, candidate, "doctor")
        print(
            "candidate",
            info["version"],
            "schema",
            schema,
            "->",
            target,
            "first doctor ms",
            round(first_ms, 1),
            "repeat ms",
            round(repeat_ms, 1),
        )
        compare(((BASELINE, baseline), (cli, candidate)))
        assert versions(baseline) == (schema, revision)
        assert versions(candidate) == (target, revision)
        print("PASS identical Today and archive search replies, unchanged revisions")
