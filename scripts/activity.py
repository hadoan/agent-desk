"""Compare Activity and review evidence with the last full-projection CLI."""

import argparse
import hashlib
import json
import shutil
import sqlite3
import statistics
import tempfile
from contextlib import closing
from pathlib import Path

if __package__:
    from .cold import CANDIDATE, call, versions
    from .history import archive
else:
    from cold import CANDIDATE, call, versions
    from history import archive

BASELINE = Path("target/baseline-0.1.8/agentdesk.exe").resolve()


def evidence(state):
    """Synthetic receipts only. No provider, module or credentials are loaded."""
    digest = state["data"]["skills"][0]["digest"]
    model = hashlib.sha256(b"offline-rehearsal").hexdigest()
    limits = dict(monthly=500, per_run=20, alert_percent=80)
    state["ledger"].update(
        currency="EUR",
        workspace=limits,
        roles={"cpo": limits, "cto": limits},
        entries={
            "R-00003": dict(agent="cpo", bound=7, month="2025-01", charge="Reserved"),
            "other": dict(agent="cto", bound=3, month="2025-01", charge="Unknown"),
        },
    )
    for role in ("cpo", "cto"):
        state["connections"][role] = dict(
            provider="wasm-v1", model=model, revision=role
        )
    for i, run in enumerate(state["data"]["runs"], 1):
        key = run["id"]
        when = run["created"]
        state["bindings"][key] = "brief"
        state["pins"][key] = digest
        # Exercise multiple attempts on the newest, oldest and searched pages.
        if i % 10 == 0 or i in (3, 6789):
            run["attempt"] = 2
        for number in range(1, run["attempt"] + 1):
            outcome = run["status"] if number == run["attempt"] else "failed"
            state["attempts"].append(
                dict(
                    run=key,
                    number=number,
                    started=when,
                    ended=when,
                    outcome="handoff" if outcome == "manual" else outcome,
                    runtime=run["runtime"],
                    skill_digest=digest,
                    tokens=40 + number,
                    cost=None,
                )
            )
        if run["status"] != "manual":
            state["transmissions"][key] = dict(
                scheduled=False,
                fingerprint=hashlib.sha256(key.encode()).hexdigest(),
                provider="wasm-v1",
                model=model,
                destination="local / WebAssembly draft v1 / no host imports",
                at=when,
                outcome=run["status"],
                received_bytes=len(run["text"].encode()),
            )


def seed(root, *, retry_heavy=False):
    """Build the paused large workspace with the verified schema 7 CLI."""
    root = Path(root).resolve()
    if root.exists() and any(root.iterdir()):
        raise ValueError("Use an empty temporary data directory")
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"], info["health"]) == ("0.1.8", 7, "ok")
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        state = json.loads(body)
        archive(state["data"], retry_heavy=retry_heavy)
        evidence(state)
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
    assert counts["runs"] == counts["messages"] == counts["bindings"] == 10000
    assert counts["pins"] == 10000
    assert counts["attempts"] == 11003 and counts["transmissions"] == 9999
    print(
        "10,000 runs, 11,003 attempts, 9,999 transmissions,",
        len(raw.encode()),
        "source bytes",
    )


def check_page(reply, offset):
    assert reply["window"]["total"] == 10000
    assert reply["window"]["offset"] == offset
    ids = [f"R-{10000 - offset - i:05d}" for i in range(50)]
    assert [r["id"] for r in reply["runs"]] == ids
    assert set(reply["transmissions"]) == set(ids)
    assert [(a["run"], a["number"]) for a in reply["attempts"]] == [
        (r["id"], r["attempt"]) for r in reversed(reply["runs"])
    ]


def check_detail(reply):
    assert [r["id"] for r in reply["runs"]] == ["R-00003"]
    assert reply["runs"][0]["decision"] == "pending"
    assert [(a["run"], a["number"], a["outcome"]) for a in reply["attempts"]] == [
        ("R-00003", 1, "failed"),
        ("R-00003", 2, "succeeded"),
    ]
    assert list(reply["transmissions"]) == ["R-00003"]
    assert reply["transmissions"]["R-00003"]["received_bytes"] > 0
    assert reply["skillBindings"] == {"R-00003": "brief"}
    assert [s["id"] for s in reply["skills"] if s["reviewed"]] == ["brief"]
    assert reply["skills"][0]["digest"] == reply["attempts"][1]["skill_digest"]
    assert list(reply["connections"]) == list(reply["spend"]["roles"]) == ["cpo"]
    assert reply["spend"]["roles"]["cpo"]["held"] == "7"
    assert reply["spend"]["workspace"]["held"] == "10"


def compare(pair, view, field, check):
    # One discarded warmup per executable. Each request starts a new process.
    command = ("action", "state", f"view={view}", field)
    expected, _ = call(*pair[0], *command)
    check(expected)
    assert call(*pair[1], *command)[0] == expected, command
    samples = [[], []]
    for i in range(6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *command)
            assert reply == expected, (command, i, index)
            samples[index].append(ms)
    for label, times in zip(("baseline", "candidate"), samples):
        print(
            view,
            field,
            label,
            "median ms",
            round(statistics.median(times), 1),
            list(map(round, times)),
        )


def check_archive(pair):
    for view in ("activity", "search"):
        command = ("action", "state", f"view={view}", "query=archiveprobe")
        hits, _ = call(*pair[0], *command)
        assert hits["window"]["total"] == (2 if view == "search" else 1)
        assert [r["id"] for r in hits["runs"]] == ["R-06789"]
        assert [m["id"] for m in hits["messages"]] == (
            ["M-06789"] if view == "search" else []
        )
        assert [(a["run"], a["number"]) for a in hits["attempts"]] == [("R-06789", 2)]
        assert list(hits["transmissions"]) == ["R-06789"]
        assert call(*pair[1], *command)[0] == hits


def check_edit(cli, root, revision):
    # Exercise the normal authorization and write path after timing read-only
    # comparisons. A binding alone is insufficient without the pinned digest.
    command = ("action", "state", "view=run", "record=R-00003")
    before, _ = call(cli, root, *command)
    fingerprint = before["runs"][0]["fingerprint"]
    call(
        cli,
        root,
        "action",
        "edit",
        "id=R-00003",
        f"fingerprint={fingerprint}",
        "text=Changed by a second reviewer",
        "destination=Offline test only",
    )
    after, _ = call(cli, root, *command)
    assert versions(root)[1] == revision + 1
    assert after["runs"][0]["text"] == "Changed by a second reviewer"
    assert after["runs"][0]["decision"] == "pending"
    assert after["runs"][0]["fingerprint"] != fingerprint
    for field in (
        "attempts",
        "skills",
        "skillBindings",
        "connections",
        "transmissions",
        "spend",
    ):
        assert after[field] == before[field], field
    print("PASS one authorized edit changes review identity and preserves run evidence")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Run both copies with 0.1.8."
    )
    parser.add_argument(
        "--retry-heavy", action="store_true", help="Use 9,000 failed runs."
    )
    args = parser.parse_args()
    cli = BASELINE if args.control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-activity-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline, retry_heavy=args.retry_heavy)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 7 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        target = 7 if args.control else 10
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
        pair = ((BASELINE, baseline), (cli, candidate))
        compare(pair, "activity", "offset=0", lambda reply: check_page(reply, 0))
        compare(pair, "activity", "offset=9950", lambda reply: check_page(reply, 9950))
        compare(pair, "run", "record=R-00003", check_detail)
        check_archive(pair)
        assert versions(baseline) == (schema, revision)
        assert versions(candidate) == (target, revision)
        print(
            "PASS identical Activity, detail, search and filtered history with unchanged revisions"
        )
        check_edit(cli, candidate, revision)
