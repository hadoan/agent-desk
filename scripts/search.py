"""Compare cold global search and searches after acknowledgements on Windows."""

import argparse
import json
import os
import shutil
import sqlite3
import statistics
import subprocess
import tempfile
import time
from contextlib import closing, contextmanager
from pathlib import Path

if __package__:
    from . import inbox, large_ledger, unread
    from .cold import CANDIDATE, call, versions
else:
    import inbox
    import large_ledger
    import unread
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.12/agentdesk.exe").resolve()
PROBE = "query=archiveprobe"
ACKS = ["M-00002", "M-06789", "M-09999", "M-00003", "M-05001", "M-05003", "M-00004"]


def seed(root):
    """Create a paused, normalized schema 10 fixture with no live connections."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.12", 10, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        large_ledger.populate(state)
        data = state["data"]
        for message in data["messages"]:
            message["ack"] = message["id"] in unread.ACKED
        data["messages"][6788]["text"] += " Straße ΛΟΣ ĐIỆN %_"
        # Mimic a legacy note requiring owner-view redaction. No usable secrets.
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
        assert (
            counts["entries"] == 40000 and counts["runs"] == counts["messages"] == 10000
        )
    print(
        "10,000 messages, 10,000 runs, 40,000 charges,",
        len(raw.encode()),
        "source bytes",
    )


def check_probes(pair, acknowledged):
    for query in ["STRASSE", "λος", "λοσ", "điện", "%_"]:
        hit = inbox.identical(pair, "search", f"query={query}")
        assert hit["window"]["total"] == 1, query
        assert hit["messages"][0]["id"] == "M-06789"
        assert hit["messages"][0]["ack"] == ("M-06789" in acknowledged)
    for query in ["synthetic-only-marker", "retired-only-marker"]:
        assert inbox.identical(pair, "search", f"query={query}")["window"]["total"] == 0
    masked = inbox.identical(pair, "search", "query=redacted credential")
    assert masked["window"]["total"] == 1
    assert masked["notes"][0]["text"] == "[redacted credential]"
    assert "synthetic-only-marker" not in json.dumps(masked)
    detail = inbox.identical(pair, "run", "record=R-00003")
    large_ledger.activity.check_detail(detail)
    return detail


def status(client, host):
    if host.poll() is not None:
        raise RuntimeError("The benchmark worker exited early")
    reply, _ = call(*client, "worker", "status")
    return (
        reply.get("protocol") == 1
        and reply.get("broker_pid") == host.pid
        and reply.get("worker")
    )


@contextmanager
def worker(client):
    cli, root = client
    host = subprocess.Popen(
        [cli, "--json", "--workspace", "large", "worker", "start"],
        env=dict(os.environ, AGENTDESK_DATA_DIR=str(root)),
        creationflags=subprocess.CREATE_NO_WINDOW,
        stdout=subprocess.DEVNULL,
    )
    try:
        for _ in range(50):
            time.sleep(0.2)
            if status(client, host):
                break
        else:
            raise RuntimeError("The isolated broker did not register")
        yield host
        assert status(client, host)
        call(*client, "worker", "stop")
        assert host.wait(timeout=15) == 0
    finally:
        if host.poll() is None:
            host.kill()
            host.wait(timeout=15)


def resident(pair, control):
    changed = set(unread.ACKED)
    samples = {
        key: [[], []] for key in ["ack", "first search after ack", "repeat search"]
    }
    with worker(pair[0]) as old, worker(pair[1]) as new:
        assert old.pid != new.pid
        revision = versions(pair[0][1])[1]
        schemas = (10, 10 if control else 12)
        assert [versions(client[1]) for client in pair] == [
            (schema, revision) for schema in schemas
        ]
        original = inbox.identical(pair, "search", PROBE)
        large_ledger.check(original, "search", PROBE)
        detail = check_probes(pair, changed)
        # One unmeasured cycle, then six measured edits with alternating order.
        # Do not issue other commands between the ack and the first search.
        for i, mid in enumerate(ACKS, start=-1):
            changed.add(mid)
            replies = []
            for index in (i % 2, 1 - i % 2):
                client = pair[index]
                result, ack_ms = call(*client, "action", "ack", f"id={mid}")
                assert result["ok"]
                first, search_ms = call(*client, *unread.command("search", PROBE))
                again, repeat_ms = call(*client, *unread.command("search", PROBE))
                assert first == again
                replies.append(first)
                if i >= 0:
                    samples["ack"][index].append(ack_ms)
                    samples["first search after ack"][index].append(search_ms)
                    samples["repeat search"][index].append(repeat_ms)
            assert replies[0] == replies[1]
            large_ledger.check(replies[0], "search", PROBE)
            assert replies[0]["messages"][0]["ack"] == ("M-06789" in changed)
            assert replies[0]["attempts"] == original["attempts"]
            assert replies[0]["transmissions"] == original["transmissions"]
            for client, schema in zip(pair, schemas, strict=True):
                assert versions(client[1]) == (schema, revision + i + 2)
            # Acknowledging a message affects both its display rank and its
            # indexed Boolean. Check the latter independently of the payload.
            ids = sorted(
                (f"M-{n:05d}" for n in range(1, 10000)), key=changed.__contains__
            )
            for offset in [0, 9950]:
                page = inbox.identical(pair, "search", "query=M-0", f"offset={offset}")
                assert page["window"]["total"] == 9999
                assert [m["id"] for m in page["messages"]] == ids[offset : offset + 50]
                assert all(m["ack"] == (m["id"] in changed) for m in page["messages"])
            yes = inbox.identical(pair, "search", "query=true")
            no = inbox.identical(pair, "search", "query=false")
            assert [m["id"] for m in yes["messages"]] == sorted(changed)
            assert [m["id"] for m in no["messages"]] == ids[:50]
        # Every field of the review should match apart from its generation.
        detail["window"]["token"] = replies[0]["window"]["token"]
        assert check_probes(pair, changed) == detail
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
        "PASS distinct Windows broker PIDs, revision steps, ordering, Unicode, masking and evidence"
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Use 0.1.12 on both copies."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-search-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        revision = versions(baseline)
        assert revision[0] == 10 and versions(candidate) == revision
        info, _ = call(cli, candidate, "doctor")
        assert info["version"] == ("0.1.12" if control else "0.1.21")
        target = 10 if control else 12
        assert (info["health"], info["schema"]) == ("ok", target)
        pair = ((BASELINE, baseline), (cli, candidate))
        for field in [PROBE, "query=STRASSE"]:
            expected = inbox.identical(pair, "search", field)
            unread.compare(pair, control, expected, "search", field)
        check_probes(pair, unread.ACKED)
        assert versions(candidate) == (target, revision[1])
        assert versions(baseline) == revision
        print("PASS cold global search, Unicode, redaction and review parity")
        resident(pair, control)
        final = revision[1] + len(ACKS) + 2
        assert versions(candidate) == (target, final)
        assert versions(baseline) == (revision[0], final)
        # The worker lifecycle writes the headless registration and stop.
        # Confirm the last order and redaction survive a cold restart.
        yes = inbox.identical(pair, "search", "query=true")
        assert [m["id"] for m in yes["messages"]] == sorted(unread.ACKED.union(ACKS))
        assert (
            inbox.identical(pair, "search", "query=synthetic-only-marker")["window"][
                "total"
            ]
            == 0
        )
        print("PASS workers stopped with identical revisions")
