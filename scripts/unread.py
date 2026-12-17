"""Compare process-cold Today, alert, Inbox and search reads with 9,997 unread handoffs."""

import argparse
import json
import shutil
import sqlite3
import statistics
import tempfile
from contextlib import closing
from pathlib import Path

if __package__:
    from . import inbox, large_ledger
    from .cold import CANDIDATE, call, versions
else:
    import inbox
    import large_ledger
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.11/agentdesk.exe").resolve()
ACKED = {"M-00001", "M-05002", "M-10000"}


def seed(root):
    """Create a paused schema 9 fixture in a new or empty temporary directory."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.11", 9, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        large_ledger.populate(state)
        for message in state["data"]["messages"]:
            message["ack"] = message["id"] in ACKED
        raw = json.dumps(state, separators=(",", ":"))
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    # Promote through the verified old engine so the upgrade also tests backfill.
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
        "9,997 unread of 10,000 messages, 10,000 runs, 40,000 charges,",
        len(raw.encode()),
        "source bytes",
    )


def compact(overview, scope):
    """Derive the new response solely from the old full overview."""
    messages = overview["messages"]
    meta = dict(overview["window"], scope=scope, unread=len(messages))
    meta["total"] -= len(messages[1:])
    if scope == "dashboard_alerts":
        meta["unread_ids"] = [m["id"] for m in messages]
    return dict(overview, window=meta, messages=messages[:1])


def command(scope, *fields):
    return ("action", "state", f"view={scope}", *fields)


def compare(pair, control, expected, scope, *fields, target=None):
    old_scope = expected["window"]["scope"]
    old = command(old_scope, *fields)
    new = command(scope, *fields)
    commands = (old, old if control else new)
    if control or target is None:
        target = expected
    # Discard one warmup, then alternate which executable goes first.
    samples = [[], []]
    for i in range(-1, 6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *commands[index])
            assert reply == (expected if index == 0 else target), (commands[index], i)
            if i >= 0:
                samples[index].append(ms)
    print(
        scope,
        *("known" if field.startswith("known=") else field for field in fields),
        "baseline and control median ms"
        if control
        else "baseline and candidate median ms",
        *(round(statistics.median(s), 1) for s in samples),
    )


def check_reads(pair, control):
    overview = inbox.identical(pair, "overview")
    large_ledger.check(overview, "overview", "")
    assert [r["decision"] for r in overview["runs"]] == ["pending", "", "", "pending"]
    assert overview["runs"][2]["status"] == "manual"
    detail = inbox.identical(pair, "run", "record=R-00003")
    large_ledger.activity.check_detail(detail)
    full = inbox.identical(pair, "inbox")
    assert full["runs"] == overview["runs"]
    assert [m["id"] for m in full["messages"]] == [
        f"M-{i:05d}" for i in range(1, 10001)
    ]
    assert {m["id"] for m in full["messages"] if m["ack"]} == ACKED
    ordered = sorted(full["messages"], key=lambda m: m["ack"])
    assert overview["messages"] == ordered[:9997]
    assert "more" not in overview["window"]
    token = f"known={overview['window']['token']}"
    unchanged = inbox.identical(pair, "overview", token)
    assert unchanged["window"]["unchanged"] and not unchanged["messages"]
    for scope in ("dashboard", "dashboard_alerts"):
        expected = compact(overview, scope)
        compare(pair, control, overview, scope, target=expected)
        # A known-generation poll preserves the exact count and sends no IDs.
        summary = expected["window"]
        meta = dict(
            unchanged["window"],
            scope=scope,
            unread=summary["unread"],
            total=summary["total"],
        )
        compare(
            pair, control, unchanged, scope, token, target=dict(unchanged, window=meta)
        )
    # Check all pages, plus non-aligned offsets used after three decisions.
    for offset in (*range(0, 10000, 50), 47, 4997, 9947, 9997, 4294967295):
        actual, _ = call(*pair[1], *command("handoffs", f"offset={offset}"))
        assert actual == inbox.page(full, ordered, offset), offset
    print("PASS 200 handoff pages, decision offsets and clamping")
    for offset in (0, 9950):
        compare(
            pair,
            control,
            inbox.page(full, ordered, offset),
            "handoffs",
            f"offset={offset}",
        )
    for scope in ("handoffs", "search"):
        probe = "query=archiveprobe"
        result = inbox.identical(pair, scope, probe)
        assert [m["id"] for m in result["messages"]] == ["M-06789"]
        if scope == "search":
            large_ledger.check(result, scope, probe)
        compare(pair, control, result, scope, probe)
    return overview, detail, ordered


def check_ack(client, control, overview, detail, ordered):
    schema, revision = versions(client[1])
    scopes = ["overview"] if control else ["dashboard", "dashboard_alerts"]
    known = f"known={overview['window']['token']}"
    assert ordered[0]["id"] == "M-00002"
    call(*client, "action", "ack", "id=M-00002")
    updated, _ = call(*client, *command("overview", known))
    assert not updated["window"]["unchanged"]
    assert updated["window"]["token"] != overview["window"]["token"]
    assert updated["messages"] == overview["messages"][1:]
    assert updated["runs"] == overview["runs"]
    assert updated["window"]["failures"] == overview["window"]["failures"]
    for scope in scopes:
        reply, _ = call(*client, *command(scope, known))
        assert reply == (updated if control else compact(updated, scope)), scope
    first, _ = call(*client, *command("handoffs"))
    assert first["messages"] == ordered[1:51]
    last, _ = call(*client, *command("handoffs", "offset=9996"))
    assert [m["id"] for m in last["messages"]] == sorted(ACKED | {"M-00002"})
    assert all(m["ack"] for m in last["messages"])
    after, _ = call(*client, *command("run", "record=R-00003"))
    for field in (
        "runs",
        "attempts",
        "transmissions",
        "skills",
        "skillBindings",
        "connections",
        "spend",
    ):
        assert after[field] == detail[field], field
    assert versions(client[1]) == (schema, revision + 1)
    print(
        "PASS known poll, acknowledgement, next unread, archive order and pending evidence"
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control",
        action="store_true",
        help="Use 0.1.11 on both copies and test only the old views.",
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-unread-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 9 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        version, target = ("0.1.11", 9) if control else ("0.1.23", 12)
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
        before = check_reads(pair, control)
        assert versions(candidate) == (target, revision)
        check_ack(pair[1], control, *before)
        assert versions(baseline) == (schema, revision)
