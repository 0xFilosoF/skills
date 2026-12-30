"""Behavior checks against the compiled binary. All writes go to throwaway directories."""

import hashlib
import json
import os
import re
import shutil
import subprocess as sp
import tempfile
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
ryvz = Path(os.environ.get("RYVZ_BIN", root / "target/debug/ryvz")).resolve()
if os.name == "nt" and not ryvz.exists():
    ryvz = ryvz.with_suffix(".exe")
checks = 0


def run(cwd, *args, ok=True, data=None, overrides=None):
    global checks
    result = sp.run(
        [ryvz, *args],
        input=data,
        cwd=cwd,
        env={**env, **(overrides or {})},
        text=True,
        capture_output=True,
        check=False,
        timeout=30,
    )
    assert (result.returncode == 0) == ok, (
        cwd,
        args,
        result.returncode,
        result.stdout,
        result.stderr,
    )
    if not ok and args[0] != "onboard":
        assert not result.stdout, (args, result.stdout)
    if not ok and args[0] == "onboard":
        assert "Ready:" not in result.stdout, result.stdout
    checks += 1
    return result.stdout if ok else result.stderr


def git(cwd, *args):
    return sp.check_output(
        ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", *args],
        cwd=cwd,
        env=env,
        text=True,
    ).strip()


def snapshot(d):
    return {
        str(p.relative_to(d)): hashlib.sha256(p.read_bytes()).hexdigest()
        if p.is_file()
        else None
        for p in d.rglob("*")
        if ".git" not in p.parts
    }


def skill(parent, name):
    f = parent / name / "SKILL.md"
    f.parent.mkdir(parents=True)
    f.write_text(
        f"---\nname: {name}\ndescription: Developer choice\n---\nPRIVATE RULE\n"
    )
    return f


def directory(name):
    d = lab / name
    d.mkdir()
    return d


def files(d):
    return d / ".agents/skills"


def closed_pipe(cwd, *args):
    global checks
    reader, writer = os.pipe()
    os.close(reader)
    with os.fdopen(writer, "wb") as stream:
        result = sp.run(
            [ryvz, *args],
            cwd=cwd,
            env=env,
            stdout=stream,
            stderr=sp.PIPE,
            check=False,
            timeout=30,
        )
    assert result.returncode == 0 and not result.stderr, result
    checks += 1


def remove_role(d, name):
    doc = d / "ryvz.toml"
    new, n = re.subn(
        r"(?ms)^\[roles\." + re.escape(name) + r"\]\n.*?(?=^\[|\Z)", "", doc.read_text()
    )
    assert n == 1
    doc.write_text(new)


with tempfile.TemporaryDirectory() as tmp:
    lab = Path(tmp).resolve()
    home = directory("home")
    env = dict(
        os.environ,
        HOME=str(home),
        XDG_CONFIG_HOME=str(home / ".config"),
        GIT_CONFIG_NOSYSTEM="1",
    )
    for key in [
        "RYVZ_OPENCTX_ROOT",
        "RYVZ_USER_SKILLS",
        "GIT_DIR",
        "GIT_WORK_TREE",
    ]:
        env.pop(key, None)
    empty = directory("empty")
    version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
    assert run(empty, "--version").strip() == f"ryvz {version}"
    assert "ryvz init" in run(empty, "init", "--help")
    assert "ryvz bundle" in run(empty, "init", "--help")
    assert "ryvz flow example --export demo" in run(empty, "--help")
    for args in (["route", "--role", "engineering"], ["categories"], ["adapter", "claude-code"]):
        assert "removed in ryvz 0.2.0" in run(empty, *args, ok=False)
    assert run(empty, "role") == run(empty, "roles")
    assert run(empty, "bundle") == run(empty, "bundles")
    # Tool discovery works without a project, a checkout or executable helpers.
    bin_dir = directory("bin")
    isolated = {"PATH": str(bin_dir)}
    status = run(empty, "tools", overrides=isolated)
    info = json.loads(run(empty, "tools", "--json", overrides=isolated))
    assert info["schema"] == "tools.v1" and info["version"] == version
    assert info["flow_versions"] == [1, 2] and not info["isolation_probed"]
    assert not any(info["on_path"].values())
    if not info["orchestrator"]:
        for args in (["serve", "--dry-run"], ["work", "list"]):
            assert "--features orchestrator" in run(empty, *args, ok=False)
    for tool in ("openctx", "rtk"):
        assert (
            f"{tool} (missing on PATH)" in status and f"./install.sh {tool}" in status
        )
    if os.name == "posix":
        fake = bin_dir / "rtk"
        fake.write_text("#!/bin/sh\necho ran > unexpected\n")
        fake.chmod(0o644)
        assert run(empty, "tools", overrides=isolated) == status
        fake.chmod(0o755)
        assert "rtk (found on PATH)" in run(empty, "tools", overrides=isolated)
        assert not list(empty.iterdir())
    review = json.loads(run(empty, "bundle", "review"))
    assert review["bundle"] == "review" and review["roles"] == ["engineering"]
    assert [s["id"] for s in review["skills"]] == ["code-review", "grilling"]
    assert "unknown bundle" in run(empty, "bundle", "missing", ok=False)
    assert "--roles" in run(empty, "init", data="", ok=False)
    assert "--roles" in run(empty, "plan", data="", ok=False)
    for invalid in (
        ["--roles", "unknown"],
        ["--skills", "unknown"],
        ["--bundles", "unknown"],
        ["--agents", "unknown", "--roles", "engineering"],
        ["--from", str(root), "--minimal"],
        ["--roles", "engineering,"],
        ["--roles", "engineering", "--bad-flag"],
    ):
        run(empty, "init", *invalid, ok=False)
    assert not list(empty.iterdir())
    (empty / "upstream.json").write_text("unrelated file")
    assert "engineering" in run(empty, "roles")
    (empty / "upstream.json").unlink()
    run(root, "roles")
    run(root, "install", "rtk", ok=False)
    initial_lock = (root / "ryvz.lock").read_bytes()
    run(root, "lock", ok=False)
    assert (root / "ryvz.lock").read_bytes() == initial_lock
    categorised = directory("categories")
    run(
        categorised,
        "init",
        "--from",
        str(root),
        "--roles",
        "engineering,product",
        "--skills",
        "caveman",
    )
    catalog = json.loads(run(categorised, "list", "--json"))
    assert catalog == json.loads(run(categorised, "list", "--json", "--from", str(root)))
    assert catalog["schema"] == "catalog.v1" and "engineering" in catalog["roles"]
    assert "review" in catalog["bundles"] and "codex" in catalog["agents"]
    assert set(catalog["categories"]) == {
        "agents-workflow",
        "core",
        "engineering",
        "marketing",
        "product",
    }
    assert (
        "mattpocock/skills@"
        in json.loads(run(categorised, "why", "grill-me"))["upstream"]
    )
    assert (files(categorised) / "last30days/scripts/last30days.py").is_file()
    assert not (files(categorised) / "last30days/assets").exists()
    for name in ("NOTICE", "LICENSE", "LICENSE-MIT", "LICENSING.md"):
        assert (files(categorised) / "caveman" / name).read_bytes() == (
            root / "upstreams/caveman" / name
        ).read_bytes()
    for name in ("code-review", "grilling"):
        expected = (root / "skills/engineering" / name / "SKILL.md").read_text()
        assert run(categorised, "read", name) == expected
        assert run(empty, "read", name) == expected
    run(categorised, "sync")
    assert {"catalog", "tools", "skills", "agents", "clients"}.isdisjoint(
        tomllib.loads((categorised / "ryvz.toml").read_text())
    )
    assert "publisher" not in tomllib.loads((categorised / "ryvz.lock").read_text())
    workflow = directory("workflow")
    run(workflow, "init", "--skills", "subagent-driven-development,writing-clearly-and-concisely,pricing")
    installed = files(workflow)
    assert {p.name for p in installed.iterdir()} == {
        "ryvz", "subagent-driven-development", "using-git-worktrees",
        "finishing-a-development-branch", "writing-clearly-and-concisely", "pricing",
    }
    helper = installed / "subagent-driven-development/scripts/sdd-workspace"
    assert helper.is_file() and (os.name == "nt" or os.access(helper, os.X_OK))
    assert not (installed / "writing-clearly-and-concisely/assets").exists()
    for name, category, doc in [
        ("writing-clearly-and-concisely", "marketing", "SKILL.md"),
        ("writing-clearly-and-concisely", "marketing", "references/editing.md"),
        ("pricing", "product", "references/pricing-page-teardown.md"),
    ]:
        expected = (root / "skills" / category / name / doc).read_text()
        assert (installed / name / doc).read_text() == expected
        assert run(workflow, "read", name, doc) == expected
    run(workflow, "doctor")

    publishing = directory("publishing")
    run(publishing, "init", "--bundles", "publishing")
    assert {p.name for p in files(publishing).iterdir()} == {
        "ryvz", "writing-clearly-and-concisely", "content-strategy", "copywriting", "social",
    }
    assert "writing-clearly-and-concisely" in run(publishing, "read", "copywriting")
    run(publishing, "doctor")

    badpub = directory("bad-pins")
    shutil.copy(root / "ryvz.toml", badpub)
    run(lab, "list", "--from", str(badpub), ok=False)
    # The Rust resolver reads only package origins referenced by [skills].
    base_lock = (root / "ryvz.lock").read_text()
    base_manifest = (root / "ryvz.toml").read_text()
    no_tools = re.sub(
        r"(?ms)^\[sources\.(?:rtk|openctx)\]\n.*?(?=^\[sources\.[a-z0-9-]+\]$|\Z)",
        "",
        base_lock,
    )
    assert "rtk-ai/rtk" not in no_tools and "0xFilosoF/openctx" not in no_tools
    (badpub / "ryvz.lock").write_text(no_tools)
    canonical = run(lab, "list", "--from", str(badpub))
    assert "codex" in canonical
    (badpub / "ryvz.lock").write_text(
        base_lock.replace("[sources.matt]", "[sources.other]").replace(
            "[sources.matt.notices]", "[sources.other.notices]"
        )
    )
    run(lab, "list", "--from", str(badpub), ok=False)
    (badpub / "ryvz.lock").write_text(base_lock)
    legacy = (
        base_manifest.replace("[skills]", "[catalog.skills]").replace(
            "[agents]", "[clients]"
        )
        + '\n[tools.openctx]\nrepository = "0xFilosoF/openctx"\n[tools.rtk]\nrepository = "rtk-ai/rtk"\n'
    )
    (badpub / "ryvz.toml").write_text(legacy)
    assert canonical == run(lab, "list", "--from", str(badpub))
    shutil.copytree(root / "skills/core", badpub / "skills/core")
    legacy_project = directory("from-nested-publisher")
    run(legacy_project, "init", "--from", str(badpub), "--skills", "context-terms")
    converted = tomllib.loads((legacy_project / "ryvz.toml").read_text())
    assert set(converted) == {"schema", "project", "roles", "bundles", "requires"}
    assert converted["project"]["agents"] == ["codex"]
    assert converted["project"]["skills"] == ["context-terms"]
    assert (badpub / "ryvz.toml").read_text() == legacy
    run(legacy_project, "doctor")
    (badpub / "ryvz.toml").write_text(legacy + "\n[skills]\n")
    run(lab, "list", "--from", str(badpub), ok=False)
    (badpub / "ryvz.toml").write_text(base_manifest.replace("[agents]", "[clients]"))
    assert "agents" in run(lab, "list", "--from", str(badpub), ok=False)
    (badpub / "ryvz.toml").write_text(
        base_manifest + '\n[tools.rtk]\nrepository = "rtk-ai/rtk"\n'
    )
    assert "install.sh" in run(lab, "list", "--from", str(badpub), ok=False)
    # A v0.5 index remains a read-only input for old references.
    indexed = directory("indexed")
    (indexed / "ryvz.toml").write_text('schema = 2\n[clients]\ncodex = ".agents"\n')
    (indexed / "upstream.json").write_text(
        json.dumps(
            {
                "categories": {"core": ["ryvz", "context-terms"]},
                "external": {},
                "sources": {},
            }
        )
    )
    shutil.copytree(root / "skills/core", indexed / "skills/core")
    previous_index = snapshot(indexed)
    from_index = directory("from-index")
    run(from_index, "init", "--from", str(indexed), "--skills", "context-terms")
    assert "context-terms" in run(from_index, "read", "context-terms")
    assert previous_index == snapshot(indexed)
    # Two explicitly selected bundles share one installation even without roles.
    bundles = directory("bundles")
    manifest_path = bundles / "ryvz.toml"
    shutil.copy(root / "examples/bundles.toml", manifest_path)
    before = snapshot(bundles)
    assert "Add code-review" in run(bundles, "preview")
    assert snapshot(bundles) == before
    run(bundles, "lock")
    run(bundles, "doctor")
    assert {p.name for p in files(bundles).iterdir()} == {
        "ryvz",
        "code-review",
        "grilling",
        "context-terms",
    }
    assert json.loads(run(bundles, "why", "code-review"))["owners"] == [
        "bundle:onboarding",
        "bundle:review",
    ]
    assert not run(bundles, "role").strip()
    assert not json.loads(run(bundles, "bundle", "review"))["roles"]
    event = '{"hook_event_name":"UserPromptSubmit"}'
    assert "skills\tcontext-terms" in json.loads(run(from_index, "hook", "pi", data=event))["context"]
    hint = json.loads(run(bundles, "hook", "pi", data=event))["context"]
    assert "bundle review\tcode-review, grilling" in hint
    assert "bundle onboarding\tcode-review, context-terms" in hint
    manifest_path.write_text(
        manifest_path.read_text().replace('["review", "onboarding"]', '["review"]')
    )
    run(bundles, "lock")
    assert not (files(bundles) / "context-terms").exists()
    assert json.loads(run(bundles, "why", "code-review"))["owners"] == ["bundle:review"]
    hint = json.loads(run(bundles, "hook", "pi", data=event))["context"]
    assert "bundle onboarding" not in hint and "bundle review" in hint
    single = directory("bundle-only")
    run(single, "init", "--bundles", "review")
    assert snapshot(files(single)) == snapshot(files(bundles))
    run(single, "bundle", "onboarding", ok=False)
    run(single, "onboard", overrides=isolated)
    # A custom bundle in minimal mode must resolve dependencies on demand.
    custom = directory("custom")
    (custom / "ryvz.toml").write_text(
        'schema = 2\n[project]\nsource = "builtin"\nagents = ["codex"]\n'
        'minimal = true\nbundles = ["design"]\n[bundles.design]\nskills = ["grill-me"]\n'
        '[requires]\ngrill-me = ["grilling"]\n'
    )
    run(custom, "lock")
    detail = json.loads(run(custom, "bundle", "design"))
    assert [s["id"] for s in detail["skills"]] == ["grill-me", "grilling"]
    assert detail["skills"][0]["requires"] == ["grilling"]
    assert [p.name for p in files(custom).iterdir()] == ["ryvz"]
    assert json.loads(run(custom, "why", "grilling"))["owners"] == ["bundle:design"]
    team = directory("team")
    args = [
        "--roles",
        "engineering",
        "--bundles",
        "onboarding",
        "--agents",
        "codex,pi,opencode,claude-code",
        "--openctx",
    ]
    report = run(team, "plan", *args)
    assert "Add code-review" in report and "Write ryvz.lock" in report
    assert not list(team.iterdir())
    assert "ryvz tools" in run(team, "init", *args)
    assert {x.name for x in team.iterdir()} == {"ryvz.toml", "ryvz.lock", ".agents"}
    assert {x.name for x in (team / ".agents").iterdir()} == {"skills"}
    assert len(list(files(team).iterdir())) == 6
    assert (team / "ryvz.toml").read_text() == (root / "examples/team.toml").read_text()
    original = snapshot(team)
    run(team, "init", *args, ok=False)
    assert "0 file trees changed" in run(team, "sync")
    run(team, "doctor")
    index = run(team, "index")
    assert "engineering\t" in index and "bundle onboarding\t" in index
    assert "bundle market-research\t" not in index
    policy = json.loads(run(team, "rules", "check"))
    denied = json.loads(run(team, "rules", "explain", "fs.read", ".env"))
    assert denied["effect"] == "deny" and denied["policy_digest"] == policy["policy_digest"]
    run(team, "lock")
    assert snapshot(team) == original
    assert "onboarding" in json.loads(run(team, "bundle"))
    assert json.loads(run(team, "role", "engineering"))["bundles"] == ["review"]
    assert json.loads(run(team, "bundle", "review")) == review
    for name in ("ryvz", "context-terms"):
        assert (files(team) / name / "LICENSE").read_bytes() == (
            root / "skills/core" / name / "LICENSE"
        ).read_bytes()
    assert set(json.loads(run(team, "why", "code-review"))["owners"]) == {
        "bundle:onboarding",
        "role:engineering",
    }
    assert set(json.loads(run(team, "why", "grilling"))["owners"]) == {
        "role:engineering"
    }
    assert "engineering" in run(files(team) / "ryvz", "roles")
    assert "ln -s ../../.agents/skills/ryvz" in run(files(team) / "ryvz", "hooks", "links", "claude-code")
    for client in ["codex", "opencode", "pi", "antigravity", "claude-code"]:
        run(team, "hooks", "print", client)
        hints = [
            run(
                team,
                "hook",
                client,
                data=json.dumps({"hook_event_name": "UserPromptSubmit", "prompt": q}),
            )
            for q in ["Маркетинг", "Review my code"]
        ]
        assert (
            hints[0] == hints[1]
            and "engineering" in hints[0]
            and "Маркетинг" not in hints[0]
        )
        assert json.loads(run(team, "hook", client, data="bad")) == {}
    assert snapshot(team) == original
    employee = directory("employee")
    for filename in ["ryvz.toml", "ryvz.lock"]:
        shutil.copy(team / filename, employee)
    # A missing knowledge checkout fails visibly. Skill restore still succeeded.
    failure = run(employee, "onboard", ok=False)
    assert ".openctx/config.toml" in failure and "openctx.toml" in failure
    assert "Skills restored" in failure
    assert snapshot(employee) == original
    example = {"RYVZ_OPENCTX_ROOT": str(root / "examples/openctx")}
    assert "absolute" in run(
        employee, "context", ok=False, overrides={"RYVZ_OPENCTX_ROOT": "."}
    )
    assert "enable project.openctx" in run(single, "context", ok=False, overrides=example)
    assert "ryvz tools" in run(
        employee, "context", "check", overrides={**example, **isolated}, ok=False
    )
    # Never choose between conflicting workspaces or discover a parent on a miss.
    workspace = directory("project with spaces")
    shutil.copytree(root / "examples/openctx", workspace, dirs_exist_ok=True)
    child = workspace / "other"
    child.mkdir()
    ctx = {"RYVZ_OPENCTX_ROOT": str(workspace)}
    assert "missing" in run(
        employee, "context", ok=False, overrides={"RYVZ_OPENCTX_ROOT": str(child)}
    )
    config = workspace / ".openctx/config.toml"
    legacy = workspace / "openctx.toml"
    legacy.write_text(config.read_text().replace(".openctx/knowledge", "knowledge"))
    assert "both" in run(employee, "context", ok=False, overrides=ctx)
    if live := os.environ.get("RYVZ_TEST_CONTEXT"):
        # A legacy workspace under an override and an in-project managed workspace.
        managed = workspace / ".openctx"
        managed.rename(employee / ".openctx")
        run(files(employee), "context", "check")
        run(files(employee), "context")
        (employee / ".openctx/knowledge").rename(workspace / "knowledge")
        run(employee, "onboard", overrides=ctx)
        legacy.unlink()
        (employee / ".openctx").rename(managed)
        (workspace / "knowledge").rename(managed / "knowledge")
        prior = snapshot(workspace)
        run(employee, "onboard", overrides=example)
        assert "local:terms/active-user" in run(
            employee, "context", "search", "active user", overrides=example
        )
        assert "Signing in alone does not count" in run(
            employee, "context", "get", "local:terms/active-user", overrides=example
        )
        record = "local:terms/active-user"
        file = ".openctx/knowledge/terms/active-user.md"
        path = "src/metrics/daily.mjs"
        query = ["context", "pack", "--format", "json", "--explain"]
        pack = [*query, "--expect-policy", "daily-metric"]
        packet = json.loads(run(
            files(employee), *pack, "--path", path, "--role", "reviewer",
            "--task-file", "-", data="Check DAU", overrides=ctx,
        ))
        assert packet["outcome"] == "ok" and packet["role"] == "reviewer"
        assert packet["requirements"]["matches"] == {"daily-metric": [path]}
        item, = packet["items"]
        assert item["id"] == record and item["file"] == file and item["required"]
        assert item["trust"] == "human-reviewed" and not item["excerpt"]
        assert item["text"] == (workspace / file).read_text().split("---\n", 2)[2].strip()
        moved = "src/moved/daily.mjs"
        # A hit by name cannot prove the policy still applies after moving a file.
        explicit = ["--path", moved, "--require", record]
        forced = json.loads(run(employee, *query, *explicit, overrides=ctx))
        assert forced["items"][0]["id"] == record and not forced.get("requirements")
        assert "daily-metric" in run(employee, *pack, *explicit, overrides=ctx, ok=False)
        assert snapshot(workspace) == prior and snapshot(employee) == original
        term = workspace / file
        stable = term.read_text()
        invalid_terms = [
            ("draft", stable.replace("type: Term", "type: Term\nstatus: draft")),
            ("trust", re.sub(r"(?ms)^verified:.*?(?=^title:)", "", stable)),
        ]
        for reason, invalid in invalid_terms:
            term.write_text(invalid)
            run(employee, "onboard", overrides=ctx, ok=False)
            error = run(employee, *pack, "--path", path, overrides=ctx, ok=False)
            assert "REQUIRED_UNAVAILABLE" in error and f"({reason})" in error
        term.write_text(stable)
        run(employee, "onboard", overrides=ctx)
        assert snapshot(workspace) == prior and snapshot(employee) == original
        print("Real openctx onboarding, policy delivery, move, draft and trust checks passed")
    if live and live != "1":
        delivery = {"RYVZ_OPENCTX_ROOT": live}
        run(employee, "onboard", overrides=delivery)
        assert "local:rules/retry" in run(
            employee, "context", "search", "retry", overrides=delivery
        )
        assert "original event ID" in run(
            employee, "context", "get", "local:rules/retry", overrides=delivery
        )
        assert original == snapshot(employee)
        print("Real openctx check, search and get passed")
    if live:
        # The handoff must carry the same evidence and fail closed on every rejected scope.
        prompt = [
            "prompt", "--role", "engineering", "--skills", "code-review",
            "--task-file", "-", "--expect-policy", "daily-metric", "--path",
        ]
        goal = "Проверь DAU $(exit 1)"
        handoff = run(employee, *prompt, path, data=goal, overrides=ctx)
        assert all(value in handoff for value in (goal, record, file, item["text"], packet["snapshot_id"]))
        run(employee, *prompt, moved, data=goal, overrides=ctx, ok=False)
        for _, invalid in invalid_terms:
            term.write_text(invalid)
            run(employee, *prompt, path, data=goal, overrides=ctx, ok=False)
        term.write_text(stable)
        assert snapshot(workspace) == prior and snapshot(employee) == original
        print("Verified handoff contents and refusal without policy coverage or trust")
    my = skill(home / ".agents/skills", "rust-style")
    mine = skill(files(employee), "company-style")
    with_local = snapshot(employee)
    role = [
        "role",
        "add",
        "my-backend",
        "--skills",
        "code-review,user:rust-style,local:company-style",
        "--bundles",
        "onboarding",
        "--description",
        "Review with our rules",
    ]
    run(
        employee,
        *role,
        overrides={"XDG_CONFIG_HOME": str(employee / ".config")},
        ok=False,
    )
    assert not (employee / ".config").exists()
    run(employee, *role)
    assert "my-backend" in run(employee, "roles")
    assert "my-backend" not in run(team, "roles")
    assert "my-backend" not in run(
        employee, "roles", overrides={"XDG_CONFIG_HOME": str(lab / "other")}
    )
    ids = {s["id"] for s in json.loads(run(employee, "role", "my-backend"))["skills"]}
    assert ids == {
        "context-terms",
        "code-review",
        "user:rust-style",
        "local:company-style",
    }
    assert run(employee, "read", "user:rust-style") == my.read_text()
    assert run(employee, "read", "local:company-style") == mine.read_text()
    run(employee, *role, ok=False)
    run(
        employee,
        "role",
        "add",
        "engineering",
        "--description",
        "collision",
        "--skills",
        "code-review",
        ok=False,
    )
    run(
        employee,
        "role",
        "add",
        "bad",
        "--description",
        "missing",
        "--skills",
        "unknown",
        ok=False,
    )
    run(employee, "sync")
    run(employee, "role", "remove", "my-backend")
    run(employee, "read", "user:rust-style", ok=False)
    assert snapshot(employee) == with_local and my.exists()
    assert not list(employee.rglob(".mars"))
    # Remove one role, keeping the shared skill, then update a second clone from Git.
    d = directory("roles")
    run(d, "init", "--roles", "engineering", "--bundles", "onboarding")
    independent = skill(files(d), "company-style")
    git(d, "init", "-q")
    git(d, "add", "ryvz.toml", "ryvz.lock")
    git(d, "commit", "-qm", "A")
    prior = git(d, "rev-parse", "HEAD")
    other = lab / "before"
    shutil.copytree(files(d), other)
    remove_role(d, "engineering")
    before = snapshot(d)
    run(d, "sync", ok=False)
    run(d, "preview")
    assert snapshot(d) == before
    run(d, "lock")
    assert (
        (files(d) / "code-review").exists()
        and independent.is_file()
        and not (files(d) / "grill-me").exists()
    )
    git(d, "add", "ryvz.toml", "ryvz.lock")
    git(d, "commit", "-qm", "B")
    shutil.rmtree(files(d))
    shutil.copytree(other, files(d))
    run(d, "preview", "--previous", prior)
    assert (files(d) / "grill-me").is_dir()
    run(d, "sync", "--previous", prior)
    assert not (files(d) / "grill-me").exists() and independent.is_file()
    run(d, "sync", "--previous", prior)
    run(d, "sync", "--previous", "HEAD", ok=False)
    run(d, "doctor")
    # Refuse non-owned outputs before writing anything.
    col = directory("collision")
    skill(files(col), "grill-me")
    snap = snapshot(col)
    run(col, "init", "--roles", "engineering", ok=False)
    assert snap == snapshot(col)
    # Dependency cycles, partial package edits, stale lock, destructive orphan.
    altered = files(team) / "grilling/SKILL.md"
    altered.write_text(altered.read_text() + "\nMY CHANGES")
    shutil.rmtree(files(team) / "ryvz")
    before = snapshot(team)
    for command in ["doctor", "lock", "sync"]:
        run(team, command, ok=False)
    run(team, "read", "grilling", ok=False)
    assert before == snapshot(team)
    remove_role(team, "engineering")
    run(team, "lock", ok=False)
    assert "MY CHANGES" in altered.read_text()
    mini = directory("minimal")
    run(mini, "init", "--minimal")
    assert [p.name for p in files(mini).iterdir()] == ["ryvz"]
    assert (
        run(mini, "read", "grill-me")
        == (root / "upstreams/matt/skills/productivity/grill-me/SKILL.md").read_text()
    )
    run(mini, "read", "grill-me", "../ryvz/SKILL.md", ok=False)
    run(mini, "read", "grill-me", "/etc/passwd", ok=False)
    run(mini, "sync")
    run(mini, "doctor")
    if os.name == "posix":
        closed_pipe(mini, "read", "last30days")
        closed_pipe(mini, "list")
        shutil.rmtree(files(mini) / "ryvz")
        closed_pipe(mini, "sync")
        run(mini, "doctor")
    run(mini, "context", "check", ok=False)
    bad = mini / "ryvz.toml"
    bad.write_text(bad.read_text() + '\ngrilling = ["grill-me"]\n')
    assert "cycle" in run(mini, "lock", ok=False)
    if os.name != "nt":
        unsafe = directory("symlink")
        (unsafe / ".agents").symlink_to(home / ".agents", target_is_directory=True)
        run(unsafe, "init", "--minimal", ok=False)
        assert not (home / ".agents/skills/ryvz").exists()
    pub = directory("publisher")
    # Exercise the v0.4 flat publisher compatibility path.
    manifest = (root / "ryvz.toml").read_text()
    (pub / "ryvz.toml").write_text(manifest.split("[skills]")[0])
    for sid, entry in tomllib.loads(manifest)["skills"].items():
        if sid not in {"ryvz", "code-review", "grill-me", "grilling", "evidence-driven-engineering"}:
            continue
        if "source" in entry:
            src = root / "upstreams" / entry["source"] / entry["path"]
        else:
            src = root / "skills" / entry["category"] / sid
        shutil.copytree(src, pub / "skills" / sid)
    original_skill = pub / "skills/grill-me/SKILL.md"
    original_skill.write_text(original_skill.read_text() + "\nPUBLISHER A\n")
    consumer = directory("consumer")
    run(consumer, "init", "--roles", "engineering", "--from", "../publisher")
    assert "PUBLISHER A" in run(consumer, "read", "grill-me")
    original_skill.write_text(original_skill.read_text() + "\nPUBLISHER B\n")
    assert "PUBLISHER B" not in run(consumer, "read", "grill-me")
    assert "Update grill-me" in run(consumer, "preview")
    run(consumer, "lock")
    assert "PUBLISHER B" in run(consumer, "read", "grill-me")
    shutil.rmtree(files(consumer) / "grill-me")
    original_skill.write_text(original_skill.read_text() + "\nPUBLISHER C\n")
    run(consumer, "sync", ok=False)
    assert not (files(consumer) / "grill-me").exists()
    # A Git publisher and an application may use different object formats.
    for source_format, project_format in [("sha1", "sha256"), ("sha256", "sha1")]:
        repo = lab / ("publisher-" + source_format)
        shutil.copytree(pub, repo)
        git(repo, "init", "-q", "--object-format=" + source_format)
        git(repo, "add", ".")
        git(repo, "commit", "-qm", "skills")
        sha = git(repo, "rev-parse", "HEAD")
        gitproject = directory("consumer-" + project_format)
        git(gitproject, "init", "-q", "--object-format=" + project_format)
        settings = {
            "GIT_CONFIG_COUNT": "1",
            "GIT_CONFIG_KEY_0": "url." + repo.as_uri() + ".insteadOf",
            "GIT_CONFIG_VALUE_0": "https://github.com/ryvz-fixture/skills.git",
            "GIT_ALLOW_PROTOCOL": "file",
        }
        run(
            gitproject,
            "init",
            "--from",
            "ryvz-fixture/skills",
            "--roles",
            "engineering",
            overrides=settings,
        )
        pinned = "ryvz-fixture/skills@" + sha
        assert (
            tomllib.loads((gitproject / "ryvz.toml").read_text())["project"]["source"]
            == pinned
        )
        git(gitproject, "add", "ryvz.toml", "ryvz.lock")
        git(gitproject, "commit", "-qm", "initial selection")
        prior = git(gitproject, "rev-parse", "HEAD")
        run(gitproject, "sync", "--previous", prior, overrides=settings)
        shutil.rmtree(files(gitproject) / "grill-me")
        run(gitproject, "doctor", ok=False)
        run(gitproject, "sync", overrides=settings)
        assert "PUBLISHER C" in run(gitproject, "read", "grill-me")
        run(gitproject, "read", "caveman", ok=False)
        run(
            empty,
            "plan",
            "--from",
            pinned,
            "--roles",
            "engineering",
            overrides=settings,
        )
        assert not list(empty.iterdir())
        assert not (gitproject / ".ryvz-applying").exists()
    # Model a publisher with local adaptations and a pinned external wrapper.
    # Only the selected external repository is reachable.
    publisher = directory("gitlinks")
    git(publisher, "init", "-q", "--object-format=sha1")
    for filename in ["ryvz.toml", "ryvz.lock", ".gitmodules"]:
        shutil.copy(root / filename, publisher)
    for name, entry in tomllib.loads(manifest)["skills"].items():
        if "source" not in entry:
            path = Path("skills") / entry["category"] / name
            shutil.copytree(root / path, publisher / path)
    git(publisher, "add", ".")
    pins = tomllib.loads(initial_lock.decode())["sources"]
    for name in {
        v["source"] for v in tomllib.loads(manifest)["skills"].values() if "source" in v
    }:
        git(
            publisher,
            "update-index",
            "--add",
            "--cacheinfo",
            f"160000,{pins[name]['revision']},upstreams/{name}",
        )
    git(publisher, "commit", "-qm", "publisher with pinned submodules")
    sha = git(publisher, "rev-parse", "HEAD")
    imports = directory("imports")
    git(imports, "init", "-q", "--object-format=sha256")
    settings = {
        "GIT_CONFIG_COUNT": "2",
        "GIT_CONFIG_KEY_0": f"url.{publisher.as_uri()}.insteadOf",
        "GIT_CONFIG_VALUE_0": "https://github.com/ryvz-fixture/submodules.git",
        "GIT_CONFIG_KEY_1": f"url.{(root / 'upstreams/matt').as_uri()}.insteadOf",
        "GIT_CONFIG_VALUE_1": f"https://github.com/{pins['matt']['repository']}.git",
        "GIT_ALLOW_PROTOCOL": "file",
    }
    args = ["init", "--from", "ryvz-fixture/submodules", "--roles", "engineering"]
    run(imports, *args, overrides=settings)
    assert tomllib.loads((imports / "ryvz.toml").read_text())["project"]["source"] == (
        "ryvz-fixture/submodules@" + sha
    )
    for name in ("code-review", "grill-me", "grilling"):
        assert (files(imports) / name / "LICENSE").read_bytes() == (
            root / "upstreams/matt/LICENSE"
        ).read_bytes()
        assert (files(imports) / name / "SKILL.md").read_bytes() == (
            root / "skills/engineering" / name / "SKILL.md"
        ).read_bytes()
    before = snapshot(imports)
    shutil.rmtree(files(imports) / "code-review")
    run(imports, "sync", overrides=settings)
    assert snapshot(imports) == before
    run(imports, "doctor", overrides={"GIT_ALLOW_PROTOCOL": ""})
    # A bad notice must fail before init creates even one project file.
    digest = pins["matt"]["notices"]["LICENSE"]
    (publisher / "ryvz.lock").write_text(base_lock.replace(digest, "0" * 64))
    git(publisher, "commit", "-qm", "mismatched notice", "--", "ryvz.lock")
    assert "notice checksum mismatch" in run(empty, *args, ok=False, overrides=settings)
    assert not list(empty.iterdir())
    assert not any(
        (d / n).exists()
        for d in [employee, consumer, d]
        for n in [".mars", "mars.lock", "mars.toml", ".ryvz-applying"]
    )
    print(f"{checks} CLI invocations passed")
