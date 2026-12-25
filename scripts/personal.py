#!/usr/bin/env python3
"""Explicit user-level installs. Never replace an unrelated skill or adapter."""

import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from contextlib import ExitStack, contextmanager
from pathlib import Path

from sources import (
    ROOT,
    categories,
    external,
    git,
    load_skills,
    overrides,
    require,
    required_skills,
    restore,
    root,
    skill_sources,
    sources,
    tool_checkout,
    tools,
    validate,
)

prefix = Path(os.environ["RYVZ_PREFIX"])
home = Path.home()
skills = Path(os.getenv("RYVZ_USER_SKILLS", str(home / ".agents/skills")))
receipts = prefix / "share/ryvz/receipts"
config = Path(os.getenv("XDG_CONFIG_HOME", str(home / ".config")))


def safe(path):
    require(
        path.is_absolute() and ".." not in path.parts, "use absolute paths without .."
    )
    for p in (path, *path.parents):
        require(not p.is_symlink(), f"refusing symlink {p}")


def atomic(path, data, mode=0o600):
    safe(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write(data)
    tmp = Path(out.name)
    try:
        tmp.chmod(mode)
        tmp.replace(path)
    finally:
        tmp.unlink(missing_ok=True)


def json_bytes(obj):
    return (
        json.dumps(obj, indent=2, ensure_ascii=False, sort_keys=True) + "\n"
    ).encode()


def fingerprint(dir):
    entries = {}
    for path in sorted(dir.rglob("*")):
        require(not path.is_symlink(), f"symlink in existing install: {path}")
        require(path.is_file() or path.is_dir(), f"unexpected file type: {path}")
        if path.is_file():
            entries[str(path.relative_to(dir))] = hashlib.sha256(
                path.read_bytes()
            ).hexdigest()
    return hashlib.sha256(json_bytes(entries)).hexdigest()


def target_state(dest, receipt):
    """Check ownership before fetching sources and again before replacing files."""
    safe(dest)
    safe(receipt)
    saved = receipt.read_bytes() if receipt.exists() else None
    if not dest.exists():
        return None, saved
    old = json.loads(saved) if saved is not None else {}
    require(
        dest.is_dir()
        and isinstance(old, dict)
        and old.get("location") == str(dest)
        and old.get("hash") == fingerprint(dest),
        f"unmanaged or edited skill at {dest}",
    )
    return old["hash"], saved


def stage_skill(name, category, stage):
    if name not in external:
        local = ROOT / "skills" / category / name
        require(not local.is_symlink() and (local / "SKILL.md").is_file(), name)
        fingerprint(local)
        shutil.copytree(local, stage)
        return "local"

    key, sub = external[name]
    pin = sources[key]
    repo = root(key)
    names = git("ls-tree", "-rz", "--name-only", "HEAD", "--", sub, cwd=repo).split("\0")
    pending = overrides.get(name, set()).copy()
    for n in filter(None, names):
        rel = Path(n).relative_to(sub)
        if rel.parts[0] == "evals" or (name == "last30days" and rel.parts[0] == "assets"):
            continue
        origin = repo / n
        if rel.as_posix() in pending:
            origin = ROOT / "skills" / category / name / rel
            safe(origin)
            pending.remove(rel.as_posix())
        require(
            origin.is_file() and not origin.is_symlink(),
            f"invalid file {origin}",
        )
        target = stage / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(origin, target)
    require(not pending, f"unknown Markdown override in {name}")
    for n in pin["notices"]:
        target = stage / n
        if target.exists():
            target = stage / ("UPSTREAM-" + n)
        notice = repo / n
        require(
            not target.exists()
            and not notice.is_symlink()
            and notice.is_file(),
            f"invalid notice {n}",
        )
        require(
            hashlib.sha256(notice.read_bytes()).hexdigest() == pin["notices"][n],
            f"notice changed: {n}",
        )
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(notice, target)
    return pin["repository"] + "@" + pin["revision"]


@contextmanager
def staging(parent):
    # Keep renames on the destination filesystem, even with a custom prefix.
    parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(dir=parent, prefix=".ryvz-user-"))
    try:
        (work / ".old").mkdir()
        yield work
    except BaseException:
        if (work / ".old").exists() and any((work / ".old").iterdir()):
            print("Recovery files retained in", work, file=sys.stderr)
        else:
            shutil.rmtree(work)
        raise
    else:
        shutil.rmtree(work)


def replace(staged, dest, undo):
    if dest.exists():
        backup = staged.parent / ".old" / dest.name
        dest.rename(backup)
        undo.callback(backup.rename, dest)
    staged.rename(dest)
    undo.callback(dest.rename, staged)


def install_binaries(*names):
    require(shutil.which("cargo"), "install Rust 1.94+ with Cargo and a native linker")
    cargo = ["cargo", "install", "--locked", "--root", prefix, "--path"]
    # Verify both tool pins and notices before installing the first binary.
    with ExitStack() as checkouts:
        builds = []
        for name in names:
            if name == "ryvz":
                builds.append([*cargo, ROOT])
                continue
            tool = name.removesuffix("-core")
            require(tool in tools, f"missing tool in ryvz.lock: {tool}")
            checkout = tool_checkout(tool, sources[tool]["revision"])
            repo = checkouts.enter_context(checkout)
            args = [*cargo, repo, "--bin", tool]
            if name == "rtk-core":
                args.append("--no-default-features")
            elif name == "rtk":
                print(
                    "Full RTK includes rtk-engine. Review the engine license "
                    "before distribution.",
                    flush=True,
                )
            builds.append(args)
        for args in builds:
            subprocess.run(args, check=True)
    print(f"Add {prefix / 'bin'} to your PATH if needed.")


def launcher_payload(exe):
    safe(exe)
    payload = (
        "#!/bin/sh\nexec python3 -B "
        + shlex.quote(str(skills / "last30days/scripts/last30days.py"))
        + ' "$@"\n'
    ).encode()
    require(
        not exe.exists() or exe.read_bytes() == payload,
        "existing last30days launcher differs",
    )
    return payload


def install_skills(selected, *, launcher=False, binaries=()):
    packages = {name: group for group, ids in categories.items() for name in ids}
    if selected is not None:
        require(selected in packages, "unknown skill ID")
        needed = required_skills(selected)
        packages = {name: group for name, group in packages.items() if name in needed}

    exe = prefix / "bin/last30days"
    if launcher:
        require("last30days" in packages, "missing last30days skill")
        launcher_payload(exe)

    targets = {}
    for name in packages:
        dest = skills / name
        receipt = receipts / (name + ".json")
        targets[name] = dest, receipt, target_state(dest, receipt)
    restore(sorted({external[name][0] for name in packages if name in external}))

    with staging(skills) as files, staging(receipts) as records, ExitStack() as undo:
        changed = []
        for name, category in packages.items():
            dest, receipt, prior = targets[name]
            source = stage_skill(name, category, files / name)
            digest = fingerprint(files / name)
            data = json_bytes({"hash": digest, "source": source, "location": str(dest)})
            if prior != (digest, data):
                (records / receipt.name).write_bytes(data)
                (records / receipt.name).chmod(0o600)
                changed.append(name)

        if launcher:
            require(
                (files / "last30days/scripts/last30days.py").is_file(),
                "missing last30days entry point",
            )
        if binaries:
            install_binaries(*binaries)

        # A build can take several minutes. Check for edits again before replacing.
        for name in changed:
            dest, receipt, prior = targets[name]
            require(target_state(dest, receipt) == prior, f"concurrent edit at {dest}")
            replace(files / name, dest, undo)
            replace(records / receipt.name, receipt, undo)
        if launcher:
            payload = launcher_payload(exe)
            if not exe.exists() or not os.access(exe, os.X_OK):
                atomic(exe, payload, 0o755)
        undo.pop_all()

    for name in changed:
        print("Installed", name, "at", skills / name)
    if selected is None or not changed:
        print(f"{len(packages)} in {skills}, {len(changed)} changed.")
    if launcher:
        print(f"Installed {exe}. Run last30days --preflight to inspect setup.")


def install_hook(client):
    require(shutil.which("ryvz"), "install ryvz first and add it to PATH")
    if client == "antigravity":
        require(
            shutil.which("agy"),
            "install the Antigravity CLI or import hooks/antigravity in the app",
        )
        plugin = str(ROOT / "hooks/antigravity")
        os.execvp("agy", ["agy", "plugin", "install", plugin])
    json_targets = {
        "codex": Path(os.environ.get("CODEX_HOME", str(home / ".codex")))
        / "hooks.json",
        "claude-code": Path(os.environ.get("CLAUDE_CONFIG_DIR", str(home / ".claude")))
        / "settings.json",
    }
    ts_targets = {
        "pi": Path(os.environ.get("PI_CODING_AGENT_DIR", str(home / ".pi/agent")))
        / "extensions/ryvz.ts",
        "opencode": config / "opencode/plugins/ryvz-on-demand/index.ts",
    }
    require(
        client in json_targets or client in ts_targets,
        "choose codex, claude-code, pi, opencode or antigravity",
    )
    if client in ts_targets:
        path = ts_targets[client]
        safe(path)
        body = (ROOT / "hooks" / (client + ".ts")).read_bytes()
        require(
            not path.exists() or path.read_bytes() == body,
            f"existing adapter differs: {path}",
        )
        if not path.exists():
            atomic(path, body)
    else:
        path = json_targets[client]
        safe(path)
        original = path.read_bytes() if path.exists() else None
        doc = json.loads(original) if original is not None else {}
        require(
            isinstance(doc, dict) and isinstance(doc.setdefault("hooks", {}), dict),
            "unexpected hooks structure",
        )
        events = doc["hooks"].setdefault("UserPromptSubmit", [])
        require(isinstance(events, list), "invalid UserPromptSubmit list")
        event = json.loads((ROOT / "hooks" / (client + ".json")).read_text())["hooks"][
            "UserPromptSubmit"
        ][0]
        if event not in events:
            require(
                event["hooks"][0]["command"] not in json.dumps(events),
                "RYVZ entry differs. Merge manually.",
            )
            events.append(event)
            require(
                (path.read_bytes() if path.exists() else None) == original,
                "concurrent settings edit",
            )
            if original is not None:
                with tempfile.NamedTemporaryFile(
                    dir=path.parent, prefix=path.name + ".ryvz-backup-", delete=False
                ) as out:
                    out.write(original)
                    print("Backup", out.name)
            atomic(path, json_bytes(doc))
    print("Adapter present at", path, ". Review and approve it in the client.")


def main(args):
    if len(args) == 1 and args[0] in {"openctx", "rtk", "rtk-core"}:
        return install_binaries(args[0])

    load_skills()
    validate()
    if args == ["all"]:
        require(sys.version_info >= (3, 12), "last30days requires Python 3.12+")
        install_skills(None, launcher=True, binaries=("ryvz", "openctx", "rtk"))
    elif args == ["ryvz"]:
        restore(skill_sources)
        install_binaries("ryvz")
    elif args == ["last30days"]:
        install_skills("last30days", launcher=True)
    elif len(args) == 2 and args[0] == "skill":
        install_skills(args[1])
    elif len(args) == 2 and args[0] == "hooks":
        install_hook(args[1])
    else:
        sys.exit("use install.sh help")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, TypeError, subprocess.CalledProcessError) as e:
        sys.exit("install: " + str(e))
