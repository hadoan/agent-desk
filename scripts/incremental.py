"""Exercise a real Windows broker on a temporary synthetic 0.1.3 workspace."""

from pathlib import Path
import argparse
import sqlite3
import json
import os
import tempfile
import subprocess
import time
import contextlib

if not __debug__:
    raise RuntimeError("Run with Python assertions enabled")
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument(
    "--baseline-only",
    action="store_true",
    help="Measure the same edit with 0.1.3 in its own temporary directory.",
)
control = parser.parse_args().baseline_only
baseline = Path("target/baseline-0.1.3/agentdesk.exe").resolve()

cli = Path("target/release/agentdesk.exe").resolve()
with tempfile.TemporaryDirectory(prefix="desk-index-") as root:
    env = dict(os.environ, AGENTDESK_DATA_DIR=root)
    args = [str(baseline), "--json", "--workspace", "large"]

    def call(*options, fault=None, label=None):
        before = time.perf_counter()
        result = subprocess.run(
            args + list(options),
            env=env,
            capture_output=True,
            timeout=60,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        if fault:
            assert (
                result.returncode == 1 and json.loads(result.stderr)["code"] == fault
            ), result.stderr
            return
        assert result.returncode == 0, result.stderr
        if label:
            print(
                label,
                len(result.stdout),
                "B",
                round(1000 * (time.perf_counter() - before)),
                "ms",
            )
        return json.loads(result.stdout)

    def load(scope, **fields):
        return call(
            "action",
            "state",
            "view=" + scope,
            *[f"{k}={v}" for k, v in fields.items()],
            label=scope,
        )

    assert call("doctor")["version"] == "0.1.3"
    call("demo", "init", "--template", "demo")
    with contextlib.closing(
        sqlite3.connect((Path(root) / "desk.sqlite").as_uri() + "?mode=rw", uri=True)
    ) as db:
        w = json.loads(
            db.execute("SELECT snapshot FROM spaces WHERE slug='large'").fetchone()[0]
        )
        t = w["data"]["tasks"][0]
        w["data"]["tasks"] = [
            dict(
                t,
                id=f"L-{i:05d}",
                title=f"Inventory check {i:05d}",
                criteria="x" * 1750,
                status="open",
                owner="",
            )
            for i in range(1, 10004)
        ]
        raw = json.dumps(w, separators=(",", ":"))
        assert len(raw) > 16 * 1024 * 1024
        db.execute("UPDATE spaces SET snapshot=? WHERE slug='large'", (raw,))
        db.commit()
        print("synthetic bytes", len(raw))
    if not control:
        args[0] = str(cli)
    health = call("doctor")
    assert health["schema"] == (4 if control else 10)
    print("baseline" if control else "candidate", health["version"])
    host = subprocess.Popen(
        args + ["worker", "start"], env=env, creationflags=subprocess.CREATE_NO_WINDOW
    )
    try:
        for _ in range(40):
            time.sleep(0.25)
            status = call("worker", "status")
            if status.get("broker_pid") == host.pid and status.get("worker"):
                break
        else:
            raise RuntimeError("no broker")
        s = load("overview")
        token = s["window"]["token"]
        assert len(s["tasks"]) == 6 and s["window"]["open_tasks"] == 10003
        assert load("overview", known=token)["window"]["unchanged"]
        rows = load("work", known=token, offset=10000)
        assert [t["id"] for t in rows["tasks"]] == ["L-10001", "L-10002", "L-10003"]
        for term in ["VeNtOrY ChEcK 10003", "l-10003"]:
            hits = load("search", known=token, query=term)
            assert hits["window"]["total"] == 1 and hits["tasks"][0]["id"] == "L-10003"
        hits = load("search", known=token, query="Inventory check", offset=9950)
        assert len(hits["tasks"]) == 50 and hits["window"]["total"] == 10003
        assert len(load("task", known=token, record="L-10003")["tasks"]) == 1
        # Keep a connection open across the edit so we can inspect the WAL.
        database = Path(root) / "desk.sqlite"
        with contextlib.closing(
            sqlite3.connect(database.as_uri() + "?mode=rw", uri=True)
        ) as db:

            def head():
                return db.execute(
                    "SELECT version,snapshot FROM spaces WHERE slug='large'"
                ).fetchone()

            version, header = head()
            if not control:
                assert len(header.encode()) < 65536
                assert db.execute(
                    "SELECT count(*) FROM workspace_records WHERE slug='large' AND kind='tasks'"
                ).fetchone() == (10003,)
            assert db.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone() == (0, 0, 0)
            call("action", "task", "id=L-10003", "title=Corrected item", label="edit")
            wal = database.with_name("desk.sqlite-wal").stat().st_size
            if control:
                current_version, snapshot = head()
                assert current_version == version + 1
                assert (
                    json.loads(snapshot)["data"]["tasks"][-1]["title"]
                    == "Corrected item"
                )
                print(
                    "baseline snapshot bytes", len(snapshot.encode()), "WAL bytes", wal
                )
                raise SystemExit(0)
            assert head() == (version + 1, header)
            changed = db.execute(
                "SELECT record_id FROM workspace_records WHERE slug='large' AND revision>?",
                (version,),
            ).fetchall()
            assert changed == [("L-10003",)], changed
            assert db.execute(
                "SELECT count(*) FROM audit WHERE slug='large' AND version=? AND action='task'",
                (version + 1,),
            ).fetchone() == (1,)
            print(
                "header bytes",
                len(header.encode()),
                "changed records",
                len(changed),
                "WAL bytes",
                wal,
            )
            assert 0 < wal < len(raw) // 10
        call("action", "state", "view=work", "known=" + token, fault="refresh_required")
        n = load("overview", known=token)["window"]["token"]
        assert n != token
        assert load("search", known=n, query="check 10003")["window"]["total"] == 0
        assert (
            load("search", known=n, query="corrected item")["tasks"][0]["id"]
            == "L-10003"
        )
        assert call("worker", "status")["broker_pid"] == host.pid
        part = load("settings", known=n)
        ids = []
        continuations = set()
        while True:
            assert all(not t["criteria"] for t in part["tasks"])
            ids.extend(t["id"] for t in part["tasks"])
            more = part["window"].get("more")
            if not more:
                break
            assert more not in continuations
            continuations.add(more)
            assert len(ids) < 10003
            part = load("settings", known=n, part=more)
        assert ids == [f"L-{i:05d}" for i in range(1, 10004)]
        call("worker", "stop")
        assert host.wait(15) == 0
        assert load("task", record="L-10003")["tasks"][0]["title"] == "Corrected item"
        print("PASS migration, incremental write, search, Settings and cold restart")
    finally:
        if host.poll() is None:
            try:
                call("worker", "stop")
            finally:
                try:
                    host.wait(15)
                except subprocess.TimeoutExpired:
                    host.kill()
                    host.wait()
