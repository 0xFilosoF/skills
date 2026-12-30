#!/usr/bin/python3 -I
"""Offline GitHub CLI double. Read heads from a real bare repository."""

import json
import os
from pathlib import Path
import subprocess as sp
import sys

assert sys.argv[1:] == ["api", "graphql", "--hostname", "github.com", "--input", "-"]
assert os.environ["GH_TOKEN"].startswith("ryvz-secret-canary-")
assert not {"LINEAR_API_KEY", "RYVZ_PRIVATE", "SSH_AUTH_SOCK"} & os.environ.keys()
root = Path(__file__).parent
repo = root / "remote.git"
pr = root / "pr.json"
packet = json.load(sys.stdin)
assert "Reject a stale" not in str(packet)
op = packet["query"].split()[1].split("(")[0]
args = packet["variables"]
settings = json.loads((root / "remote.json").read_text())
viewer = {"login": "publisher"}
pull = json.loads(pr.read_text()) if pr.exists() else None


def resolve(ref):
    result = sp.run(["git", "rev-parse", "--verify", ref], cwd=repo, text=True, capture_output=True)
    return result.stdout.strip() if not result.returncode else None


def connection(values):
    return {"pageInfo": {"hasNextPage": False}, "nodes": values}


with (root / "actions").open("a") as log:
    print(op, file=log)

if op == "Delivery":
    assert args["owner"] == "demo" and args["repo"] == "web"
    sha = resolve(args["ref"])
    target = {"oid": sha, "statusCheckRollup": {"state": settings.get("checks", "PENDING")}}
    rule = {"requiresStatusChecks": True, "requiresStrictStatusChecks": True,
            "requiredStatusCheckContexts": ["tests"], "isAdminEnforced": True,
            "requiresApprovingReviews": settings.get("decision") is not None, "requiredApprovingReviewCount": 1}
    if pull:
        pull.update(headRefOid=sha or pull["headRefOid"], latestOpinionatedReviews=connection(settings.get("reviews", [])),
                    mergeStateStatus="CLEAN", mergeable="MERGEABLE", viewerCanMergeAsAdmin=False,
                    reviewDecision=settings.get("decision"), autoMergeRequest=None, isInMergeQueue=False)
        if settings.get("other"):
            pull["author"] = {"login": "other"}
        if settings.get("closed"):
            pull["state"] = "CLOSED"
    result = {"viewer": viewer, "repository": {
        "id": "repo", "nameWithOwner": "demo/web",
        "base": {"target": {"oid": resolve(args["base"])},
                 "branchProtectionRule": rule if settings.get("protected", True) else None},
        "head": {"target": target} if sha else None,
        "pullRequests": connection([pull] if pull else []),
    }}
elif op == "Open":
    values = args["input"]
    assert values["draft"] and values["repositoryId"] == "repo" and not pull
    pull = dict(id="pr", number=42, headRepository={"id": "repo"}, author=viewer,
                headRefName=values["headRefName"], baseRefName=values["baseRefName"],
                headRefOid=resolve(values["headRefName"]), state="OPEN", isDraft=True, body=values["body"])
    assert pull["headRefOid"]
    result = {"createPullRequest": {"pullRequest": pull}}
else:
    assert args["id"] == pull["id"]
    if op == "Merge":
        assert args["head"] == resolve(pull["headRefName"])
        assert "expectedHeadOid:$head" in packet["query"]
        assert settings["checks"] == "SUCCESS" and settings.get("protected", True)
        assert not pull["isDraft"]
        pull["state"] = "MERGED"
        sp.run(["git", "update-ref", "refs/heads/main", args["head"]], cwd=repo, check=True)
        field = "mergePullRequest"
    else:
        assert op in ("Ready", "Draft")
        pull["isDraft"] = op == "Draft"
        field = "convertPullRequestToDraft" if pull["isDraft"] else "markPullRequestReadyForReview"
    result = {field: {"pullRequest": pull}}

if op != "Delivery":
    pr.write_text(json.dumps(pull))
    if op in settings.get("lose_reply", []):
        sys.exit(1)
if settings.get("partial"):
    print(json.dumps({"data": result, "errors": [{"message": "partial"}]}))
else:
    print(json.dumps({"data": result}))
