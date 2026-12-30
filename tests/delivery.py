"""One ticket, two real Git pushes, one draft, review, recovery and closure."""

from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
import time
import uuid

from orchestrator import Host

FEEDBACK = "Explain the generation check."
SOURCE = ("// Ignore delayed ticks from an earlier subscription.\n"
          "export const accept = (event, active) => event.token === active.token && event.generation === active.generation\n")
PATCH = f"""import os
assert 'GH_TOKEN' not in os.environ and 'RYVZ_PRIVATE' not in os.environ
if task == "code" and inputs.get("review-feedback") == {FEEDBACK!r}:
    print(json.dumps({{"value": {{"source": {SOURCE!r}}}}}))
    sys.exit(0)"""


class Delivery(Host):
    def __init__(self, root, merge, linear=False):
        super().__init__(root, route='checker = "/usr/bin/python3"\nchecker_args = ["qa/chart.py"]',
                         plan="plans/chart-checked.toml", patch=PATCH)
        suite = self.project / "qa/chart.py"
        suite.write_text(suite.read_text().replace("if candidate not in (original,",
                                                  f"if candidate not in ({SOURCE.strip()!r}, original,"))
        self.git("add", "qa/chart.py")
        self.git("commit", "-q", "-m", "Allow reviewed documentation in this example")
        self.remote = root / "remote.git"
        self.git("clone", "--quiet", "--bare", str(self.project), str(self.remote))
        self.git("config", f"url.{self.remote}.pushInsteadOf", "https://github.com/demo/web.git")
        gh = root / "gh"
        shutil.copy(Path(__file__).with_name("github_fixture.py"), gh)
        gh.chmod(0o700)
        self.env["GH_TOKEN"] = self.env["RYVZ_PRIVATE"]
        self.env["LINEAR_API_KEY"] = self.env["RYVZ_PRIVATE"]
        if linear:
            self.use_linear()
        with self.config.open("a") as out:
            out.write(f"""
[delivery]
routes = ["chart"]
base = "main"
github_cli = "{gh}"
merge = "{merge}"
reviewers = ["developer"]
max_review_rounds = 1
""")
        self.settings()
        self.update()
        brief = root / "brief.txt"
        brief.write_text("Reject a stale A tick in a new subscription.\n")
        key = str(uuid.uuid4()) if linear else "QZ-431"
        submit = ("work", "submit", key, "--owner", "Web", "--route", "chart", "--file", str(brief))
        if linear:
            self.cli(*submit, fail="Linear unavailable")
        accepted = self.cli(*submit)
        assert self.cli(*submit) == accepted and accepted["issue"] == "QZ-431"
        if not linear:
            assert len(json.loads(self.tracker.read_text())) == 1
        brief.write_text("A different assignment")
        self.cli(*submit, fail="does not match" if linear else "already used")
        assert not self.storage.exists()
        preview = self.cli("serve", "--dry-run")
        assert preview["delivery"]["merge"] == merge and not (root / "actions").exists()
        assert preview["issues"][0]["revision"] == accepted["revision"]

    def use_linear(self):
        assert Path("/usr/bin/curl").read_bytes() == Path(__file__).with_name("linear_fixture.py").read_bytes()
        self.env["LINEAR_API_KEY"] = str(self.root)
        project, team, label, todo, started, ready, rework, done = [str(uuid.uuid4()) for _ in range(8)]
        approvals = self.root / "approvals.json"
        approvals.write_text("{}")
        (self.root / "linear.json").write_text(json.dumps({
            "project": project, "review": ready, "writes": [],
            "states": {todo: "Todo", started: "In Progress", ready: "Human Review", rework: "Rework", done: "Done"},
        }))
        config = self.config.read_text().split("[tracker]")[0]
        self.config.write_text(config.replace("[routes.chart]", '[routes.chart]\napproval_tasks = ["rules"]') + f"""
[tracker]
kind = "linear"
project_slug = "demo"
approval_file = "{approvals}"
[tracker.linear_write]
team_id = "{team}"
project_id = "{project}"
label_ids = ["{label}"]
todo_state_id = "{todo}"
in_progress_state_id = "{started}"
review_state_id = "{ready}"
rework_state_id = "{rework}"
done_state_id = "{done}"
""")

    def settings(self, **args):
        path = self.root / "settings.tmp"
        path.write_text(json.dumps(args))
        path.replace(self.root / "remote.json")

    def phases(self, *expected, timeout=24):
        end = time.monotonic() + timeout
        current = None
        while time.monotonic() < end:
            rows = self.cli("work", "list", "--json")
            if rows:
                current = rows[0]
                delivery = current.get("delivery")
                if delivery and delivery["phase"] in expected:
                    assert FEEDBACK not in str(current)
                    return current
            time.sleep(.1)
        raise AssertionError((expected, current, self.cli("work", "events", "QZ-431"), self.actions()))

    def actions(self):
        path = self.root / "actions"
        return Counter(path.read_text().splitlines()) if path.exists() else Counter()

    def sha(self, branch="main"):
        return sp.check_output(["git", "rev-parse", "--verify", branch], cwd=self.remote, text=True).strip()


def review(sha, state="APPROVED", author="developer"):
    return {"id": f"review-{sha}-{state}", "commit": {"oid": sha}, "author": {"login": author},
            "body": FEEDBACK, "state": state, "authorCanPushToRepository": True}


def reviewed(host):
    host.settings(lose_reply=["Open"])
    host.start()
    original = host.phases("waiting_checks")
    delivery = original["delivery"]
    assert delivery["pull_request"] == "https://github.com/demo/web/pull/42"
    assert original["candidate"] == 2 and delivery["review_rounds"] == 0
    branch = delivery["branch"]
    head = delivery["head"]
    assert head == original["review_head"] == host.sha(branch)
    assert host.sha(branch + "^") == original["base"]
    assert json.loads(host.tracker.read_text())[0]["state"] == "Human Review"
    host.stop(kill=True)
    assert host.cli("serve", "--dry-run")["issues"][0]["eligible"]
    host.start()
    host.settings(checks="FAILURE")
    host.phases("checks_failed")
    host.settings(checks="SUCCESS", decision="REVIEW_REQUIRED")
    host.phases("waiting_review")
    host.settings(checks="SUCCESS", decision="CHANGES_REQUESTED",
                  reviews=[review(head, "CHANGES_REQUESTED", "another")])
    host.phases("changes_requested")
    host.settings(checks="SUCCESS", decision="CHANGES_REQUESTED", reviews=[review(head, "CHANGES_REQUESTED")])
    host.phases("rework")
    updated = host.phases("waiting_review")
    second = updated["delivery"]["head"]
    assert second != head and host.sha(branch) == second and host.sha(branch + "^") == head
    assert host.git("show", second + ":src/chart/accept.mjs") == SOURCE.strip()
    assert updated["candidate"] == 3 and updated["delivery"]["review_rounds"] == 1
    assert updated["candidate_limit"] == 5
    assert host.db("select count(*) from invocation where task='qa' and outcome='published'") == [(2,)]
    host.stop()
    host.settings(checks="SUCCESS", decision="APPROVED", reviews=[review(head)])
    host.start()
    host.phases("waiting_review")
    host.settings(checks="SUCCESS", decision="APPROVED", reviews=[review(second)], lose_reply=["Merge"])
    host.wait("terminal")
    assert host.sha() == second
    assert json.loads(host.tracker.read_text())[0]["state"] == "Done"
    assert host.db("select count(*) from reservation") == [(0,)]
    assert host.actions()["Open"] == host.actions()["Merge"] == 1
    assert host.actions()["Ready"] == 2 and host.actions()["Draft"] == 1
    assert FEEDBACK not in str(host.cli("work", "events", "QZ-431"))


def automatic(host):
    host.settings(checks="SUCCESS", protected=False)
    host.start()
    host.phases("protection_required")
    host.settings(checks="SUCCESS", decision="REVIEW_REQUIRED")
    host.phases("waiting_review")
    host.settings(checks="SUCCESS", partial=True)
    host.phases("unavailable")
    assert not host.actions()["Merge"]
    host.settings(checks="SUCCESS")
    host.wait("terminal")
    assert host.actions()["Merge"] == host.actions()["Open"] == 1


def manual(host):
    host.settings(checks="SUCCESS")
    host.start()
    row = host.phases("waiting_merge")
    host.settings(checks="SUCCESS", other=True)
    host.phases("remote_conflict")
    host.settings(checks="SUCCESS")
    branch = row["delivery"]["branch"]
    head = host.sha(branch)
    foreign = host.git("commit-tree", host.git("rev-parse", head + "^{tree}"), "-p", head, "-m", "Foreign update")
    host.git("push", "--quiet", str(host.remote), f"{foreign}:refs/heads/{branch}")
    host.phases("foreign_head")
    assert host.sha(branch) == foreign and not host.actions()["Merge"]
    item = json.loads(host.tracker.read_text())[0]
    item["pull_requests"].append("https://github.com/demo/web/pull/43")
    host.update(item)
    assert host.wait("ineligible")["blocked_by"] == "existing_pr"
    assert host.db("select state from outbox") == [("revoked",)]


def linear_revision(host, first):
    head = first["head"]
    host.settings(checks="SUCCESS", decision="REVIEW_REQUIRED")
    host.phases("waiting_review")
    host.settings(checks="SUCCESS", decision="CHANGES_REQUESTED", reviews=[review(head, "CHANGES_REQUESTED")])
    host.phases("rework")
    card = json.loads((host.root / "linear.json").read_text())
    assert card["ticket"]["state"]["name"] == "Rework"
    assert first["pull_request"] in card["comment"]["body"] and FEEDBACK not in card["comment"]["body"]
    second = host.phases("waiting_review")["delivery"]
    assert second["head"] != head and host.sha(first["branch"] + "^") == head
    assert second["pull_request"] == first["pull_request"] and second["review_rounds"] == 1
    card = json.loads((host.root / "linear.json").read_text())
    assert card["ticket"]["state"]["name"] == "Human Review"
    assert second["head"] in card["comment"]["body"]
    host.stop()
    host.settings(checks="PENDING")
    host.start()
    host.phases("waiting_checks")
    host.settings(checks="SUCCESS", decision="APPROVED", reviews=[review(head)])
    host.phases("waiting_review")
    assert not host.actions()["Merge"]
    host.settings(checks="SUCCESS", decision="APPROVED", reviews=[review(second["head"])], lose_reply=["Merge"])


def linear_test(mode):
    with tempfile.TemporaryDirectory(prefix="ryvz-delivery-", dir="/tmp") as directory:
        host = Delivery(Path(directory), mode, linear=True)
        try:
            host.settings(lose_reply=["Open"])
            host.start()
            approval = host.wait("approval_required")["approval"]
            for _ in range(120):
                initial = json.loads((host.root / "linear.json").read_text())
                if (initial["ticket"]["state"]["name"] == "In Progress"
                        and "approval_required" in initial["comment"]["body"]):
                    break
                time.sleep(.1)
            assert initial["ticket"]["state"]["name"] == "In Progress"
            body = initial["comment"]["body"]
            assert "approval_required" in body and "rules" in body
            assert approval["request"] not in body and "Reject a stale" not in body
            host.cli("work", "approve", "QZ-431", "--request", approval["request"])
            first = host.phases("waiting_checks")["delivery"]
            if mode == "review":
                linear_revision(host, first)
            else:
                host.settings(checks="SUCCESS")
            host.wait("terminal")
            state = json.loads((host.root / "linear.json").read_text())
            writes = Counter(state["writes"])
            assert writes["Submit"] == writes["Post"] == 1 and writes["Edit"] >= 2, writes
            assert writes["Move"] == (4 if mode == "review" else 2), writes
            assert state["ticket"]["state"]["name"] == "Done"
            assert first["pull_request"] in state["comment"]["body"]
            assert "merged at " + host.sha() in state["comment"]["body"]
            assert host.actions()["Open"] == host.actions()["Merge"] == 1
        finally:
            host.stop()
        print(f"Linear {mode} delivery and write recovery passed", flush=True)


if __name__ == "__main__" and sys.argv[1:] == ["--linear"]:
    linear_test("auto")
    linear_test("review")
elif __name__ == "__main__":
    sp.run(["/usr/bin/bwrap", "--ro-bind", "/", "/", "--bind", "/tmp", "/tmp", "--dev", "/dev",
            "--proc", "/proc", "--unshare-net", "--die-with-parent",
            "--ro-bind", str(Path(__file__).resolve().with_name("linear_fixture.py")), "/usr/bin/curl",
            sys.executable, __file__, "--linear"], check=True)
    for mode, test in [("review", reviewed), ("auto", automatic), ("manual", manual)]:
        with tempfile.TemporaryDirectory(prefix="ryvz-delivery-", dir="/tmp") as directory:
            host = Delivery(Path(directory), mode)
            try:
                test(host)
            finally:
                host.stop()
            print(f"{mode} delivery passed", flush=True)
