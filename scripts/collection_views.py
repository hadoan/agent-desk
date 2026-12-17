"""Verify complete owner collection replies against the schema 12 archive."""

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

BASELINE = Path("target/baseline-0.1.19/agentdesk.exe").resolve()
MARKER = "Straße ΛΟΣ ĐIỆN %_"
QUERY = "query=STRASSE λος điện %_"
VIEWS = ("skills", "workflows", "outbox", "memory")


def doctor(cli, root, version):
    info, _ = call(cli, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == (version, 12, "ok")


def seed(root):
    """Create real local records, then populate an unrelated synthetic archive."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    doctor(BASELINE, root, "0.1.19")
    call(BASELINE, root, "demo", "init", "--template", "demo")

    def action(name, *fields):
        return call(BASELINE, root, "action", name, *fields)[0]

    action(
        "note",
        "id=example",
        "status=active",
        "scope=shared",
        "text=" + MARKER,
        "retention_days=30",
        "review_date=2031-04-04",
    )
    for label in (MARKER, "Other example"):
        step = dict(id="gate", title=label, actor="owner", gate=True)
        action("flow_create", "name=Check evidence", "steps=" + json.dumps([step]))
        action(
            "post_create",
            "title=Report",
            "copy=" + label,
            "destination=Manual",
            "evidence=Synthetic",
        )
        action(
            "skill",
            "id=method",
            "text=---\nname: evidence\ndescription: Check evidence\n---\n" + label,
        )
    digest = action("state", "view=skills", QUERY)["skills"][0]["digest"]
    action("review-skill", "id=method", "digest=" + digest)
    action("restore-skill", "id=method", "digest=" + digest, "confirm=restore-snapshot")

    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        large_ledger.populate(state)
        data = state["data"]
        # A match in a non-target collection must never enter a filtered page.
        data["messages"][0]["text"] = MARKER
        note = data["notes"][0]
        for i in range(1, 63):
            data["notes"].append(
                dict(note, id=f"N-{i:03d}", text=f"Note {i}", pinned=i in (7, 61))
            )
        data["notes"].extend(
            [
                dict(note, id="masked", text="password=fixture-mask"),
                dict(note, id="hidden", status="deleted", text="retired-only-marker"),
            ]
        )
        raw = json.dumps(state, separators=(",", ":"), ensure_ascii=False)
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        counts, paused = db.execute(
            "SELECT counts,paused FROM workspace_layout WHERE slug='large'"
        ).fetchone()
        counts = json.loads(counts)
        assert paused and counts["runs"] == counts["messages"] == 10000
        assert counts["entries"] == 40000 and counts["attempts"] == 11003
        assert counts["skills"] == 3 and counts["posts"] == counts["flows"] == 2
    print("10,000 runs, 10,000 messages, 11,003 attempts, 40,000 charges")


def check(reply, view, field):
    window = reply["window"]
    assert window["scope"] == view and window["open_tasks"] == 4
    assert not window.get("more") and not window["unchanged"]
    assert reply["paused"] and not any(
        reply[key] for key in ("runs", "messages", "attempts", "transmissions")
    )
    total = window["total"]
    assert reply["spend"]["workspace"]["known"] == "11"
    assert reply["spend"]["workspace"]["held"] == "10"
    assert "fixture-mask" not in str(reply)
    assert "retired-only-marker" not in str(reply)
    if view == "settings":
        assert len(reply["tasks"]) == 1000 and len(reply["events"]) == 1
        assert [s["id"] for s in reply["skills"]] == ["brief", "method"]
        assert all(not s["text"] for s in reply["skills"])
        assert not reply["tasks"][1]["title"] and reply["tasks"][0]["title"]
        assert set(reply["connections"]) == {"cpo", "cto"}
        assert {"cpo", "cto"} <= reply["spend"]["roles"].keys()
    elif view == "note":
        key = field.split("=")[1]
        assert total == 1 and [n["id"] for n in reply["notes"]] == [key]
        if key == "example":
            assert reply["note_versions"] == {key: 1}
            assert reply["review_dates"] == {key: "2031-04-04"}
            assert list(reply["retention"]) == [key]
        else:
            assert reply["notes"][0]["text"] == "[redacted credential]"
            assert not reply["note_versions"] and not reply["retention"]
    elif view == "memory":
        ids = [n["id"] for n in reply["notes"]]
        if field == QUERY:
            assert total == 1 and ids == ["example"]
        elif field.startswith("query="):
            assert total == 0 and not ids
        else:
            offset = 50 if field else 0
            order = ["N-007", "N-061", "example"]
            order.extend(f"N-{i:03d}" for i in range(1, 63) if i not in (7, 61))
            order.append("masked")
            assert total == 64 and window["offset"] == offset
            assert ids == order[offset : offset + 50]
    elif view == "skills":
        assert total == len(reply["skills"]) == (1 if field else 3)
        digest = reply["snapshotPins"]["method"]
        assert digest in reply["reviewedSkills"]["method"]
        if field:
            assert reply["skills"][0]["digest"] == digest
    else:
        key = "flows" if view == "workflows" else "posts"
        records = reply["board"][key]
        assert total == len(records) == (1 if field else 2)
        assert MARKER in str(records[0])


def compare(pair, control, view, field=""):
    command = ["action", "state", f"view={view}"]
    if field:
        command.append(field)
    expected, _ = call(*pair[0], *command)
    check(expected, view, field)
    assert call(*pair[1], *command)[0] == expected, (view, field)
    samples = [[], []]
    for i in range(6):
        for side in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[side], *command)
            assert reply == expected, (view, field, side, i)
            samples[side].append(ms)
    print(
        view,
        ascii(field),
        "baseline and control median ms"
        if control
        else "baseline and candidate median ms",
        *(round(statistics.median(group), 1) for group in samples),
    )


def measure(control):
    with tempfile.TemporaryDirectory(prefix="desk-collections-") as directory:
        left, right = (Path(directory) / name for name in ("baseline", "candidate"))
        seed(left)
        shutil.copytree(left, right)
        revision = versions(left)
        cli = BASELINE if control else CANDIDATE
        doctor(cli, right, "0.1.19" if control else "0.1.22")
        pair = ((BASELINE, left), (cli, right))
        assert revision[0] == 12 and versions(right) == revision
        for view in VIEWS:
            compare(pair, control, view)
            compare(pair, control, view, QUERY)
        compare(pair, control, "settings")
        compare(pair, control, "memory", "offset=50")
        compare(pair, control, "note", "record=example")
        # Extra visibility probes are parity checks only.
        for view, field in (
            ("note", "record=masked"),
            ("memory", "query=fixture-mask"),
            ("memory", "query=retired-only-marker"),
        ):
            expected, _ = call(*pair[0], "action", "state", f"view={view}", field)
            check(expected, view, field)
            assert (
                call(*pair[1], "action", "state", f"view={view}", field)[0] == expected
            )
        assert versions(left) == versions(right) == revision
        print(
            "PASS complete collection replies, query parity, visibility and unchanged versions"
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control", action="store_true", help="Use 0.1.19 twice.")
    measure(parser.parse_args().control)
