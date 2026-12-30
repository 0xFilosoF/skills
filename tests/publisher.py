"""Offline regression for tool isolation, source updates and ZIP restoration."""

import os
import shutil
import subprocess as sp
import sys
import tempfile
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as directory:
    lab = Path(directory).resolve()
    project = lab / "publisher"
    scratch = lab / "temp"
    scratch.mkdir()
    env = dict(
        os.environ,
        HOME=str(lab),
        TMPDIR=str(scratch),
        GIT_CONFIG_GLOBAL=str(lab / ".gitconfig"),
        GIT_CONFIG_NOSYSTEM="1",
        GIT_ALLOW_PROTOCOL="file",
        RYVZ_PREFIX=str(lab / "prefix"),
        RYVZ_USER_SKILLS=str(lab / "user-skills"),
    )
    for name in (
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
        "GIT_DIR",
        "GIT_INDEX_FILE",
        "GIT_WORK_TREE",
    ):
        env.pop(name, None)

    def run(cwd, *args, ok=True):
        result = sp.run(
            args,
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            check=False,
            timeout=30,
        )
        assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
        return result.stdout.strip() if ok else result.stderr

    def git(cwd, *args):
        return run(cwd, "git", *args)

    def commit(repo):
        git(repo, "add", ".")
        git(repo, "commit", "-qm", "fixture")
        return git(repo, "rev-parse", "HEAD")

    project.mkdir()
    git(project, "config", "--global", "user.name", "Test")
    git(project, "config", "--global", "user.email", "fixture@example.invalid")
    git(project, "init", "-q")
    shutil.copy(root / "install.sh", project)
    shutil.copy(root / "Cargo.toml", project)
    shutil.copytree(
        root / "scripts",
        project / "scripts",
        ignore=shutil.ignore_patterns("__pycache__"),
    )
    (project / "ryvz.toml").write_text("""schema = 2
[agents]
codex = ".agents"
[skills]
example = {category = "engineering",source = "demo",path = "skills/example"}
last30days = {category = "product"}
""")
    local = project / "skills/product/last30days"
    (local / "scripts").mkdir(parents=True)
    (local / "SKILL.md").write_text("Local skill")
    (local / "scripts/last30days.py").write_text("print('launcher works')")
    source = lab / "demo"
    tool = lab / "openctx"
    rtk = lab / "rtk"
    for repo, remote in [
        (source, "fixture/demo"),
        (tool, "0xFilosoF/openctx"),
        (rtk, "rtk-ai/rtk"),
    ]:
        repo.mkdir()
        git(repo, "init", "-q")
        (repo / "LICENSE").write_text("Example")
        git(
            project,
            "config",
            "--global",
            f"url.{repo.as_uri()}.insteadOf",
            f"https://github.com/{remote}.git",
        )
    (tool / "THIRD_PARTY.md").write_text("Notice")
    old_tool = commit(tool)
    for folder in ("engine", "proxy"):
        (rtk / folder).mkdir()
        (rtk / folder / "LICENSE").write_text("Example")
    old_rtk = commit(rtk)
    pkg = source / "skills/example"
    pkg.mkdir(parents=True)
    (pkg / "SKILL.md").write_text(
        "---\nname: example\ndescription: Example\n---\nTest\n"
    )
    original_pin = commit(source)
    git(
        project,
        "submodule",
        "add",
        "--name",
        "demo",
        "https://github.com/fixture/demo.git",
        "upstreams/demo",
    )
    from hashlib import sha256

    lock = project / "ryvz.lock"
    lock.write_text(f'''publisher = 1
[sources.openctx]
repository = "0xFilosoF/openctx"
revision = "{old_tool}"
[sources.openctx.notices]
"LICENSE" = "{sha256(b"Example").hexdigest()}"
"THIRD_PARTY.md" = "{sha256(b"Notice").hexdigest()}"

[sources.rtk]
repository = "rtk-ai/rtk"
revision = "{old_rtk}"
[sources.rtk.notices]
"LICENSE" = "{sha256(b"Example").hexdigest()}"
"engine/LICENSE" = "{sha256(b"Example").hexdigest()}"
"proxy/LICENSE" = "{sha256(b"Example").hexdigest()}"
''')
    run(project, "python3", "scripts/sources.py", "record", "demo")
    commit(project)

    def install(*args, ok=True):
        return run(project, "bash", "install.sh", *args, ok=ok)

    manifest = project / "ryvz.toml"
    original_manifest = manifest.read_text()
    for bad in [
        original_manifest.replace("[agents]", "[clients]"),
        original_manifest.replace("[skills]", "[catalog.skills]"),
        original_manifest.replace('source = "demo",', ""),
        original_manifest + "\n[project]\n",
    ]:
        manifest.write_text(bad)
        install("check", ok=False)
    manifest.write_text(original_manifest)

    # A missing tool remote must not block source restore or inspection.
    offline = lab / "unavailable"
    tool.rename(offline)
    install("sources", "all")
    install("check")
    install("sources", "openctx", ok=False)
    assert not (project / "upstreams/openctx").exists()
    offline.rename(tool)
    # Exercise the actual install.sh dispatch using a disposable Cargo stand-in.
    bin_dir = lab / "prefix/bin"
    bin_dir.mkdir(parents=True)
    cargo = bin_dir / "cargo"
    cargo.write_text("""#!/bin/sh
set -eu
test "$1 $2 $3" = "install --locked --root"
test "$4" = "$RYVZ_PREFIX"
test "$5" = --path
if [ "$6" = "$PWD" ]; then
    if [ "$#" = 8 ]; then
        test "$7 $8" = "--features orchestrator"
        echo "ryvz orchestrator" >> "$RYVZ_PREFIX/built"
        exit 0
    fi
    test "$#" = 6
    name=ryvz
else
    test "$7" = --bin
    name="$8"
    case "$name" in
        openctx) test -f "$6/THIRD_PARTY.md" ;;
        rtk) test -f "$6/engine/LICENSE" ;;
        *) exit 1 ;;
    esac
fi
test -z "${FAIL_BUILD:-}"
echo "$name ${9:-default}" >> "$RYVZ_PREFIX/built"
""")
    cargo.chmod(0o755)
    # A standalone tool needs no skill configuration or submodules.
    for name in ["ryvz.toml", ".gitmodules"]:
        (project / name).rename(lab / name)
    install("openctx")
    for name in ["ryvz.toml", ".gitmodules"]:
        (lab / name).rename(project / name)
    built = lab / "prefix/built"
    assert built.read_text().splitlines() == ["openctx default"]
    assert not list(scratch.iterdir())
    env["FAIL_BUILD"] = "yes"
    install("openctx", ok=False)
    assert not list(scratch.iterdir())
    env.pop("FAIL_BUILD")
    install("rtk-core")
    assert built.read_text().splitlines()[-1] == "rtk --no-default-features"
    install("ryvz", "--features", "invalid", ok=False)
    if sys.platform == "linux" and os.uname().machine in {"x86_64", "aarch64"}:
        install("ryvz", "--features", "orchestrator")
        assert built.read_text().splitlines()[-1] == "ryvz orchestrator"
    else:
        install("ryvz", "--features", "orchestrator", ok=False)
    built.unlink()

    skills = Path(env["RYVZ_USER_SKILLS"])
    launcher = bin_dir / "last30days"
    install("all", "rtk", ok=False)
    if sys.version_info < (3, 12):
        assert "Python 3.12+" in install("all", ok=False)
    else:
        # A collision on the last entry must stop the run before any build.
        conflict = skills / "last30days"
        conflict.mkdir(parents=True)
        assert "unmanaged" in install("all", ok=False)
        assert not built.exists() and not (skills / "example").exists()
        conflict.rmdir()
        launcher.write_text("customized")
        assert "launcher differs" in install("all", ok=False)
        assert not built.exists() and launcher.read_text() == "customized"
        launcher.unlink()
        # A bad pin in the last tool must block the first Cargo install.
        original_lock = lock.read_text()
        lock.write_text(original_lock.replace('"engine/LICENSE"', '"unknown"'))
        assert "license change" in install("all", ok=False)
        assert not built.exists() and not list(scratch.iterdir())
        lock.write_text(original_lock)
        env["FAIL_BUILD"] = "yes"
        install("all", ok=False)
        assert not list(skills.iterdir()) and not launcher.exists()
        assert not list(scratch.iterdir())
        env.pop("FAIL_BUILD")
        install("all")
        assert built.read_text().splitlines() == [
            "ryvz default", "openctx default", "rtk default"
        ]
        assert {p.name for p in skills.iterdir()} == {"example", "last30days"}
        assert run(lab, launcher) == "launcher works"
        assert not (lab / ".codex").exists() and not (lab / ".claude").exists()
        assert "0 changed" in install("all")
        built.unlink()
        (skills / "example/notes").write_text("mine")
        assert "edited skill" in install("all", ok=False)
        assert not built.exists() and not list(scratch.iterdir())
        print("Full install, default RTK engine, launcher and conflict checks passed.")

    valid = lock.read_text()
    lock.write_text(valid.replace("0xFilosoF/openctx", "fixture/replaced"))
    install("sources")
    assert "tool repository mismatch" in install("check", "all", ok=False)
    assert "tool repository mismatch" in install("openctx", ok=False)
    lock.write_text(valid)
    install("check", "all")
    assert not list(scratch.glob("ryvz-tool-*"))
    (tool / "new").write_text("A tool change")
    sha = commit(tool)
    install("update", "openctx")
    assert git(project, "diff", "--cached", "--name-only") == "ryvz.lock"
    assert tomllib.loads(lock.read_text())["sources"]["openctx"]["revision"] == sha
    commit(project)
    (pkg / "new").write_text("A skill change")
    changed = commit(source)
    # A staged gitlink that disagrees with the lock must not move the checkout.
    checkout = project / "upstreams/demo"
    git(project, "update-index", "--cacheinfo", f"160000,{changed},upstreams/demo")
    assert "index gitlink mismatch" in install("sources", ok=False)
    assert git(checkout, "rev-parse", "HEAD") == original_pin
    git(project, "restore", "--staged", "--", "upstreams/demo")
    extra = checkout / "my-notes.md"
    extra.write_text("local notes")
    assert "dirty checkout" in install("sources", ok=False)
    assert extra.read_text() == "local notes"
    extra.unlink()
    (tool / "LICENSE").write_text("A different license")
    commit(tool)
    original = lock.read_bytes()
    assert "license change" in install("update", "all", ok=False)
    assert not git(project, "status", "--porcelain") and lock.read_bytes() == original
    assert not list(scratch.glob("ryvz-tool-*"))
    install("update", "demo")
    assert git(project, "rev-parse", ":upstreams/demo") == changed
    assert tomllib.loads(lock.read_text())["sources"]["demo"]["revision"] == changed
    assert changed in (project / "skills/engineering/README.md").read_text()
    install("check")
    # Simulate the publisher's source archive with neither .git nor submodule objects.
    archive = lab / "zip"
    shutil.copytree(
        project,
        archive,
        symlinks=True,
        ignore=shutil.ignore_patterns(".git", "upstreams"),
    )
    run(archive, "bash", "install.sh", "sources")
    run(archive, "bash", "install.sh", "check")
    assert (archive / "upstreams/demo/skills/example/new").is_file()
    assert not (archive / "upstreams/openctx").exists()
    print(
        "Tool isolation, staged updates, license refusal, cleanup and ZIP restore passed."
    )

    # Resolve a local -> imported -> local chain from an extracted archive.
    # Selecting a skill as a prerequisite must never install its CLI launcher.
    manifest = archive / "ryvz.toml"
    wrapper = archive / "skills/engineering/wrapper"
    wrapper.mkdir()
    (wrapper / "SKILL.md").write_text("Wrapper")
    skills = lab / "resolved"
    env["RYVZ_USER_SKILLS"] = str(skills)
    env["RYVZ_PREFIX"] = str(lab / "resolved-prefix")
    base = manifest.read_text() + '\nwrapper = {category = "engineering"}\n[requires]\n'
    for rule in [
        'wrapper = "example"',
        'wrapper = ["missing"]',
        'missing = ["wrapper"]',
        'wrapper = ["example"]\nexample = ["wrapper"]',
    ]:
        manifest.write_text(base + rule)
        run(archive, "bash", "install.sh", "skill", "wrapper", ok=False)
        assert not skills.exists() and not Path(env["RYVZ_PREFIX"]).exists()
    manifest.write_text(base + 'wrapper = ["example"]\nexample = ["last30days"]\n')
    run(archive, "bash", "install.sh", "skill", "wrapper")
    assert {p.name for p in skills.iterdir()} == {"wrapper", "example", "last30days"}
    assert not (Path(env["RYVZ_PREFIX"]) / "bin").exists()
    print("Transitive skill dependencies and invalid dependency checks passed.")
