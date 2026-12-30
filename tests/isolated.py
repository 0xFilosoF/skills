"""Opt-in Linux tests. Use only a temporary Git repository and synthetic data."""

import collections
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / "examples/native"
BIN = Path(os.environ.get("RYVZ_BIN", ROOT / "target/debug/ryvz")).resolve()
PLAN = "plans/chart-bug.toml"
TASKS = {"rules": 1, "repro": 1, "code": 2, "qa": 2, "review": 1}


def digest(path):
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(root):
    project = root / "project"
    shutil.copytree(EXAMPLE / "project", project)
    adapter = root / "team"
    shutil.copy(EXAMPLE / "adapter.py", adapter)
    config = root / "service.toml"
    local = (EXAMPLE / "local.toml").read_text()
    local = local.replace("/opt/ryvz/bin/chart-adapter", str(adapter))
    config.write_text(local.replace("sha256:REPLACE_WITH_REVIEWED_DIGEST", digest(adapter)))
    return project, adapter, config


def init(project):
    sp.run([BIN, "init", "--minimal", "--roles", "context,engineering,guided-implementation"],
           cwd=project, check=True, stdout=sp.DEVNULL)
    manifest = project / "ryvz.toml"
    text = manifest.read_text().replace("schema = 2", "schema = 3")
    manifest.write_text(text + "\n" + (EXAMPLE / "rules.toml").read_text())
    sp.run([BIN, "lock"], cwd=project, check=True, stdout=sp.DEVNULL)


def check_sandbox(root):
    project, adapter, config = prepare(root)
    init(project)
    canary = "ryvz-secret-canary-" + os.urandom(16).hex()
    for path in [".env", "nested/.ENV.local", "prod.env", "secrets/note", "a/.ssh/key"]:
        target = project / path
        target.parent.mkdir(exist_ok=True, parents=True)
        target.write_text(canary)
    (project / "link").symlink_to(project / ".env")
    env = dict(os.environ, RYVZ_PRIVATE=canary, SSH_AUTH_SOCK="/tmp/no-agent", LINEAR_API_KEY=canary)
    flags = ["--config", str(config), "--route", "chart"]
    verify = ["rules", "verify", "--config", str(config)]
    validate = ["flow", "validate", "--plan", PLAN, *flags]
    run = ["flow", "run", "chart", "--jobs", "2", *flags]

    def cli(*args, fail=None):
        with (project / ".env").open() as private:
            result = sp.run([BIN, *args], env=env, cwd=project, capture_output=True, timeout=30,
                            text=True, pass_fds=(private.fileno(),))
        assert canary not in result.stderr + result.stdout
        if fail:
            assert result.returncode and fail in result.stderr, result
            return
        assert result.returncode == 0, result
        return json.loads(result.stdout) if args[0] != "lock" else None

    for mode in ("unattended", "yolo"):
        status = cli(*verify, "--mode", mode)
        assert not status["provider_bypass"] and status["network"] == "deny"
    cli("flow", "start", "chart", "--plan", PLAN)
    cli("flow", "run", "chart", "--", str(adapter), fail="--config")
    original = config.read_text()
    worker = adapter.read_text()
    probe = """
import os, socket
assert 'RYVZ_PRIVATE' not in os.environ and 'LINEAR_API_KEY' not in os.environ
assert 'SSH_AUTH_SOCK' not in os.environ
assert not any(Path(p).exists() for p in ('.env','nested/.ENV.local','link','secrets','prod.env','.git','.ryvz','/home','/run','/root'))
assert not any(int(f.name) > 2 and f.exists() for f in Path('/proc/self/fd').iterdir())
try:
    socket.socket()
except PermissionError:
    pass
else:
    raise RuntimeError('Unexpected network access')
subprocess.run(['/bin/sh','-c','test ! -e /home && test ! -e /work/.env && test ! -e /work/.git'],check=True)
if task in ('code','repro'):
    assert baseline.is_file()
    try:
        baseline.write_text('mutated')
    except OSError:
        pass
    else:
        raise RuntimeError('Writable input')
else:
    assert not baseline.exists()
"""
    before = digest(adapter)
    adapter.write_text(worker.replace("def evaluate(source):", probe + "\ndef evaluate(source):"))
    cli(*validate, fail="digest changed")
    single = original.replace(before, digest(adapter))
    config.write_text(single)
    assert {p["agent"] for p in cli(*validate)["drivers"].values()} == {"team"}
    manifest = project / "ryvz.toml"
    manifest.write_text(manifest.read_text().replace("[roles.context]", '[roles.context]\nagent = "lookup"')
                        .replace("[roles.engineering]", '[roles.engineering]\nagent = "builder"'))
    cli("lock")
    cli(*validate, fail="allowlist")
    mixed = single
    for name in ("lookup", "builder", "inspector"):
        mixed += f"""
[drivers.{name}]
protocol = "flow-json"
executable = "{adapter}"
sha256 = "{digest(adapter)}"
version = "1.0"
"""
    mixed += """
[routes.chart.role_agents]
context = ["lookup"]
engineering = ["builder"]
[routes.chart.task_agents]
qa = "team"
repro = "team"
review = "inspector"
"""
    for bad, reason in [
        (mixed.replace('protocol = "flow-json"', 'protocol = "unverified"'), "unsupported"),
        (mixed.replace('repro = "team"', 'stray = "team"'), "unknown route task"),
        (mixed.replace('qa = "team"', 'qa = "other"'), "unknown fixed"),
        (mixed.replace('paths = ["src/chart/**"]', 'paths = ["other/**"]'), "write_scope"),
        (mixed + "\n[security]\ninherit_environment = true", "unsupported security"),
        (mixed + "\n[security]\nallow_provider_bypass = true", "unsupported security"),
    ]:
        config.write_text(bad)
        cli(*validate, fail=reason)
    config.write_text(mixed)
    selected = cli(*validate)["drivers"]
    assert {key: value["agent"] for key, value in selected.items()} == {
        "code": "builder", "rules": "lookup", "qa": "team", "repro": "team", "review": "inspector"
    }
    result = cli(*run)
    assert collections.Counter(e["task"] for e in result["events"]) == TASKS
    assert [e["outcome"]["owners"] for e in result["events"] if e["outcome"]["status"] == "returned"] == [["code"]]
    assert cli(*run)["events"] == []
    receipt = cli("flow", "check", "chart", "--expect", result["snapshot"], "--export", "release")
    assert receipt["files"] == {"src/chart/accept.mjs": digest(project / "release/src/chart/accept.mjs")}
    assert canary not in (project / ".ryvz/flows/flow-chart/state.json").read_text()
    assert "generation" not in (project / "src/chart/accept.mjs").read_text()
    config.write_text(mixed.replace('[drivers.inspector]\n', '[drivers.inspector]\nmode = "yolo"\n'))
    assert cli("flow", "status", "chart")["ready"] == ["review"]
    assert [e["task"] for e in cli(*run)["events"]] == ["review"]
    adapter.write_text(worker)
    cli(*run, fail="digest changed")
    cli("flow", "check", "chart", fail="digest changed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        check_sandbox(Path(folder))
    print("Isolated chart repair, policy, environment, handles and five driver selections passed.")
