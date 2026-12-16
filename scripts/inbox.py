"""Verify Inbox ordering, review evidence and process-cold handoff reads."""

import argparse
import json
import shutil
import sqlite3
import statistics
import tempfile
from contextlib import closing
from pathlib import Path

if __package__:
    from . import large_ledger
    from .cold import CANDIDATE, call, versions
else:
    import large_ledger
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.10/agentdesk.exe").resolve()
UNREAD = ["M-00001", "M-05002", "M-10000"]
REVIEWS = ["R-00003", "R-09001", "R-09004", "R-09005"]


def expected_ids():
    ids = (f"M-{i:05d}" for i in range(1, 10001))
    return UNREAD + [mid for mid in ids if mid not in UNREAD]


def seed(root):
    """Create a paused, normalized schema 9 archive in an empty directory."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.10", 9, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        large_ledger.populate(state)
        raw = json.dumps(state, separators=(",", ":"))
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts = json.loads(
            db.execute(
                "SELECT counts FROM workspace_layout WHERE slug='large'"
            ).fetchone()[0]
        )
    assert counts["entries"] == 40000 and counts["runs"] == counts["messages"] == 10000
    assert counts["attempts"] == 11003 and counts["transmissions"] == 9999
    print(
        "10,000 messages, 10,000 runs, 40,000 charges,",
        len(raw.encode()),
        "source bytes",
    )


def identical(pair, view, *fields):
    command = ("action", "state", f"view={view}", *fields)
    expected, _ = call(*pair[0], *command)
    assert call(*pair[1], *command)[0] == expected, command
    return expected


def check_reviews(pair):
    overview = identical(pair, "overview")
    assert [m["id"] for m in overview["messages"]] == UNREAD
    assert overview["window"]["failures"] == ["R-09001"]
    assert [r["id"] for r in overview["runs"]] == REVIEWS
    assert [r["decision"] for r in overview["runs"]] == ["pending", "", "", "pending"]
    inbox = identical(pair, "inbox")
    assert inbox["window"]["total"] == 10004
    assert inbox["runs"] == overview["runs"]
    assert [(a["run"], a["number"]) for a in inbox["attempts"]] == [
        (r["id"], r["attempt"]) for r in overview["runs"]
    ]
    assert list(inbox["transmissions"]) == ["R-00003", "R-09001", "R-09005"]
    for run in REVIEWS:
        detail = identical(pair, "run", f"record={run}")
        if run == "R-00003":
            large_ledger.activity.check_detail(detail)
    large_ledger.activity.check_archive(pair)
    return inbox


def page(inbox, ordered, offset):
    """Derive a complete message-only window from the legacy CLI result."""
    total = len(ordered)
    if offset >= total:
        offset = max(total - 1, 0) // 50 * 50
    return dict(
        inbox,
        messages=ordered[offset : offset + 50],
        runs=[],
        attempts=[],
        transmissions={},
        window=dict(inbox["window"], scope="handoffs", total=total, offset=offset),
    )


def check_pages(pair, inbox, control):
    assert [m["id"] for m in inbox["messages"]] == [
        f"M-{i:05d}" for i in range(1, 10001)
    ]
    ordered = sorted(inbox["messages"], key=lambda m: m["ack"])
    assert [m["id"] for m in ordered if not m["ack"]] == UNREAD
    ids = []
    for offset in range(0, len(ordered), 50):
        expected = page(inbox, ordered, offset)
        if control:
            # The previous CLI has no handoffs view. Check the reference order only.
            actual = expected
        else:
            actual, _ = call(
                *pair[1], "action", "state", "view=handoffs", f"offset={offset}"
            )
            assert actual == expected, ("handoffs", offset)
        ids.extend(m["id"] for m in actual["messages"])
    assert ids == expected_ids()
    if not control:
        for offset in (9997, 10000, 4294967295):
            actual, _ = call(
                *pair[1], "action", "state", "view=handoffs", f"offset={offset}"
            )
            assert actual == page(inbox, ordered, offset), offset
    print("PASS", "reference order" if control else "200 handoff pages and clamping")


def compare(pair, control, offset, *fields):
    # 0.1.10 always loaded the entire filtered Inbox before local pagination.
    old = ("action", "state", "view=inbox", *fields)
    new = ("action", "state", "view=handoffs", f"offset={offset}", *fields)
    inbox = identical(pair, "inbox", *fields)
    ordered = sorted(inbox["messages"], key=lambda m: m["ack"])
    if fields:
        assert [m["id"] for m in ordered] == ["M-06789"]
    expected = page(inbox, ordered, offset)
    commands = (old, old if control else new)
    replies = (inbox, inbox if control else expected)
    # Discard one warmup, then alternate which executable goes first.
    assert call(*pair[1], *commands[1])[0] == replies[1], commands[1]
    samples = [[], []]
    for i in range(6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *commands[index])
            assert reply == replies[index], (commands[index], i)
            samples[index].append(ms)
    print(
        f"offset={offset}",
        *fields,
        "legacy vs",
        "legacy control" if control else "handoffs",
        "median ms",
        *(round(statistics.median(s), 1) for s in samples),
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.10 on both copies."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-inbox-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 9 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        version, target = ("0.1.10", 9) if control else ("0.1.13", 10)
        assert (info["version"], info["schema"], info["health"]) == (
            version,
            target,
            "ok",
        )
        assert versions(candidate) == (target, revision)
        _, repeat_ms = call(cli, candidate, "doctor")
        print(
            version,
            "schema",
            schema,
            "->",
            target,
            "first and repeat doctor ms",
            round(first_ms, 1),
            round(repeat_ms, 1),
        )
        pair = ((BASELINE, baseline), (cli, candidate))
        check_pages(pair, check_reviews(pair), control)
        compare(pair, control, 0)
        compare(pair, control, 9950)
        compare(pair, control, 0, "query=archiveprobe")
        assert versions(baseline) == (schema, revision)
        assert versions(candidate) == (target, revision)
        print(
            "PASS legacy Inbox, overview, run evidence, search and unchanged revisions"
        )
