#!/usr/bin/python3 -I
"""Bind over curl in a private network namespace for the Linear contract test."""

import json
from pathlib import Path
import sys

assert sys.argv[-1] == "https://api.linear.app/graphql"
assert "@-" in sys.argv and "--disable" in sys.argv
header = sys.stdin.readline().strip()
assert header.startswith("Authorization: /tmp/ryvz-delivery-")
root = Path(header.split(" ", 1)[1])
assert str(root) not in str(sys.argv)
request = json.loads(Path(sys.argv[-2][1:]).read_text())
op = request["query"].split()[1].split("(")[0]
args = request["variables"]
store = root / "linear.json"
state = json.loads(store.read_text())
viewer = {"id": "operator"}
ticket = state.get("ticket")
comment = state.get("comment")


def nodes(values):
    return {"nodes": values, "pageInfo": {"hasNextPage": False}}


def workflow(value):
    return {"id": value, "name": state["states"][value]}


if op == "Queue":
    if ticket and (root / "pr.json").exists():
        ticket["attachments"] = nodes([{"url": "https://github.com/demo/web/pull/42"}])
        if ticket["state"]["name"] in ("Todo", "In Progress"):
            ticket["state"] = workflow(state["review"])
    result = {"organization": {"id": "tenant"}, "projects": {"nodes": [
        {"id": state["project"], "issues": nodes([ticket] if ticket else [])}
    ]}}
elif op == "Submit":
    record = args["input"]
    assert not ticket and record["projectId"] == state["project"]
    state["ticket"] = {"id": record["id"], "team": {"id": record["teamId"]},
                       "identifier": "QZ-431", "title": record["title"], "description": record["description"],
                       "priority": 1, "createdAt": "2026-01-01", "state": workflow(record["stateId"]),
                       "assignee": None, "labels": nodes([{"name": "ryvz-ready"}]),
                       "attachments": nodes([]), "inverseRelations": nodes([])}
    result = {"issueCreate": {"success": True, "issue": state["ticket"]}}
elif op == "Status":
    assert not comment or comment["id"] == args["id"]
    result = {"viewer": viewer, "comments": nodes([comment] if comment else [])}
elif op in ("Post", "Edit"):
    assert (op == "Post") == (not comment)
    assert args["issue"] == ticket["id"] and (not comment or args["id"] == comment["id"])
    state["comment"] = {"id": args["id"], "body": args["body"], "user": viewer, "issue": {"id": ticket["id"]}}
    field = "commentCreate" if op == "Post" else "commentUpdate"
    result = {field: {"success": True, "comment": state["comment"]}}
else:
    assert op == "Move" and args["id"] == ticket["id"]
    ticket["state"] = workflow(args["state"])
    result = {"issueUpdate": {"success": True, "issue": ticket}}

if op not in ("Queue", "Status"):
    state["writes"].append(op)
    tmp = root / "linear-next"
    tmp.write_text(json.dumps(state))
    tmp.replace(store)
    if op in ("Post", "Submit"):
        sys.exit(1)  # Server committed the write, client lost its reply.
print(json.dumps({"data": result}))
