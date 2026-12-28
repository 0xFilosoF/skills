"""Exercise user-level installs with all client and user directories isolated."""

import json
import os
import subprocess as sp
import tempfile
from pathlib import Path

src = Path(__file__).resolve().parents[1]
ryvz = Path(os.environ.get("RYVZ_BIN", src / "target/debug/ryvz")).resolve()
with tempfile.TemporaryDirectory() as d:
    home = Path(d)
    prefix = home / "prefix"
    env = dict(
        os.environ,
        HOME=d,
        XDG_CONFIG_HOME=str(home / ".config"),
        RYVZ_USER_SKILLS=str(home / ".agents/skills"),
        RYVZ_PREFIX=str(prefix),
        CODEX_HOME=str(home / ".codex"),
        CLAUDE_CONFIG_DIR=str(home / ".claude"),
        PI_CODING_AGENT_DIR=str(home / ".pi/agent"),
        PATH=str(ryvz.parent) + os.pathsep + os.environ["PATH"],
    )

    def run(*cmd, ok=True):
        p = sp.run(
            ["bash", "install.sh", *cmd],
            cwd=src,
            env=env,
            capture_output=True,
            text=True,
            check=False,
            timeout=60,
        )
        assert (p.returncode == 0) == ok, (cmd, p.stdout, p.stderr)
        return p.stdout if ok else p.stderr

    skills = Path(env["RYVZ_USER_SKILLS"])
    run("skill", "code-review")
    assert {p.name for p in skills.iterdir()} == {"code-review"}
    check = home / ".agents/skills/code-review"
    assert (check / "LICENSE").read_bytes() == (
        src / "upstreams/matt/LICENSE"
    ).read_bytes()
    assert (check / "SKILL.md").read_bytes() == (
        src / "skills/engineering/code-review/SKILL.md"
    ).read_bytes()
    run("skill", "code-review")
    assert not (prefix / "bin").exists()
    (check / "notes.md").write_text("mine")
    run("skill", "code-review", ok=False)
    assert (check / "notes.md").read_text() == "mine"
    # A wrapper must bring its implementation, respecting existing user files.
    dependency = skills / "grilling"
    dependency.mkdir()
    assert "unmanaged" in run("skill", "grill-me", ok=False)
    assert not (skills / "grill-me").exists()
    dependency.rmdir()
    run("skill", "grill-me")
    assert {p.name for p in skills.iterdir()} == {"code-review", "grill-me", "grilling"}
    for name in ("grill-me", "grilling"):
        assert (skills / name / "SKILL.md").read_bytes() == (
            src / "skills/engineering" / name / "SKILL.md"
        ).read_bytes()
        assert (skills / name / "LICENSE").read_bytes() == (
            src / "upstreams/matt/LICENSE"
        ).read_bytes()
    assert "0 changed" in run("skill", "grill-me")
    (dependency / "notes.md").write_text("mine")
    assert "edited skill" in run("skill", "grill-me", ok=False)
    assert (dependency / "notes.md").read_text() == "mine"
    assert not (prefix / "bin").exists()
    run("skill", "subagent-driven-development")
    for name in ("using-git-worktrees", "finishing-a-development-branch"):
        assert (skills / name / "SKILL.md").is_file()
    assert os.access(skills / "subagent-driven-development/scripts/sdd-workspace", os.X_OK)
    for name, reference in [
        ("writing-clearly-and-concisely", "references/editing.md"),
        ("cro", "references/screen-simplification.md"),
    ]:
        run("skill", name)
        for doc in ("SKILL.md", reference):
            assert (skills / name / doc).read_bytes() == (
                src / "skills/marketing" / name / doc
            ).read_bytes()
    run("last30days")
    exe = prefix / "bin/last30days"
    assert os.access(exe, os.X_OK)
    exe.write_text("customized")
    assert "launcher differs" in run("last30days", ok=False)
    assert exe.read_text() == "customized"
    # Both installers must ship the same runtime from the pinned research package.
    research = skills / "last30days"
    assert not (research / "assets").exists()
    assert (research / "scripts/last30days.py").is_file()
    assert (research / "scripts/lib/vendor").is_dir()
    for path in (research / ".skillignore").read_text().splitlines():
        if path.startswith("scripts/"):
            assert not (research / path).exists(), path
    app = home / "application"
    app.mkdir()
    sp.run([ryvz, "init", "--skills", "last30days"], cwd=app, env=env, check=True)

    def contents(folder):
        return {p.relative_to(folder): p.read_bytes() for p in folder.rglob("*") if p.is_file()}

    assert contents(research) == contents(app / ".agents/skills/last30days")
    for agent, path in [
        ("codex", home / ".codex/hooks.json"),
        ("claude-code", home / ".claude/settings.json"),
    ]:
        path.parent.mkdir(parents=True, exist_ok=True)
        other = {"hooks": [{"command": "rtk hook", "type": "command"}]}
        path.write_text(
            json.dumps(
                {
                    "theme": "dark",
                    "hooks": {"PreToolUse": [other], "UserPromptSubmit": [other]},
                }
            )
        )
        run("hooks", agent)
        prior = path.read_bytes()
        run("hooks", agent)
        assert prior == path.read_bytes()
        obj = json.loads(prior)
        assert obj["theme"] == "dark" and obj["hooks"]["PreToolUse"] == [other]
        assert (
            len(obj["hooks"]["UserPromptSubmit"]) == 2
            and obj["hooks"]["UserPromptSubmit"][0] == other
        )
        assert len(list(path.parent.glob("*.ryvz-backup-*"))) == 1
    for agent, path in [
        ("opencode", home / ".config/opencode/plugins/ryvz-on-demand/index.ts"),
        ("pi", home / ".pi/agent/extensions/ryvz.ts"),
    ]:
        run("hooks", agent)
        run("hooks", agent)
        assert path.read_bytes() == (src / f"hooks/{agent}.ts").read_bytes()
        path.write_text("customized")
        run("hooks", agent, ok=False)
        assert path.read_text() == "customized"
    print("Personal install, licenses, refusal on edits and four hook adapters passed.")

    # Test the hand-off only. No real client process or user profile is used.
    (prefix / "bin").mkdir(parents=True, exist_ok=True)
    agy = prefix / "bin/agy"
    agy.write_text(
        '#!/bin/sh\ntest "$1" = plugin && test "$2" = install && test -f "$3/plugin.json" && test -f "$3/hooks.json"\n'
    )
    agy.chmod(0o755)
    run("hooks", "antigravity")
    run("rtk-hooks", "opencode", "--apply", ok=False)
    print("Antigravity command handoff and RTK dual-client guard passed")
