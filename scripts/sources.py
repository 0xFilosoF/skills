#!/usr/bin/env python3
"""Pin, check and refresh the publisher. No agent or project settings here."""

import argparse
import concurrent.futures
import hashlib
import json
import os
import re
import subprocess as sp
import sys
import tempfile
import tomllib
from contextlib import contextmanager
from graphlib import TopologicalSorter
from pathlib import Path

from knowledge import adapt

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
lock = Path("ryvz.lock")
pins = tomllib.loads(lock.read_text(encoding="utf-8"))
sources = pins["sources"]
# Only install.sh builds these binaries. Validate origins here for the installer
# and for unattended revision checks. Neither is a skill dependency.
INSTALLER_REPOS = {"rtk": "rtk-ai/rtk", "openctx": "0xFilosoF/openctx"}
tools = set(sources).intersection(INSTALLER_REPOS)
external = {}
overrides = {}
categories = {}
requires = {}
skill_sources = []
is_repo = Path(".git").exists()


def lock_text():
    lines = [
        "# Generated publisher lock. Review changes with the Git submodule revisions.",
        "publisher = 1",
    ]
    for key, pin in sorted(sources.items()):
        lines.extend(
            [
                "",
                f"[sources.{key}]",
                f'repository = "{pin["repository"]}"',
                f'revision = "{pin["revision"]}"',
                f"[sources.{key}.notices]",
            ]
        )
        for name, digest in sorted(pin["notices"].items()):
            lines.append(f'{json.dumps(name)} = "{digest}"')
    return "\n".join(lines) + "\n"


def write_lock():
    data = lock_text()
    require(tomllib.loads(data) == pins, "unexpected publisher lock fields")
    with tempfile.NamedTemporaryFile(dir=ROOT, delete=False) as out:
        out.write(data.encode())
    tmp = Path(out.name)
    try:
        tmp.chmod(0o644)
        tmp.replace(lock)
    finally:
        tmp.unlink(missing_ok=True)


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def git(*args, cwd=ROOT):
    return sp.check_output(
        [
            "git",
            "-c",
            "core.hooksPath=",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.eol=lf",
            "-c",
            "protocol.version=0",
            *args,
        ],
        cwd=cwd,
        text=True,
        env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
    ).strip()


def root(k):
    return Path("upstreams") / k


def url(k):
    return "https://github.com/" + sources[k]["repository"] + ".git"


def load_skills():
    # Tool preparation needs only the publisher lock and its own origin checks.
    manifest = tomllib.loads(Path("ryvz.toml").read_text(encoding="utf-8"))
    require(
        manifest.get("schema") == 2
        and {"skills", "agents"} <= manifest.keys()
        and set(manifest)
        <= {"schema", "skills", "agents", "roles", "bundles", "requires"},
        "use a schema 2 publisher with [skills] and [agents]. Tools belong to install.sh",
    )
    external.clear()
    overrides.clear()
    categories.clear()
    for name, entry in manifest["skills"].items():
        require(
            set(entry) in (
                {"category"},
                {"category", "source", "path"},
                {"category", "source", "path", "overrides"},
            ),
            f"{name} needs a category and either both source and path or neither",
        )
        categories.setdefault(entry["category"], []).append(name)
        if "source" in entry or "path" in entry:
            external[name] = (entry["source"], entry["path"])
        if "overrides" in entry:
            files = entry["overrides"]
            require(
                isinstance(files, list)
                and "SKILL.md" in files
                and all(isinstance(p, str) and re.fullmatch(r"(?:[a-zA-Z0-9_-]+/)*[a-zA-Z0-9_-]+\.md", p) for p in files),
                f"invalid Markdown overrides for {name}",
            )
            overrides[name] = set(files)
    skill_sources[:] = sorted({v[0] for v in external.values()})
    rules = manifest.get("requires", {})
    require(isinstance(rules, dict), "expected a [requires] table")
    for name, deps in rules.items():
        require(name in manifest["skills"], f"unknown skill in [requires]: {name}")
        require(isinstance(deps, list), f"expected requires.{name} to be an array")
        for dep in deps:
            require(
                isinstance(dep, str) and dep in manifest["skills"],
                f"unknown dependency of {name}: {dep}",
            )
    # Reject cycles even in rules outside the current selection, as ryvz does.
    TopologicalSorter(rules).prepare()
    requires.clear()
    requires.update(rules)


def required_skills(name):
    """Include the selected skill and every transitive prerequisite once."""
    selected = set()
    pending = [name]
    while pending:
        current = pending.pop()
        if current not in selected:
            selected.add(current)
            pending.extend(requires.get(current, ()))
    return selected


def object_format(revision):
    require(
        re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", revision),
        "expected a full Git commit",
    )
    return "sha1" if len(revision) == 40 else "sha256"


def validate_pin(k):
    require(pins.get("publisher") == 1, "expected publisher ryvz.lock")
    v = sources[k]
    require(re.fullmatch("[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+", v["repository"]), k)
    object_format(v["revision"])
    require(
        v["notices"]
        and all(
            re.fullmatch(r"[a-zA-Z0-9._/-]+", n)
            and not any(part in {"", ".", ".."} for part in n.split("/"))
            and re.fullmatch(r"[0-9a-f]{64}", digest)
            for n, digest in v["notices"].items()
        ),
        "invalid notice lock",
    )
    if k in tools:
        require(INSTALLER_REPOS[k] == v["repository"], "tool repository mismatch: " + k)


def validate():
    require(pins.get("publisher") == 1, "expected publisher ryvz.lock")
    require(
        set(sources) == set(skill_sources) | set(tools),
        "skill sources and publisher lock disagree",
    )
    require(
        not set(skill_sources).intersection(tools), "a tool cannot be a skill source"
    )
    modules = (
        git(
            "config",
            "-f",
            ".gitmodules",
            "--name-only",
            "--get-regexp",
            r"^submodule\..*\.path$",
        ).splitlines()
        if Path(".gitmodules").exists()
        else []
    )
    require(
        sorted(modules) == [f"submodule.{k}.path" for k in skill_sources],
        "only skill sources belong in .gitmodules",
    )
    all_ids = [i for ids in categories.values() for i in ids]
    require(
        len(set(all_ids)) == len(all_ids) and set(external) <= set(all_ids),
        "duplicate or missing ID",
    )
    for x in list(sources) + list(categories) + all_ids:
        require(
            len(x) <= 64 and re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", x),
            f"invalid id {x}",
        )
    for k in skill_sources:
        validate_pin(k)
        for key, value in [("path", str(root(k))), ("url", url(k))]:
            require(
                git("config", "-f", ".gitmodules", f"submodule.{k}.{key}") == value,
                "submodule mismatch: " + k,
            )
    for i, (k, p) in external.items():
        require(
            k in sources
            and all(re.fullmatch("[a-zA-Z0-9_-]+", s) for s in p.split("/")),
            i,
        )


def notice_files(k, rev, repo=None):
    if repo is None:
        repo = root(k)
    names = git("ls-tree", "--name-only", rev, cwd=repo).splitlines()
    names = [
        n for n in names if n.startswith(("LICENSE", "NOTICE", "COPYING", "LICENSING"))
    ]
    if k == "rtk":
        names += ["engine/LICENSE", "proxy/LICENSE"]
    if k == "openctx":
        names += ["THIRD_PARTY.md"]
    require(names, "missing license records for " + k)
    return {
        n: hashlib.sha256(
            sp.check_output(["git", "show", rev + ":" + n], cwd=repo)
        ).hexdigest()
        for n in names
    }


def prepare_tool(k, rev, repo):
    validate_pin(k)
    require(k in tools, "invalid tool revision")
    require(
        repo.is_dir() and not repo.is_symlink() and not any(repo.iterdir()),
        "expected an empty temporary checkout",
    )
    git("init", "-q", "--object-format=" + object_format(rev), cwd=repo)
    git(
        "fetch",
        "-q",
        "--depth=1",
        "--no-tags",
        "--no-recurse-submodules",
        url(k),
        rev,
        cwd=repo,
    )
    require(
        git("rev-parse", "FETCH_HEAD^{commit}", cwd=repo) == rev,
        "tool revision mismatch",
    )
    git("checkout", "-q", "--detach", rev, cwd=repo)
    require(
        notice_files(k, rev, repo) == sources[k]["notices"],
        "license change needs manual review for " + k,
    )


@contextmanager
def tool_checkout(k, rev):
    with tempfile.TemporaryDirectory(prefix="ryvz-tool-") as directory:
        repo = Path(directory)
        prepare_tool(k, rev, repo)
        yield repo


def check_gitlink(k):
    if is_repo:
        link = git("ls-files", "--stage", "--", str(root(k)))
        require(
            link == f"160000 {sources[k]['revision']} 0\t{root(k).as_posix()}",
            "index gitlink mismatch for " + k,
        )


def check(k):
    if k in tools:
        with tool_checkout(k, sources[k]["revision"]):
            print(k, sources[k]["revision"][:12], flush=True)
        return
    dest = root(k)
    require(
        not dest.is_symlink() and (dest / ".git").exists(),
        f"missing {k}. Run ./install.sh sources {k}",
    )
    rev = sources[k]["revision"]
    require(git("rev-parse", "HEAD", cwd=dest) == rev, "wrong revision: " + k)
    check_gitlink(k)
    require(
        not git("status", "--porcelain", "--untracked-files=normal", cwd=dest),
        "dirty checkout: " + k,
    )
    require(
        sources[k]["notices"] == notice_files(k, rev), "license or notice changed: " + k
    )
    for i, (key, path) in external.items():
        if k != key:
            continue
        raw = (dest / path / "SKILL.md").read_text(encoding="utf-8")
        require(
            ("name: " + i) in raw.split("---", 2)[1].splitlines(),
            "upstream name mismatch: " + i,
        )
    print(k, rev[:12], flush=True)


def fetch(k):
    dest = root(k)
    rev = sources[k]["revision"]
    require(
        not dest.is_symlink() and not dest.parent.is_symlink(), "symlink in source root"
    )
    if (dest / ".git").exists():
        require(not git("status", "--porcelain", cwd=dest), "dirty checkout: " + k)
    dest.parent.mkdir(exist_ok=True)
    if not (dest / ".git").exists():
        require(
            not dest.exists() or not list(dest.iterdir()),
            "unmanaged folder " + str(dest),
        )
        dest.mkdir(exist_ok=True)
        git("init", "-q", "--object-format=" + object_format(rev), cwd=dest)
    if not (dest / ".git/index").exists() or git("rev-parse", "HEAD", cwd=dest) != rev:
        git(
            "fetch",
            "-q",
            "--depth=1",
            "--no-tags",
            "--no-recurse-submodules",
            url(k),
            rev,
            cwd=dest,
        )
        git("checkout", "-q", "--detach", rev, cwd=dest)
    check(k)


def restore(keys):
    require(
        set(keys) <= set(skill_sources),
        "sources restores only skills. Use ./install.sh rtk or ./install.sh openctx for tools",
    )
    if not keys:
        return
    require(not Path("upstreams").is_symlink(), "unsafe upstreams/")
    if is_repo:
        for k in keys:
            # Refuse a stale index before Git can move the working copy.
            check_gitlink(k)
            dest = root(k)
            require(not dest.is_symlink(), "unsafe checkout")
            if (dest / ".git").exists():
                require(
                    not git("status", "--porcelain", cwd=dest), "dirty checkout: " + k
                )

        git(
            "submodule",
            "update",
            "--init",
            "--jobs",
            "4",
            "--depth",
            "1",
            "--checkout",
            "--",
            *[str(root(k)) for k in keys],
        )
        for k in keys:
            check(k)
    else:
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            list(pool.map(fetch, keys))


def link(path, source, write):
    target = os.path.relpath(source, path.parent)
    if write and path.is_symlink() and os.readlink(path) != target:
        path.unlink()
    if write and not path.is_symlink():
        require(not path.exists(), "refusing to replace " + str(path))
        path.symlink_to(target, target_is_directory=source.is_dir())
    if is_repo and os.name != "nt":
        require(path.is_symlink() and os.readlink(path) == target, "wrong link " + str(path))


def render_package(name, path, source, write, emit, available):
    """Materialize changed Markdown for native clients and link unchanged resources."""
    key, sub = external[name]
    repo = root(key)
    require((repo / ".git").exists(), f"missing {key}. Run ./install.sh sources {key}")
    names = git("ls-tree", "-rz", "--name-only", "HEAD", "--", sub, cwd=repo)
    files = set(filter(None, names.split("\0")))
    require(all(f"{sub}/{rel}" in files for rel in overrides[name]), f"missing upstream file in {name}")
    links = set()
    for file in files:
        rel = Path(file).relative_to(sub)
        if rel.parts[0] == "evals":
            continue
        if rel.as_posix() in overrides[name]:
            continue
        # Link whole subdirectories unless they contain a local override.
        for i in range(1, len(rel.parts) + 1):
            part = Path(*rel.parts[:i])
            if not any(Path(p).is_relative_to(part) for p in overrides[name]):
                links.add(part)
                break
    require(not path.is_symlink(), "unsafe adapted directory " + str(path))
    pin = sources[key]
    upstream_url = f"https://github.com/{pin['repository']}/blob/{pin['revision']}"
    for rel in sorted(overrides[name]):
        src = source / rel
        dest = path / rel
        require(not src.is_symlink() and src.is_file(), f"invalid upstream file {src}")
        emit(dest, adapt(name, rel, src.read_text(encoding="utf-8"), upstream_url, available))
    for rel in sorted(links):
        dest = path / rel
        require(not dest.parent.is_symlink(), "unsafe link parent " + str(dest.parent))
        link(dest, source / rel, write)
    for notice in sources[key]["notices"]:
        require("/" not in notice and Path(notice) not in links, "unsupported notice " + notice)
        link(path / notice, repo / notice, write)


def render(write):
    paths = []
    available = {name for ids in categories.values() for name in ids}

    def emit(p, data):
        require(
            not p.is_symlink() and not p.parent.is_symlink(),
            "unsafe generated path " + str(p),
        )
        if write:
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(data, encoding="utf-8")
        else:
            require(p.read_text(encoding="utf-8") == data, "stale " + str(p))

    require(not Path("skills").is_symlink(), "unsafe skills root")
    for group, ids in categories.items():
        parent = Path("skills") / group
        require(not parent.is_symlink(), "unsafe category " + group)
        if write:
            parent.mkdir(parents=True, exist_ok=True)
        rows = [
            "# " + group.replace("-", " ").title(),
            "",
            "| Skill | Source |",
            "| --- | --- |",
        ]
        for i in sorted(ids):
            path = parent / i
            if i in external:
                k, sub = external[i]
                v = sources[k]
                real = root(k) / sub
                if i in overrides:
                    render_package(i, path, real, write, emit, available)
                else:
                    link(path, real, write)
                url = (
                    f"https://github.com/{v['repository']}/tree/{v['revision']}/{sub}"
                )
                origin = f"{v['repository']} @ {v['revision'][:10]}"
                if i in overrides:
                    rows.append(f"| [{i}](./{i}/SKILL.md) | [{origin}]({url}) · adapted |")
                    paths.append("./" + path.as_posix())
                else:
                    rows.append(f"| [{i}]({url}) | {origin} |")
                    paths.append("./" + real.as_posix())
            else:
                require(not path.is_symlink() and (path / "SKILL.md").is_file(), i)
                rows.append(f"| [{i}](./{i}/SKILL.md) | Maintained here |")
                paths.append("./" + path.as_posix())
        emit(parent / "README.md", "\n".join(rows) + "\n")
    package = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]
    emit(
        Path(".claude-plugin/plugin.json"),
        json.dumps(
            {
                "name": "0xfilosof-skills",
                "version": package["version"],
                "description": "Agent skills for engineering, product discovery, market research, marketing and writing.",
                "author": {"name": "Roman Lashnev", "url": "https://github.com/0xFilosoF"},
                "repository": package["repository"],
                "license": package["license"],
                "keywords": [
                    "agent-skills", "engineering", "code-review", "product-discovery",
                    "market-research", "marketing", "writing", "openctx",
                ],
                "skills": sorted(paths),
            },
            indent=2,
        )
        + "\n",
    )


def bump(keys, apply):
    require(is_repo, "refresh pins in a Git clone")
    if apply:
        require(not git("status", "--porcelain"), "start from a clean Git branch")
    changes = {}
    candidates = 0
    for k in dict.fromkeys(keys):
        if k in tools:
            validate_pin(k)
        else:
            check(k)
        repo = root(k)
        sha = git("ls-remote", url(k), "HEAD").split()[0]
        object_format(sha)
        if sha == sources[k]["revision"]:
            continue
        candidates += 1
        print(k, "candidate", sha, flush=True)
        if not apply:
            continue
        if k in tools:
            with tool_checkout(k, sha):
                changes[k] = sha
            continue
        git(
            "fetch",
            "-q",
            "--depth=1",
            "--no-tags",
            "--no-recurse-submodules",
            url(k),
            sha,
            cwd=repo,
        )
        require(
            notice_files(k, sha) == sources[k]["notices"],
            "license change needs manual review for " + k,
        )
        for name, (key, p) in external.items():
            if key == k:
                front = git("show", sha + ":" + p + "/SKILL.md", cwd=repo).split(
                    "---", 2
                )[1]
                require(
                    ("name: " + name) in front.splitlines(), "changed package " + name
                )
        changes[k] = sha
    if not apply:
        print(f"{candidates} update candidates. No changes written.")
        return
    if not changes:
        print("No pins changed.")
        return
    for k, sha in changes.items():
        if k not in tools:
            git("checkout", "-q", "--detach", sha, cwd=root(k))
        sources[k]["revision"] = sha
    write_lock()
    render(True)
    git(
        "add",
        "--",
        "ryvz.lock",
        "skills",
        ".claude-plugin/plugin.json",
        *[str(root(k)) for k in changes if k not in tools],
    )
    for k in changes:
        if k not in tools:
            check(k)
    print("Staged updates only. Review git diff --cached --submodule=short.")


def record(k):
    """Record the staged gitlink after a maintainer reviewed this checkout."""
    require(
        is_repo and k in skill_sources and re.fullmatch("[a-z0-9-]+", k),
        "choose a declared skill source in a Git clone",
    )
    remote = git("config", "-f", ".gitmodules", f"submodule.{k}.url")
    parsed = re.fullmatch(
        r"https://github\.com/([a-zA-Z0-9_-]+/[a-zA-Z0-9_.-]+)\.git", remote
    )
    require(parsed, "expected a GitHub HTTPS submodule ending in .git")
    sha = git("rev-parse", ":" + str(root(k)))
    sources[k] = {
        "repository": parsed[1],
        "revision": sha,
        "notices": notice_files(k, sha),
    }
    validate()
    check(k)
    write_lock()
    render(True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "action",
        choices=[
            "fetch",
            "check",
            "render",
            "outdated",
            "update",
            "prepare-tool",
            "record",
        ],
    )
    parser.add_argument("keys", nargs="*")
    args = parser.parse_args()
    if args.action == "prepare-tool":
        require(
            len(args.keys) == 2 and args.keys[0] in tools,
            "expected a locked tool and temporary directory",
        )
        key, folder = args.keys
        return prepare_tool(key, sources[key]["revision"], Path(folder))
    load_skills()
    if args.action == "record":
        require(len(args.keys) == 1, "record requires one skill source")
        return record(args.keys[0])
    validate()
    keys = list(dict.fromkeys(args.keys or skill_sources))
    if keys == ["all"]:
        keys = skill_sources if args.action == "fetch" else sorted(sources)
    require(set(keys) <= set(sources), "choose from " + ", ".join(sources))
    if args.action == "render":
        return render(True)
    if args.action == "fetch":
        return restore(keys)
    if args.action == "check":
        require(
            lock.read_text(encoding="utf-8") == lock_text(),
            "noncanonical publisher lock",
        )
        render(False)
        for k in keys:
            check(k)
        return
    bump(keys, args.action == "update")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, IndexError, sp.CalledProcessError) as e:
        sys.exit("sources: " + str(e))
