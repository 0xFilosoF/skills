"""One real supervisor, CLI and Git checkout per test. No network or provider."""

from collections import Counter
import json
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time

from isolated import BIN, PLAN, TASKS, digest, init, prepare


def issue(number=431, route="chart", **changes):
    return dict({
        "issue": f"QZ-{number}", "tenant": "demo", "uuid": f"unique-{number}",
        "owner": "Web", "state": "Todo", "labels": ["ryvz-ready"], "approved": True,
        "report": "Reject a stale A tick in a new subscription.", "priority": 1,
        "created_at": "2026-01-01", "route": route,
    }, **changes)


class Host:
    def __init__(self, root, route="", settings="", patch="", plan=PLAN):
        self.root = root
        self.project, self.adapter, self.config = prepare(root)
        init(self.project)
        self.git("init", "--quiet", "-b", "main")
        self.git("config", "user.email", "test@example.invalid")
        self.git("config", "user.name", "Test")
        self.git("add", "ryvz.toml", "ryvz.lock", "plans", "src", "qa", "rule.md")
        self.git("commit", "--quiet", "-m", "Reviewed base")
        self.storage = root / "state"
        self.tracker = root / "issues.json"
        initial = self.config.read_text().replace(PLAN, plan)
        if patch:
            before = digest(self.adapter)
            self.adapter.write_text(self.adapter.read_text().replace("def answer():", patch + "\ndef answer():"))
            initial = initial.replace(before, digest(self.adapter))
        self.config.write_text(initial.replace("[project]", f"""[project]
repository = "demo/web"
checkout = "{self.project}"
trusted_ref = "refs/heads/main"
""") + f"""
write_scopes = ["web/chart-stream"]
implementation_task = "code"
{route}

[service]
state_dir = "{self.storage}"
poll_seconds = 1
heartbeat_seconds = 1
lost_contact_seconds = 20
{settings}

[tracker]
kind = "file"
file = "{self.tracker}"
""")
        self.process = None
        self.env = dict(os.environ, RYVZ_PRIVATE="ryvz-secret-canary-" + os.urandom(16).hex())
        self.update(issue())

    def git(self, *args):
        return sp.check_output(["git", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false",
                                *args], cwd=self.project, text=True).strip()

    def update(self, *records):
        staging = self.root / "incoming"
        staging.write_text(json.dumps(records))
        staging.replace(self.tracker)

    def cli(self, *args, fail=None):
        command = [BIN, args[0], "--config", self.config, *args[1:]]
        result = sp.run(command, cwd=self.root, env=self.env, capture_output=True, text=True, timeout=30)
        assert self.env["RYVZ_PRIVATE"] not in result.stderr + result.stdout
        if fail:
            assert result.returncode and fail in result.stderr, result
            return
        assert result.returncode == 0, result
        if "events" in args:
            return [json.loads(line) for line in result.stdout.splitlines()]
        return json.loads(result.stdout)

    def start(self):
        assert self.process is None
        self.process = sp.Popen([BIN, "serve", "--config", self.config], cwd=self.root,
                                env=self.env, stdout=sp.PIPE, stderr=sp.PIPE, text=True)
        for _ in range(500):
            if self.process.poll() is not None:
                raise AssertionError(self.process.communicate())
            if (self.storage / "control.sock").is_socket():
                try:
                    self.cli("work", "list", "--json")
                    return
                except AssertionError:
                    pass
            time.sleep(.025)
        raise AssertionError("Supervisor unavailable")

    def stop(self, kill=False):
        if self.process is None:
            return
        proc, self.process = self.process, None
        if kill:
            proc.kill()
        else:
            proc.terminate()
        out, err = proc.communicate(timeout=15)
        assert not out and self.env["RYVZ_PRIVATE"] not in err, (out, err)
        assert proc.returncode == (-9 if kill else 0), err

    def wait(self, state, ticket="QZ-431", timeout=20):
        states = [state] if isinstance(state, str) else state
        end = time.monotonic() + timeout
        current = None
        while time.monotonic() < end:
            rows = self.cli("work", "list", "--json")
            current = next((row for row in rows if row["issue"] == ticket), None)
            if current and current["state"] in states:
                return self.cli("work", "show", ticket, "--json")
            time.sleep(.1)
        raise AssertionError((current, self.cli("work", "events", ticket)))

    def db(self, query):
        path = self.storage / "state.sqlite3"
        with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as db:
            return db.execute(query).fetchall()


def parity(host):
    profile = json.loads(sp.check_output([BIN, "tools", "--json"], cwd=host.root))
    assert profile["orchestrator"] and profile["isolation_supported"] and not profile["isolation_probed"]
    host.update(issue(), issue(), issue(432), issue(433, claimed=True), issue(434, approved=False),
                issue(435, blocked_by="QZ-431"), issue(436, existing_pr=True), issue(437, state="Done"),
                issue(438, route="other"), issue(439, labels=[]))
    preview = host.cli("serve", "--dry-run")
    assert preview["ownership"] == "unknown" and not host.storage.exists()
    assert [row["exclusion"] for row in preview["issues"]] == [
        None, None, "human_claim", "approval_required", "blocked", "existing_pr",
        "terminal", "unknown_route", "missing_label",
    ]
    assert len(preview["routes"]["chart"]["drivers"]) == 5
    assert "Reject a stale" not in json.dumps(preview)
    host.start()
    host.cli("serve", fail="another supervisor")
    host.wait("human_review")
    blocked = host.wait("waiting_scope", "QZ-432")
    assert not blocked["active_steps"] and blocked["blocked_by"] == "QZ-431"
    assert blocked["candidate"] == 0
    ready = host.cli("work", "show", "QZ-431", "--json")
    assert ready["candidate"] == 2 and ready["worker"] is None
    assert ready["blocks"] == ["QZ-432"]
    assert ready["snapshot"] and not ready["active_steps"]
    events = host.cli("work", "events", "QZ-431")
    assert Counter(entry["task"] for entry in events if entry["event"] == "started") == TASKS
    assert "Reject a stale" not in json.dumps(events)
    assert [e["task"] for e in events if e["reason"] == "returned"] == ["qa"]
    head = ready["review_head"]
    assert host.git("diff", "--name-only", "main", head) == "src/chart/accept.mjs"
    assert host.git("rev-parse", head + "^") == host.git("rev-parse", "main")
    assert "event.generation" in host.git("show", head + ":src/chart/accept.mjs")
    assert not host.git("diff", "--name-only")
    assert host.cli("serve", "--dry-run")["ownership"][0]["review_head"] == head
    host.stop()
    host.cli("work", "list", "--json", fail="service unavailable")
    host.start()
    assert host.wait("human_review")["review_head"] == head
    assert host.db("select sum(charged) from invocation") == [(2,)]
    host.update(issue(state="Done"), issue(432))
    host.wait("terminal")
    assert host.wait("human_review", "QZ-432")["candidate"] == 2


def run_test(test, **kwargs):
    with tempfile.TemporaryDirectory(prefix="ryvz-test-", dir="/tmp") as directory:
        host = Host(Path(directory), **kwargs)
        try:
            test(host)
        finally:
            host.stop()
    print(f"{test.__name__} passed", flush=True)


def run_checked_test(test):
    run_test(test, route='checker = "/usr/bin/python3"\nchecker_args = ["qa/chart.py"]',
             plan="plans/chart-checked.toml")


def checked(host):
    assert host.cli("serve", "--dry-run")["routes"]["chart"]["checker"]
    host.start()
    result = host.wait("human_review")
    assert result["candidate"] == 2
    assert host.db("select agent,outcome from invocation where task='qa' order by rowid") == [
        ("checker", "returned"), ("checker", "published")]
    # The local replay uses the same adapter and checker on the same base.
    root = host.project
    def flow(*args):
        return json.loads(sp.check_output([BIN, "flow", *args], cwd=root))
    flow("start", "local", "--plan", "plans/chart-checked.toml")
    sp.run([BIN, "flow", "set", "local", "report", "--revision", "1"], input=json.dumps(issue()["report"]),
           text=True, cwd=root, stdout=sp.DEVNULL, check=True)
    replay = flow("run", "local", "--config", host.config, "--route", "chart",
                  "--checker", "/usr/bin/python3", "--checker-arg", "qa/chart.py")
    assert Counter(entry["task"] for entry in replay["events"]) == TASKS
    receipt = flow("check", "local", "--expect", replay["snapshot"], "--export", "release")
    assert receipt["files"] == {"src/chart/accept.mjs": digest(root / "release/src/chart/accept.mjs")}
    assert host.git("show", result["review_head"] + ":src/chart/accept.mjs") == (
        root / "release/src/chart/accept.mjs").read_text().strip()


def approvals(host):
    host.start()
    initial = host.wait("approval_required")
    assert initial["candidate"] == 0 and initial["approval"]["task"] == "code"
    stale = initial["approval"]["request"]
    host.cli("work", "approve", "QZ-431", "--request", "other", fail="unavailable action")
    host.cli("work", "reject", "QZ-431", "--request", stale)
    host.wait("paused")
    host.stop()
    host.start()
    assert host.wait("paused")["candidate"] == 0
    host.cli("work", "resume", "QZ-431", "--reason", "Reviewed implementation")
    for count in range(2):
        pending = host.wait("approval_required")
        current = pending["approval"]["request"]
        assert current != stale and pending["candidate"] == count
        host.cli("work", "approve", "QZ-431", "--request", stale, fail="unavailable action")
        host.cli("work", "approve", "QZ-431", "--request", current)
        host.cli("work", "approve", "QZ-431", "--request", current, fail="unavailable action")
        stale = current
    assert host.wait("human_review")["candidate"] == 2
    assert host.db("select state,actor from approval order by rowid") == [
        ("rejected", os.getuid()), ("consumed", os.getuid()), ("consumed", os.getuid())]
    assert host.db("select count(*) from invocation where task='rules'") == [(1,)]
    host.cli("work", "cancel", "QZ-431")
    assert host.wait("canceled")["review_head"] is None
    host.cli("work", "resume", "QZ-431", fail="unavailable action")
    assert host.db("select count(*) from reservation") == [(0,)]


def expiry(host):
    host.start()
    old = host.wait("approval_required")["approval"]["request"]
    assert host.wait("paused")["candidate"] == 0
    host.cli("work", "approve", "QZ-431", "--request", old, fail="unavailable action")
    assert host.db("select state from approval") == [("expired",)]
    assert host.db("select count(*) from reservation") == [(2,)]


def limits(host):
    host.start()
    assert host.wait("candidate_limit")["candidate"] == 1
    host.stop()
    host.update(issue(report="New, separately approved requirement."))
    host.start()
    assert host.wait("candidate_limit")["candidate"] == 1
    assert host.db("select sum(charged) from invocation where task='code'") == [(1,)]
    assert host.db("select count(*) from invocation where decision='denied'") == [(2,)]


def backoff(host):
    host.start()
    row = host.wait("retry")
    assert row["infrastructure_retries"] == 1 and row["candidate"] == 1
    host.stop()
    host.start()
    assert host.wait("retry")["retry_at"] == row["retry_at"]
    final = host.wait("retry_limit")
    assert final["candidate"] == 2 and final["infrastructure_retries"] == 1
    assert host.db("select count(*) from invocation where task='repro'") == [(1,)]


def paused(host):
    host.start()
    stalled = host.wait("stalled")
    assert stalled["active_steps"][0]["task"] == "code"
    assert stalled["candidate"] == 1
    assert stalled["last_progress_at"] < stalled["last_heartbeat_at"]
    host.cli("work", "pause", "QZ-431", "--reason", "Case under review")
    assert not host.wait("paused")["active_steps"]
    host.stop()
    host.update(issue(claimed=True))
    host.start()
    host.wait("paused")
    host.cli("work", "resume", "QZ-431", fail="unavailable action")
    host.cli("work", "cancel", "QZ-431")
    assert host.wait("canceled")["candidate"] == 1


def crash(host):
    host.start()
    first = host.wait("approval_required")
    assert first["candidate"] == 1 and first["approval"]["task"] == "qa"
    # Hard kill the parent after the implementation commit. The old
    # dispatcher must lose its private channel and release the runner lock.
    host.stop(kill=True)
    for _ in range(100):
        if not Path(f"/proc/{first['worker']}").exists():
            break
        time.sleep(.025)
    host.start()
    new = host.wait("approval_required")
    assert new["candidate"] == 1 and new["generation"] > first["generation"]
    assert new["approval"]["request"] != first["approval"]["request"]
    host.cli("work", "approve", "QZ-431", "--request", first["approval"]["request"], fail="unavailable action")
    host.cli("work", "approve", "QZ-431", "--request", new["approval"]["request"])
    final = host.wait("approval_required")
    assert final["candidate"] == 2
    host.cli("work", "approve", "QZ-431", "--request", final["approval"]["request"])
    assert host.wait("human_review")["candidate"] == 2
    assert host.db("select count(*) from invocation where task='rules'") == [(1,)]


def repeated(host):
    host.start()
    final = host.wait("repeated_failure")
    assert final["candidate"] == 2 and final["infrastructure_retries"] == 0
    assert host.db("select repeats from issue") == [(2,)]
    assert not final["review_head"]


def fresh_approval(host):
    host.start()
    request = host.wait("approval_required")["approval"]["request"]
    host.update(issue(approved=False))
    host.cli("work", "approve", "QZ-431", "--request", request, fail="unavailable action")
    assert host.wait("ineligible")["candidate"] == 0
    assert host.db("select count(*) from approval where state='consumed'") == [(0,)]


def review_outage(host):
    host.start()
    ready = host.wait("human_review")
    host.tracker.unlink()
    unavailable = host.wait("awaiting_refresh", timeout=5)
    assert unavailable["review_head"] is None and unavailable["snapshot"] is None
    assert unavailable["candidate"] == ready["candidate"]
    # A restart with no successful poll cannot restore a historical handoff.
    host.stop()
    host.start()
    assert host.wait("awaiting_refresh")["review_head"] is None
    host.update(issue())
    assert host.wait("human_review")["review_head"] == ready["review_head"]
    assert host.db("select sum(charged) from invocation") == [(2,)]
    host.stop()
    # A preview compares the latest assignment with the stored one read-only.
    host.update(issue(owner="Mobile"))
    preview = host.cli("serve", "--dry-run")["ownership"][0]
    assert preview["state"] == "awaiting_refresh" and preview["review_head"] is None
    assert host.db("select state from outbox") == [("review",)]


def independent(host):
    # Both use the same relative baseline path, but own distinct output paths.
    project = host.project
    rules = project / "ryvz.toml"
    rules.write_text(rules.read_text().replace('targets = ["src/chart/**"]',
                                               'targets = ["src/chart/**", "src/other/**"]'))
    sp.run([BIN, "lock"], cwd=project, check=True, stdout=sp.DEVNULL)
    other = "plans/other.toml"
    (project / other).write_text((project / PLAN).read_text().replace(
        'source = "src/chart/accept.mjs"', 'source = "src/other/accept.mjs"'))
    host.git("add", "ryvz.toml", "ryvz.lock", other)
    host.git("commit", "--quiet", "-m", "Approve an independent output")
    with host.config.open("a") as out:
        out.write("""
[routes.other]
plan = "plans/other.toml"
paths = ["src/other/**"]
write_scopes = ["app/other"]
implementation_task = "code"
""")
    host.update(issue(), issue(432), issue(433, route="other"))
    host.start()
    first = host.wait("approval_required")
    assert host.wait("waiting_scope", "QZ-432")["blocked_by"] == "QZ-431"
    done = host.wait("human_review", "QZ-433")
    assert host.git("diff", "--name-only", "main", done["review_head"]) == "src/other/accept.mjs"
    assert host.wait("approval_required")["approval"] == first["approval"]
    host.cli("work", "cancel", "QZ-431")
    assert host.wait("approval_required", "QZ-432")["generation"] == 1
    assert host.wait("canceled")["candidate"] == 0


def stale(host):
    host.start()
    first = host.wait("approval_required")
    assert first["candidate"] == 2
    host.git("commit", "--quiet", "--allow-empty", "-m", "New reviewed base")
    # The pending approval belonged to an older generation and base SHA.
    host.wait("candidate_limit")
    host.cli("work", "approve", "QZ-431", "--request", first["approval"]["request"], fail="unavailable action")
    assert host.db("select count(*) from outbox") == [(0,)]
    assert host.db("select sum(charged) from invocation") == [(3,)]


if __name__ == "__main__":
    run_checked_test(checked)
    run_test(parity)
    run_test(approvals, route='approval_tasks = ["code"]')
    run_test(expiry, route='approval_tasks = ["code"]', settings="approval_seconds = 2")
    run_test(limits, route='max_candidates = 1')
    run_test(backoff, route='max_infrastructure_retries = 1', patch='if task == "code": sys.exit(75)')
    run_test(paused, settings="no_progress_seconds = 2", patch='if task == "code": import time; time.sleep(20)')
    run_test(crash, route='approval_tasks = ["qa"]')
    run_test(repeated, patch='packet.pop("feedback", None)')
    run_test(independent, route='approval_tasks = ["code"]')
    run_test(fresh_approval, route='approval_tasks = ["code"]')
    run_test(review_outage)
    run_test(stale, route='approval_tasks = ["review"]')
