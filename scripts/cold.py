"""Compare process-cold Windows CLI reads using two copies of a schema 5 desk."""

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

BASELINE = Path("target/baseline-0.1.4/agentdesk.exe").resolve()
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
    assert call(BASELINE, root, "doctor")[0]["version"] == "0.1.4"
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


def compare(pair, view, *fields):
    args = ("action", "state", f"view={view}", *fields)
    # Discard one read per executable to warm the OS cache. Each CLI exits
    # before the next request, so there is no warm engine projection or broker.
    expected, _ = call(*pair[0], *args)
    if view == "overview":
        assert expected["window"]["open_tasks"] == 10003
        assert len(expected["tasks"]) == 6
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
            label,
            "median ms",
            round(statistics.median(times), 1),
            list(map(round, times)),
        )


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    with tempfile.TemporaryDirectory(prefix="desk-cold-") as directory:
        baseline = Path(directory).resolve() / "baseline"
        candidate = baseline.with_name("candidate")
        seed(baseline)
        shutil.copytree(baseline, candidate)
        print("candidate", call(CANDIDATE, candidate, "doctor")[0]["version"])
        pair = [(BASELINE, baseline), (CANDIDATE, candidate)]
        compare(pair, "overview")
        compare(pair, "task", "record=L-10003")
        print("PASS identical process-cold replies")
