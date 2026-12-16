"""Compare process-cold Windows CLI reads before and after the schema 11 upgrade."""

import argparse
import json
import os
import shutil
import sqlite3
import statistics
import subprocess
import tempfile
import time
from contextlib import closing
from pathlib import Path

BASELINE = Path("target/baseline-0.1.6/agentdesk.exe").resolve()
CANDIDATE = Path("target/release/agentdesk.exe").resolve()


def call(cli, root, *args):
    env = dict(os.environ, AGENTDESK_DATA_DIR=str(root))
    start = time.perf_counter()
    result = subprocess.run(
        [cli, "--json", "--workspace", "large", *args],
        env=env,
        stdout=subprocess.PIPE,
        timeout=60,
        check=True,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    ms = 1000 * (time.perf_counter() - start)
    return json.loads(result.stdout), ms


def seed(root):
    info, _ = call(BASELINE, root, "doctor")
    assert (info["version"], info["schema"]) == ("0.1.6", 5)
    call(BASELINE, root, "demo", "init", "--template", "demo")
    uri = (root / "desk.sqlite").as_uri() + "?mode=rw"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        body = db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[
            0
        ]
        data = json.loads(body)
        task = data["data"]["tasks"][0]
        data["data"]["tasks"] = [
            dict(
                task,
                id=f"L-{i:05d}",
                title=f"Inventory check {i:05d}",
                criteria="x" * 1750,
                owner="",
                status="open",
            )
            for i in range(1, 10004)
        ]
        raw = json.dumps(data, separators=(",", ":"))
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
    # Promote through the old engine. Exclude migration and first save from timing.
    call(BASELINE, root, "pause-all")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        assert db.execute(
            "SELECT count(*) FROM workspace_records WHERE slug='large' AND kind='tasks'"
        ).fetchone() == (10003,)
    print("10,003 normalized tasks from", len(raw.encode()), "bytes of source JSON")


def versions(root):
    uri = (root / "desk.sqlite").as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True)) as db:
        return db.execute(
            "SELECT (SELECT max(version) FROM _sqlx_migrations WHERE success=1), "
            "version FROM spaces WHERE slug='large'"
        ).fetchone()


def compare(pair, view, *fields):
    args = ("action", "state", f"view={view}", *fields)
    # Discard one read per executable to warm the OS cache. Each CLI exits
    # before the next request, so there is no warm engine projection or broker.
    expected, _ = call(*pair[0], *args)
    if view == "overview":
        assert expected["window"]["open_tasks"] == 10003
        assert len(expected["tasks"]) == 6
    elif view == "work":
        assert expected["window"]["total"] == 10003
        assert expected["window"]["offset"] == 10000
        assert [t["id"] for t in expected["tasks"]] == ["L-10001", "L-10002", "L-10003"]
    else:
        assert [t["id"] for t in expected["tasks"]] == ["L-10003"]
        assert expected["tasks"][0]["criteria"] == "x" * 1750
    assert call(*pair[1], *args)[0] == expected, view
    samples = [[], []]
    for i in range(6):
        for index in (i % 2, 1 - i % 2):
            reply, ms = call(*pair[index], *args)
            assert reply == expected, (view, index, i)
            samples[index].append(ms)
    for label, times in zip(("baseline", "candidate"), samples):
        print(
            view,
            *fields,
            label,
            "median ms",
            round(statistics.median(times), 1),
            list(map(round, times)),
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--control", action="store_true", help="Run both copies with 0.1.6."
    )
    control = parser.parse_args().control
    cli = BASELINE if control else CANDIDATE
    with tempfile.TemporaryDirectory(prefix="desk-cold-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        schema, revision = versions(baseline)
        assert schema == 5 and versions(candidate) == (schema, revision)
        info, first_ms = call(cli, candidate, "doctor")
        target = 5 if control else 11
        assert info["schema"] == target and info["health"] == "ok"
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
        pair = [(BASELINE, baseline), (cli, candidate)]
        compare(pair, "overview")
        compare(pair, "task", "record=L-10003")
        compare(pair, "work", "offset=10000")
        compare(pair, "work", "offset=99999")
        assert versions(baseline) == (schema, revision)
        assert versions(candidate) == (target, revision)
        print("PASS identical process-cold replies")
