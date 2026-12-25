"""Test npx discovery and Git transfer scope on a disposable loopback mirror.

Requires Git daemon and a cached skills@1.12.2. The mirror keeps the local
packages and upstream SKILL.md files, including names with local adaptations.
"""

import json
import os
import re
import shutil
import socket
import subprocess as sp
import tempfile
import time
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "ryvz.toml").read_text())
sources = tomllib.loads((root / "ryvz.lock").read_text())["sources"]
packages = manifest["skills"]
keys = sorted({row["source"] for row in packages.values() if "source" in row})
cache = sp.check_output(["npm", "config", "get", "cache"], text=True).strip()

with tempfile.TemporaryDirectory() as tmp:
    lab = Path(tmp).resolve()
    mirrors = lab / "mirrors"
    scratch = lab / "tmp"
    consumer = lab / "consumer"
    home = lab / "home"
    for folder in (mirrors, scratch, consumer, home):
        folder.mkdir()
    # No global Git or agent configuration is read or changed.
    env = dict(
        os.environ,
        HOME=str(home),
        TMPDIR=str(scratch),
        XDG_CONFIG_HOME=str(home / ".config"),
        GIT_CONFIG_GLOBAL=str(home / ".gitconfig"),
        GIT_CONFIG_NOSYSTEM="1",
        npm_config_cache=cache,
        DISABLE_TELEMETRY="1",
    )
    for key in (
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GITHUB_TOKEN",
        "GH_TOKEN",
    ):
        env.pop(key, None)

    def git(repo, *args):
        return sp.check_output(
            [
                "git",
                "-c",
                "user.name=Skills test",
                "-c",
                "user.email=test@example.invalid",
                *args,
            ],
            env=env,
            cwd=repo,
            text=True,
        ).strip()

    slug = "0xFilosoF/skills"
    publisher = mirrors / (slug + ".git")
    publisher.mkdir(parents=True)
    git(publisher, "init", "-q")
    for item in (".gitmodules", "ryvz.lock", "ryvz.toml", "install.sh"):
        shutil.copy(root / item, publisher / item)
    for folder in ("skills", ".claude-plugin"):
        shutil.copytree(root / folder, publisher / folder, symlinks=True)
    git(publisher, "add", ".")
    for key in keys:
        dest = mirrors / (sources[key]["repository"] + ".git")
        dest.mkdir(parents=True)
        git(dest, "init", "-q")
        for notice in sources[key]["notices"]:
            shutil.copy(root / "upstreams" / key / notice, dest / notice)
        for name, row in packages.items():
            if row.get("source") != key:
                continue
            src = root / "upstreams" / key / row["path"]
            pkg = dest / row["path"]
            if row.get("overrides") or key == "superpowers":
                shutil.copytree(src, pkg, ignore=shutil.ignore_patterns("evals"))
            else:
                pkg.mkdir(parents=True)
                shutil.copy(src / "SKILL.md", pkg / "SKILL.md")
        # Native discovery must pick the local versions even when both exist.
        if key == "matt":
            for path in ["skills/engineering/code-review", "skills/productivity/grilling"]:
                shutil.copytree(root / "upstreams/matt" / path, dest / path)
        git(dest, "add", ".")
        git(dest, "commit", "-qm", "Snapshot for discovery test")
        git(
            publisher,
            "update-index",
            "--add",
            "--cacheinfo",
            "160000",
            git(dest, "rev-parse", "HEAD"),
            "upstreams/" + key,
        )
    git(publisher, "commit", "-qm", "Local publisher fixture")
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    git(
        home,
        "config",
        "--global",
        f"url.git://127.0.0.1:{port}/.insteadOf",
        "https://github.com/",
    )
    trace = lab / "trace.log"
    env["GIT_TRACE2_EVENT"] = str(trace)
    with (lab / "daemon.log").open("w") as log:
        proc = sp.Popen(
            [
                "git",
                "daemon",
                "--listen=127.0.0.1",
                f"--port={port}",
                f"--base-path={mirrors}",
                "--export-all",
                "--verbose",
                str(mirrors),
            ],
            stdout=log,
            stderr=log,
            env=env,
        )
        try:
            for _ in range(50):
                if proc.poll() is not None:
                    raise RuntimeError("git daemon unavailable")
                try:
                    socket.create_connection(("127.0.0.1", port), timeout=0.1).close()
                    break
                except OSError:
                    time.sleep(0.05)
            selected = ["code-review", "pricing", "writing-clearly-and-concisely", "evidence-driven-engineering", "subagent-driven-development"]
            cmd = [
                "npx",
                "--offline",
                "-y",
                "skills@1.12.2",
                "add",
                slug,
                "--skill",
                *selected,
                "--agent",
                "codex",
                "--copy",
                "-y",
            ]
            result = sp.run(
                cmd,
                env=env,
                cwd=consumer,
                text=True,
                stdout=sp.PIPE,
                stderr=sp.STDOUT,
                check=False,
                timeout=90,
            )
            # GitHub Actions can force ANSI colors around the count even on a pipe.
            output = re.sub(r"\x1b\[[0-9;]*m", "", result.stdout)
            assert result.returncode == 0, output
            assert f"Found {len(packages)} skills" in output, output
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    transfers = {
        line.split("'")[1]
        for line in (lab / "daemon.log").read_text().splitlines()
        if "Request upload-pack for '" in line
    }
    expected = {
        "/" + r + ".git" for r in [slug, *(sources[k]["repository"] for k in keys)]
    }
    assert transfers == expected, (transfers, expected)
    events = [json.loads(line) for line in trace.read_text().splitlines()]
    clones = [
        Path(e["argv"][-1])
        for e in events
        if e.get("event") == "start"
        and "clone" in e["argv"]
        and "https://github.com/" + slug + ".git" in e["argv"]
    ]
    assert clones and all(p.is_relative_to(scratch) and not p.exists() for p in clones)
    assert {p.name for p in consumer.iterdir()} == {".agents", "skills-lock.json"}
    installed = consumer / ".agents/skills"
    assert {p.name for p in installed.iterdir()} == set(selected)

    def contents(pkg):
        return {
            f.relative_to(pkg): f.read_bytes()
            for directory, _, names in os.walk(pkg, followlinks=True)
            for f in (Path(directory) / name for name in names)
        }

    for name in selected:
        expected = root / "skills" / packages[name]["category"] / name
        assert contents(installed / name) == contents(expected), name
    lock = json.loads((consumer / "skills-lock.json").read_text())
    assert (
        set(lock["skills"]) == set(selected)
        and all(lock["skills"][name]["source"] == slug for name in selected)
    )
    print(
        f"npx found {len(packages)} skills, fetched {len(keys)} sources and copied {len(selected)} standalone packages."
    )
    print("Git requests:", ", ".join(sorted(transfers)))
