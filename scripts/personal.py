#!/usr/bin/env python3
"""Explicit user-level installs. Never replace an unrelated skill or adapter."""

import hashlib
import json
import os
import shlex
import shutil
import sys
import tempfile
from pathlib import Path

from sources import (
    ROOT,
    categories,
    external,
    git,
    load_skills,
    require,
    restore,
    root,
    sources,
    validate,
)

prefix = Path(os.environ["RYVZ_PREFIX"])
home = Path.home()
skills = Path(os.getenv("RYVZ_USER_SKILLS", str(home / ".agents/skills")))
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


def install_skill(name, launcher=False):
    cats = [c for c, ids in categories.items() if name in ids]
    require(len(cats) == 1, "unknown skill ID")
    dest = skills / name
    receipt = prefix / "share/ryvz/receipts" / (name + ".json")
    safe(dest)
    safe(receipt)
    old = json.loads(receipt.read_text()) if receipt.exists() else {}
    if dest.exists():
        require(
            dest.is_dir()
            and old.get("location") == str(dest)
            and old.get("hash") == fingerprint(dest),
            f"unmanaged or edited skill at {dest}",
        )
    if launcher:
        exe = prefix / "bin/last30days"
        safe(exe)
        payload = (
            "#!/bin/sh\nexec python3 -B "
            + shlex.quote(str(dest / "scripts/last30days.py"))
            + ' "$@"\n'
        ).encode()
        require(
            not exe.exists() or exe.read_bytes() == payload,
            "existing last30days launcher differs",
        )
    source = "local"
    if name in external:
        key, sub = external[name]
        restore([key])
        pin = sources[key]
        source = pin["repository"] + "@" + pin["revision"]
    skills.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(dir=skills, prefix=".ryvz-user-"))
    stage = work / "new"
    backup = work / "old"
    try:
        if name in external:
            repo = root(key)
            names = git(
                "ls-tree", "-rz", "--name-only", "HEAD", "--", sub, cwd=repo
            ).split("\0")
            for n in filter(None, names):
                rel = Path(n).relative_to(sub)
                if rel.parts[0] == "evals" or (
                    name == "last30days" and rel.parts[0] == "assets"
                ):
                    continue
                origin = repo / n
                require(
                    origin.is_file() and not origin.is_symlink(),
                    f"invalid file {origin}",
                )
                target = stage / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(origin, target)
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
                    hashlib.sha256(notice.read_bytes()).hexdigest()
                    == pin["notices"][n],
                    f"notice changed: {n}",
                )
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(notice, target)
        else:
            local = ROOT / "skills" / cats[0] / name
            require(not local.is_symlink(), "unexpected local link")
            fingerprint(local)
            shutil.copytree(local, stage)
        digest = fingerprint(stage)
        if dest.exists():
            require(fingerprint(dest) == old.get("hash"), "concurrent edit")
            dest.rename(backup)
        try:
            stage.rename(dest)
            atomic(
                receipt,
                json_bytes({"hash": digest, "source": source, "location": str(dest)}),
            )
        except BaseException:
            if not stage.exists() and dest.exists():
                dest.rename(stage)
            if backup.exists():
                backup.rename(dest)
            raise
        if backup.exists():
            shutil.rmtree(backup)
    finally:
        if not backup.exists():
            shutil.rmtree(work)
        else:
            print("Recovery files retained in", work, file=sys.stderr)
    print("Installed", name, "at", dest)
    if launcher:
        atomic(exe, payload, 0o755)
        print("Installed", exe, ". Run last30days --preflight to inspect setup.")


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


if __name__ == "__main__":
    try:
        load_skills()
        validate()
        args = sys.argv[1:]
        if args == ["last30days"]:
            install_skill("last30days", True)
        elif len(args) == 2 and args[0] == "skill":
            install_skill(args[1])
        elif len(args) == 2 and args[0] == "hooks":
            install_hook(args[1])
        else:
            sys.exit("use install.sh help")
    except (OSError, ValueError, TypeError) as e:
        sys.exit("install: " + str(e))
