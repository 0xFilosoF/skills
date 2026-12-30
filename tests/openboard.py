"""Opt-in Linux release check. Use only a disposable OpenBoard v0.3.0 store."""

from collections import Counter
import json
import os
from pathlib import Path
import subprocess as sp

from orchestrator import TASKS, run_checked_test


def openboard(host):
    binary = Path(os.environ["RYVZ_TEST_OPENBOARD"])
    if not binary.is_absolute() or not binary.is_file():
        raise ValueError("Set RYVZ_TEST_OPENBOARD to the absolute path of the reviewed CLI")
    # OpenBoard requires an existing store. Hide the real home, network and
    # service state. Only the test driver passes data between the two stores.
    root = host.root / "board"
    root.mkdir()
    (root / "test.sqlite").touch(mode=0o600)

    def board(*args):
        return json.loads(sp.check_output([
            "/usr/bin/bwrap", "--unshare-all", "--die-with-parent", "--new-session",
            "--ro-bind", "/usr", "/usr", "--ro-bind", "/lib", "/lib",
            "--ro-bind-try", "/lib64", "/lib64", "--proc", "/proc", "--dev", "/dev",
            "--bind", root, "/data", "--ro-bind", binary, "/openboard",
            "--clearenv", "--setenv", "HOME", "/data", "--chdir", "/data",
            "--", "/openboard", "--store", "/data/test.sqlite", *args,
        ], timeout=10))

    board("project-add", "Candidate", "--key", "QZ")
    board("label-add", "QZ", "ryvz-ready")
    report = "Reject an old A tick after A to B to A."
    titles = ["Stale tick", "Follow-up", "Another agent", "Unreviewed"]
    for title in titles:
        board("add", "QZ", title, "--notes", report, "--status", "todo", "--label", "ryvz-ready")
    board("link", "QZ-1", "blocks", "QZ-2")
    board("claim", "QZ-3", "--agent", "peer")  # discard the private claim key
    assert board("next", "QZ")["id"] == "QZ-1"

    # Host decisions are independent of labels. This fixed, single-writer
    # fixture has one board, one route and no project renames or ID reuse.
    reviewed = {f"QZ-{i}": (title, report) for i, title in enumerate(titles[:3], 1)}

    def refresh():
        rows = []
        for summary in board("tasks", "QZ", "--all"):
            ticket = summary["id"]
            card = board("show", ticket)
            blocker = None
            if card.get("blocked"):
                blocker = next(link["target"] for link in card["links"] if link["relation"] == "blocked_by")
            rows.append(dict(
                tenant="local", uuid=ticket, issue=ticket, route="chart", owner="Web",
                state={"todo": "Todo", "doing": "In Progress", "done": "Done"}[card["status"]],
                report=card["notes"], labels=card["labels"], claimed=bool(card.get("agent")),
                blocked_by=blocker, approved=reviewed.get(ticket) == (card["title"], card["notes"]),
            ))
        host.update(*rows)

    refresh()
    preview = host.cli("serve", "--dry-run")
    assert {row["issue"]: row["exclusion"] for row in preview["issues"]} == {
        "QZ-1": None, "QZ-2": "blocked", "QZ-3": "human_claim", "QZ-4": "approval_required",
    }
    host.start()
    first = host.wait("human_review", "QZ-1")
    assert first["candidate"] == 2 and first["review_head"] and first["snapshot"]
    events = host.cli("work", "events", "QZ-1")
    assert Counter(row["task"] for row in events if row["event"] == "started") == TASKS
    # A board adapter can display supervisor state without giving the worker a claim.
    card = board("show", first["issue"])
    assert card["status"] == "todo" and card["notes"] == report
    if first["state"] == "human_review" and first["review_head"]:
        board("edit", first["issue"], "--status", "doing")
    assert board("show", "QZ-1")["status"] == "doing"
    refresh()
    assert host.wait("human_review", first["issue"])["review_head"] == first["review_head"]
    board("edit", "QZ-1", "--status", "done")
    assert board("next", "QZ")["id"] == "QZ-2"
    refresh()
    host.wait("terminal", "QZ-1")
    assert host.wait("human_review", "QZ-2")["candidate"] == 2
    board("edit", "QZ-2", "--notes", "Changed after review")
    refresh()
    revoked = host.wait("ineligible", "QZ-2")
    assert revoked["snapshot"] is None and revoked["review_head"] is None
    for ticket in ("QZ-3", "QZ-4"):
        assert host.wait("ineligible", ticket)["candidate"] == 0


if __name__ == "__main__":
    run_checked_test(openboard)
