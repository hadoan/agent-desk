"""Compare process-cold Activity, review and search reads with 40,000 charges."""

import argparse
import json
import shutil
import sqlite3
import statistics
import tempfile
from contextlib import closing
from datetime import datetime, timezone
from pathlib import Path

if __package__:
    from . import activity
    from .cold import CANDIDATE, call, versions
else:
    import activity
    from cold import CANDIDATE, call, versions

BASELINE = Path("target/baseline-0.1.9/agentdesk.exe").resolve()


def populate(state):
    activity.archive(state["data"])
    activity.evidence(state)
    # Keep the older reserved and unknown holds from the Activity fixture.
    # One unconfigured agent has only historical charges. Another has none.
    state["data"]["runs"][3]["agent"] = "seo"
    state["data"]["runs"][4]["agent"] = "email"
    entries = state["ledger"]["entries"]
    month = datetime.now(timezone.utc).strftime("%Y-%m")
    entries["current"] = dict(
        agent="cpo", bound=13, month=month, charge={"Settled": 11}
    )
    entries["cancelled"] = dict(
        agent="cto", bound=20, month=month, charge={"Released": "cancelled"}
    )
    for i in range(39996):
        entries[f"old-{i}"] = dict(
            agent=("cpo", "cto", "seo")[i % 3],
            bound=18,
            month=f"2024-{i % 12 + 1:02}",
            charge={"Released": "cancelled"} if i % 2 else {"Settled": 19},
        )


def seed(root):
    """Create a paused schema 8 archive in a new, empty directory."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.9", 8, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        populate(state)
        raw = json.dumps(state, separators=(",", ":"))
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    # Let the previous engine write all normalized collections and indexes.
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts = json.loads(
            db.execute(
                "SELECT counts FROM workspace_layout WHERE slug='large'"
            ).fetchone()[0]
        )
    assert counts["entries"] == 40000 and counts["runs"] == 10000
    assert counts["attempts"] == 11003 and counts["transmissions"] == 9999
    print(
        "10,000 runs, 11,003 attempts, 40,000 ledger entries,",
        len(raw.encode()),
        "source bytes",
    )


def check(reply, view, field):
    totals = reply["spend"]["workspace"]
    assert totals["known"] == "11" and totals["held"] == "10"
    assert totals["unknown"] == "1" and totals["spent"] is None
    assert not totals["exceeded_bound"] and totals["remaining"] == "479"
    roles = reply["spend"]["roles"]
    if view == "run":
        run = reply["runs"][0]
        assert field == f"record={run['id']}"
        if run["agent"] == "cpo":
            activity.check_detail(reply)
            assert roles["cpo"]["known"] == "11"
        elif run["agent"] == "seo":
            assert list(roles) == ["seo"]
            assert roles["seo"]["remaining"] == "500"
            assert roles["seo"]["effective_remaining"] == "479"
        else:
            assert run["agent"] == "email" and roles == {}
        return
    assert roles == {}
    if view == "overview":
        assert reply["window"]["open_tasks"] == 4
        assert reply["window"]["failures"] == ["R-09001"]
        assert [r["id"] for r in reply["runs"]] == [
            "R-00003",
            "R-09001",
            "R-09004",
            "R-09005",
        ]
    elif field.startswith("offset="):
        activity.check_page(reply, int(field.split("=")[1]))
    else:
        assert reply["window"]["total"] == (2 if view == "search" else 1)
        assert [r["id"] for r in reply["runs"]] == ["R-06789"]
        assert [m["id"] for m in reply["messages"]] == (
            ["M-06789"] if view == "search" else []
        )
        assert [(a["run"], a["number"]) for a in reply["attempts"]] == [("R-06789", 2)]
        assert list(reply["transmissions"]) == ["R-06789"]


def compare(pair, view, field=""):
    command = ["action", "state", f"view={view}"]
    if field:
        command.append(field)
    # Warm the filesystem once per build. Each read starts a new process.
    expected, _ = call(*pair[0], *command)
    check(expected, view, field)
    assert call(*pair[1], *command)[0] == expected, command
    samples = [[], []]
    for i in range(6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *command)
            assert reply == expected, (command, i, index)
            samples[index].append(ms)
    print(
        view,
        field,
        "baseline and candidate median ms",
        *(round(statistics.median(s), 1) for s in samples),
    )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Run both copies with 0.1.9."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-ledger-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 8 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        target = 8 if control else 10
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
            "first and repeat doctor ms",
            round(first_ms, 1),
            round(repeat_ms, 1),
        )
        pair = ((BASELINE, baseline), (cli, candidate))
        compare(pair, "activity", "offset=0")
        compare(pair, "activity", "offset=9950")
        for number in (3, 4, 5):
            compare(pair, "run", f"record=R-{number:05d}")
        compare(pair, "overview")
        compare(pair, "activity", "query=archiveprobe")
        compare(pair, "search", "query=archiveprobe")
        assert versions(baseline) == (schema, revision)
        assert versions(candidate) == (target, revision)
        print("PASS identical replies for all views and unchanged workspace revisions")
