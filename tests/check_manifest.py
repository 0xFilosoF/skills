"""Check the publisher manifest and examples using only Python 3.11+."""

import json
import re
import tomllib
from itertools import combinations
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SKILLS = ROOT / "skills"
package = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]
toolchain = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]
assert toolchain["channel"].startswith(package["rust-version"] + ".")
plugin = json.loads((ROOT / "hooks/antigravity/plugin.json").read_text())
assert plugin["version"] == package["version"]


def identifier(s):
    return len(s) <= 64 and re.fullmatch("[a-z0-9]+(-[a-z0-9]+)*", s)


cfg = tomllib.loads((ROOT / "ryvz.toml").read_text(encoding="utf-8"))
pins = tomllib.loads((ROOT / "ryvz.lock").read_text(encoding="utf-8"))
assert pins["publisher"] == 1 and not (ROOT / "upstream.json").exists()
sources = {pkg["source"] for pkg in cfg["skills"].values() if "source" in pkg}
assert sources.isdisjoint({"rtk", "openctx"})
assert sources | {"rtk", "openctx"} == set(pins["sources"])
assert sources == set(
    re.findall(
        r'^\[submodule "([^"]+)"\]', (ROOT / ".gitmodules").read_text(), re.MULTILINE
    )
)
ids = set()
paths = []
for name, entry in cfg["skills"].items():
    group = entry["category"]
    assert identifier(group) and identifier(name)
    ids.add(name)
    if "source" in entry and not entry.get("overrides"):
        k, p = entry["source"], entry["path"]
        path = ROOT / "upstreams" / k / p
    else:
        path = SKILLS / group / name
    paths.append("./" + path.relative_to(ROOT).as_posix())
    text = (path / "SKILL.md").read_text(encoding="utf-8")
    header, meta, body = text.split("---\n", 2)
    assert not header and body.strip() and "name: " + name in meta.splitlines(), path
    assert re.search(r"^description: \S", meta, re.MULTILINE), path
    for relative in entry.get("overrides", []):
        edited = path / relative
        assert edited.is_file() and not edited.is_symlink()
        assert (ROOT / "upstreams" / entry["source"] / entry["path"] / relative).is_file()
    if entry.get("source") in {"pm", "marketing"} or name == "writing-clearly-and-concisely":
        assert "openctx" in body and "project knowledge base" in body, path
    if entry.get("overrides"):
        upstream = ROOT / "upstreams" / entry["source"] / entry["path"]
        for original in upstream.rglob("*.md"):
            rel = original.relative_to(upstream)
            if rel.parts[0] == "evals":
                continue
            doc = (path / rel).read_text(encoding="utf-8")
            assert not re.search(
                r"\.(agents|claude)/|product-marketing(-context)?\.md|~/marketing-plans", doc
            ), path / rel
    if "source" not in entry:
        for f in path.rglob("*"):
            assert not f.is_symlink()
            if f.suffix != ".md":
                continue
            for url in re.findall(r"\]\(([^\s)]+)\)", f.read_text()):
                if url.startswith(("#", "https://", "http://", "mailto:")):
                    continue
                dest = (f.parent / url.partition("#")[0]).resolve()
                assert dest.is_file() and dest.is_relative_to(path.resolve()), (
                    f,
                    url,
                )
plugin = json.loads((ROOT / ".claude-plugin/plugin.json").read_text())
assert plugin["name"] == "0xfilosof-skills"
assert plugin["skills"] == sorted(paths)
for key in ("version", "repository", "license"):
    assert plugin[key] == package[key]
assert plugin["description"].strip() and plugin["author"]["name"].strip()
assert plugin["author"]["url"] == package["repository"].rsplit("/", 1)[0]
assert {"engineering", "marketing", "writing"} <= set(plugin["keywords"])
groups = {pkg["category"] for pkg in cfg["skills"].values()}
assert {p.name for p in SKILLS.iterdir() if p.is_dir() or p.is_symlink()} == groups
for group in groups:
    expected = {k for k, v in cfg["skills"].items() if v["category"] == group}
    actual = {
        p.name for p in (SKILLS / group).iterdir() if p.is_dir() or p.is_symlink()
    }
    assert actual == expected, (group, actual ^ expected)
assert (
    set(cfg) == {"schema", "agents", "roles", "requires", "bundles", "skills"}
    and cfg["schema"] == 2
)
roles = {
    k: set(v["skills"]).union(
        *(cfg["bundles"][b]["skills"] for b in v.get("bundles", []))
    )
    for k, v in cfg["roles"].items()
}
assert all(identifier(k) and v and v <= ids for k, v in roles.items())
assert "ryvz" in ids
for k, r in cfg["roles"].items():
    assert r["description"].strip() and len(r["skills"]) == len(set(r["skills"]))
    assert set(r) <= {"description", "skills", "bundles"}
agents = cfg["agents"]
for key, target in agents.items():
    assert identifier(key) and target in {
        ".agents",
        ".claude",
        ".opencode",
        ".codex",
        ".pi",
        ".agy",
    }
deps = cfg["requires"]
for key, needs in deps.items():
    assert key in ids and needs and set(needs) <= ids


def closure(name, stack=()):
    assert name not in stack, ("dependency cycle", stack, name)
    return {name}.union(*(closure(n, stack + (name,)) for n in deps.get(name, [])))


expanded = {k: closure(k) for k in ids}


def resolve(chosen, extras=()):
    members = set(extras).union(*(roles[k] for k in chosen))
    return set().union(*(expanded[k] for k in members))


checks = 0
for n in range(1, len(roles) + 1 if len(roles) <= 14 else 3):
    for selected in combinations(roles, n):
        resolved = resolve(selected)
        assert resolved and resolved <= ids
        assert all(set(deps.get(s, [])) <= resolved for s in resolved)
        checks += 1
for key, bundle in cfg["bundles"].items():
    assert identifier(key) and set(bundle["skills"]) <= ids
for group in ("product", "marketing"):
    assert roles[group] == {k for k, row in cfg["skills"].items() if row["category"] == group}
assert "last30days" in roles["product"]
assert "last30days" in cfg["bundles"]["market-research"]["skills"]
assert "writing-clearly-and-concisely" in cfg["bundles"]["publishing"]["skills"]
assert not any(k.endswith(("-p0", "-p1")) for k in cfg["bundles"])
assert set().union(*roles.values()) == ids - {"ryvz"}
example = tomllib.loads((ROOT / "examples/bundles.toml").read_text())
for name, group in example["bundles"].items():
    assert group == cfg["bundles"][name]
team = tomllib.loads((ROOT / "examples/team.toml").read_text())
profile = tomllib.loads((ROOT / "examples/personal.toml").read_text())
for name, role in profile["roles"].items():
    assert identifier(name) and name not in team["roles"]
    assert set(role.get("bundles", [])) <= set(team["bundles"])
    team_skills = resolve(team["roles"], team["project"]["skills"])
    for bundle in team["project"]["bundles"]:
        team_skills.update(resolve([], team["bundles"][bundle]["skills"]))
    assert all(
        skill in team_skills or skill.startswith(("user:", "local:"))
        for skill in role["skills"]
    )

# Keep links usable from the source archive, including the release checklist.
for doc in [
    *ROOT.glob("*.md"),
    *(ROOT / "docs").rglob("*.md"),
    *(ROOT / "examples").rglob("*.md"),
]:
    for url in re.findall(r"\]\(([^\s)]+)\)", doc.read_text(encoding="utf-8")):
        if url.startswith(("#", "https://", "http://", "mailto:")):
            continue
        dest = (doc.parent / url.partition("#")[0]).resolve()
        assert dest.is_relative_to(ROOT) and dest.exists(), (doc, url)
print(
    f"{len(ids)} skills, {len(roles)} roles, {len(agents)} agents, {len(cfg['bundles'])} bundles, {checks} role combinations"
)
