"""Exercise the release desktop scheduler and broker in a disposable workspace."""

import argparse
import json
import os
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing
from pathlib import Path

import run_search
import run_writes
from cold import CANDIDATE, call, versions
from transitions import prepare, schedule


def wait_for_host(client, host):
    start = time.monotonic()
    while time.monotonic() - start < 30 and host.poll() is None:
        status, _ = call(*client, "worker", "status")
        if status.get("broker_pid") == host.pid:
            return
        time.sleep(0.1)
    raise RuntimeError("The new desktop did not own the isolated broker")


def evidence(root, revision):
    assert versions(root) == (12, revision)
    with closing(
        sqlite3.connect((root / "desk.sqlite").as_uri() + "?mode=ro", uri=True)
    ) as db:
        raw, updated = db.execute(
            "SELECT payload,revision FROM workspace_records WHERE slug='large' AND kind='flows' AND position=0"
        ).fetchone()
        assert updated == revision
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        return json.loads(raw)


def exercise(root, host, digest, prior, due):
    client = (CANDIDATE, root)
    wait_for_host(client, host)
    run_search.wait_for_draft(root, 12, 10)
    result, _ = call(*client, *run_search.QUERY)
    run, older = result["runs"]
    assert older == prior["runs"][0]
    assert due <= run["created"] < due + 300
    # The schedule also contains the task ID and is a search hit.
    assert result["window"]["total"] == 4 and result["used"] == 2
    assert [t["id"] for t in result["tasks"]] == [run_search.TASK]
    assert [s["id"] for s in result["schedules"]] == ["fixture"]
    assert [a["run"] for a in result["attempts"]] == [older["id"], run["id"]]
    for item in result["runs"]:
        assert (item["agent"], item["task"]) == (run_search.AGENT, run_search.TASK)
        assert (item["status"], item["decision"]) == ("succeeded", "pending")
    detail = run_search.detail(client, result)
    with closing(
        sqlite3.connect((root / "desk.sqlite").as_uri() + "?mode=ro", uri=True)
    ) as db:
        assert db.execute(
            "SELECT payload FROM workspace_fields WHERE slug='large' AND kind='due' AND field='fixture'"
        ).fetchone() == (str(due + 86400),)
        assert db.execute(
            "SELECT payload FROM workspace_records WHERE slug='large' AND kind='scheduled' AND revision=8"
        ).fetchone() == (json.dumps(run["id"]),)
    steps = [
        dict(
            id="draft",
            actor=run_search.AGENT,
            automation="approved_run",
            task=run_search.TASK,
            run=run["id"],
            title="Approve the scheduled result",
        ),
        dict(id="gate", actor="owner", gate=True, title="Owner gate", after=["draft"]),
    ]
    reply, _ = call(
        *client,
        "action",
        "flow_create",
        "name=Scheduled review",
        "steps=" + json.dumps(steps),
    )
    assert reply == {"id": "flow-1", "revision": 1}
    assert evidence(root, 11)["steps"][1]["status"] == "waiting"
    identity = [f"id={run['id']}", f"fingerprint={run['fingerprint']}"]
    call(*client, "action", "decide", *identity, "decision=approved")
    approved = evidence(root, 12)
    assert approved["revision"] == 2 and approved["steps"][1]["status"] == "ready"
    assert run["id"] in approved["steps"][0]["evidence"]
    refreshed, _ = call(*client, *run_search.QUERY)
    assert refreshed["runs"] == [dict(run, decision="approved"), older]
    call(
        *client,
        "action",
        "edit",
        *identity,
        "text=Offline revision",
        "destination=Manual handoff",
    )
    changed = evidence(root, 13)
    assert changed["blocked"] and changed["revision"] == 3
    assert changed["steps"] == approved["steps"]
    final, _ = call(*client, *run_search.QUERY)
    edited, previous = final["runs"]
    assert previous == older and edited["decision"] == "pending"
    assert (
        edited["text"] == "Offline revision"
        and edited["fingerprint"] != run["fingerprint"]
    )
    assert run_search.detail(client, final)["attempts"] == detail["attempts"]
    history, _ = call(
        *client,
        "action",
        "draft-history",
        f"id={edited['id']}",
        f"fingerprint={edited['fingerprint']}",
    )
    assert history["fingerprint"] == edited["fingerprint"]
    assert "review" not in history
    (revision,) = history["revisions"]
    for field in ("text", "destination", "fingerprint"):
        assert revision[field] == run[field]
    assert revision["review"]["actor"] == revision["editor"] == "owner"
    assert revision["review"]["decision"] == "approved"
    assert run_writes.archive(root, 3) == digest
    wait_for_host(client, host)
    print(
        "PASS scheduled membership, next due time, workflow gate, invalidation, search and evidence"
    )


def verify_choices(client, host):
    """Check editor inputs and the full review behind the latest run link."""
    wait_for_host(client, host)
    initial = versions(client[1])
    dashboard, _ = call(*client, "action", "state", "view=dashboard")
    known = "known=" + dashboard["window"]["token"]

    def read(view, *extra):
        page, _ = call(*client, "action", "state", f"view={view}", known, *extra)
        assert page["window"]["scope"] == view and not page["window"].get("more")
        assert page["board"]["workspace"] == "large"
        return page

    fresh = read("roster")
    assigned = read("roster", f"record={run_search.AGENT}")
    schedule_options = read("schedule_options")
    for page in [fresh, assigned, schedule_options]:
        assert not any(
            page[key]
            for key in [
                "attempts",
                "messages",
                "notes",
                "transmissions",
                "skillBindings",
            ]
        )
        assert [a["id"] for a in page["agents"]] == [
            a["id"] for a in dashboard["agents"]
        ]
        assert all(not a["goal"] for a in page["agents"])
    assert not fresh["tasks"] and not fresh["runs"] and not fresh["grants"]
    assert assigned["skills"] == fresh["skills"]
    assert any(s["id"] == "brief" for s in assigned["skills"])
    assert all(
        s["reviewed"] and not s["text"] and not s["path"] for s in assigned["skills"]
    )
    assert [t["id"] for t in assigned["tasks"]] == [run_search.TASK]
    assert not schedule_options["runs"] and not schedule_options["skills"]
    schedule_tasks = schedule_options["tasks"]
    assert len(schedule_tasks) == 1001 and schedule_tasks[-1]["id"] == run_search.TASK
    assert all(not t["title"] and not t["criteria"] for t in schedule_tasks)
    (link,) = assigned["runs"]
    assert link["status"] == "succeeded" and not link["text"] and not link["input"]
    full = read("run", f"record={link['id']}")
    (draft,) = full["runs"]
    assert draft["id"] == link["id"] and draft["text"] == "Offline revision"
    assert draft["decision"] == "pending" and full["attempts"][0]["run"] == link["id"]
    assert versions(client[1]) == initial
    wait_for_host(client, host)
    print(
        "PASS member choices, 1,001 schedule options and latest review evidence at one revision"
    )


def verify_statement(client, host):
    """Match one prior unknown in the archived ledger through the Windows broker."""
    wait_for_host(client, host)
    root = client[1]
    raw = json.dumps(
        dict(
            workspace="large",
            currency="EUR",
            rows=[
                dict(
                    reference="synthetic-line-2",
                    agent="cto",
                    run="other",
                    month="2025-01",
                    actual="2",
                )
            ],
        ),
        separators=(",", ":"),
    )
    args = ("action", "spend-preview", "statement=" + raw)
    before, _ = call(*client, "action", "state", "view=dashboard")
    assert before["spend"]["workspace"]["held"] == "10"
    assert before["spend"]["workspace"]["spent"] is None
    review, _ = call(*client, *args)
    assert versions(root) == (12, 13)
    assert review["rows"][0]["already_matched"] is False
    assert review["total"] == "2" and review["workspace"] == "large"
    result, _ = call(
        *client,
        "action",
        "spend-reconcile",
        "statement=" + raw,
        "confirm=large",
        "fingerprint=" + review["fingerprint"],
    )
    assert result == review
    repeated, _ = call(*client, *args)
    assert repeated["rows"][0]["already_matched"] is True
    assert versions(root) == (12, 14)
    settings, _ = call(*client, "action", "state", "view=settings")
    assert settings["board"]["workspace"] == "large"
    after, _ = call(*client, "action", "state", "view=dashboard")
    assert after["spend"]["workspace"] == settings["spend"]["workspace"]
    totals = after["spend"]["workspace"]
    assert (
        totals["held"] == "7" and totals["unknown"] == "0" and totals["spent"] == "11"
    )
    with closing(
        sqlite3.connect((root / "desk.sqlite").as_uri() + "?mode=ro", uri=True)
    ) as db:
        assert db.execute(
            "SELECT kind,field FROM workspace_fields WHERE slug='large' AND revision=14"
        ).fetchall() == [("entries", "other")]
        assert not db.execute(
            "SELECT 1 FROM workspace_records WHERE slug='large' AND revision=14"
        ).fetchone()
        assert db.execute(
            "SELECT actor,action FROM audit WHERE slug='large' AND version=14"
        ).fetchone() == ("owner", "spend-reconcile")
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    wait_for_host(client, host)
    print(
        "PASS exact match, one changed entry in 40,000, no replay, carried hold and Settings totals"
    )


def verify_handoff(client, host):
    """Check linked assignments via the running desktop, including after ack."""
    wait_for_host(client, host)
    task = "custodyprobe"
    call(
        *client,
        "action",
        "task",
        f"id={task}",
        "title=Verify the offline findings",
        "criteria=Verify two examples",
    )
    call(
        *client,
        "action",
        "handoff",
        f"task={task}",
        "previous=",
        f"agent={run_search.AGENT}",
        "text=Check the archive",
        "evidence=Archive 19",
    )
    query = ("action", "state", "view=task", f"record={task}")
    before, _ = call(*client, *query)
    (first,) = before["messages"]
    assert first["sender"] == "owner" and first["correlation"] == first["id"]
    call(*client, "action", "ack", f"id={first['id']}")
    call(
        *client,
        "action",
        "handoff",
        f"task={task}",
        f"previous={run_search.AGENT}",
        "agent=owner",
        f"parent={first['id']}",
        "text=Review the findings",
        "evidence=Custody note 19",
    )
    after, _ = call(*client, *query)
    original, child = after["messages"]
    assert original == dict(first, ack=True)
    assert child["sender"] == run_search.AGENT
    assert child["agent"] == after["tasks"][0]["owner"] == "owner"
    assert child["parent"] == child["correlation"] == first["id"]
    assert child["depth"] == 2 and child["criteria"] == "Verify two examples"
    found, _ = call(*client, "action", "state", "view=search", "query=CUSTODY NOTE")
    assert found["messages"] == [child]
    brief, _ = call(*client, "brief")
    assert "flow-1" not in brief["decision"] and "run " in brief["decision"]
    wait_for_host(client, host)
    print("PASS draft history, handoff chain, search, acknowledgement and brief")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--shortcut", choices=["Ctrl+Shift+F9", "Ctrl+Shift+F10", "Ctrl+Shift+F11"]
    )
    parser.add_argument(
        "--billing",
        action="store_true",
        help="Reconcile a synthetic statement after checking archived evidence.",
    )
    parser.add_argument(
        "--handoff", action="store_true", help="Verify a synthetic handoff chain."
    )
    args = parser.parse_args()
    desktop = CANDIDATE.with_name("agentdesk-desktop.exe")
    if not desktop.is_file():
        raise FileNotFoundError(desktop)
    root = Path(tempfile.mkdtemp(prefix="desk-review-Prüfung-ĐIỆN-")).resolve()
    print("Temporary data:", root)
    digest, prior = prepare(root)
    due, _ = schedule(root)
    if args.shortcut:
        (root / "desktop-shortcut-v1.local").write_text(args.shortcut, encoding="utf-8")
    host = subprocess.Popen(
        [desktop], env=dict(os.environ, AGENTDESK_DATA_DIR=str(root))
    )
    print("Desktop PID:", host.pid)
    exercise(root, host, digest, prior, due)
    verify_choices((CANDIDATE, root), host)
    if args.billing:
        verify_statement((CANDIDATE, root), host)
    if args.handoff:
        verify_handoff((CANDIDATE, root), host)
    print("Search for runprobe, inspect the two pending drafts and choose Quit.")
