//! One pinned controlling worktree per issue and plan. Only child CLI processes
//! change directory. A candidate is a new detached Git commit kept for review.

use {
    super::{config::Config, tracker::Issue},
    crate::{execution::process, hash, lock, rules::files, source},
    anyhow::{Context, Result, ensure},
    serde_json::{Value, json},
    std::{
        fs,
        io::Read,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::Duration,
    },
};

pub(super) fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("/usr/bin/git");
    cmd.env_clear()
        .env("PATH", "/usr/bin")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .current_dir(dir)
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.autocrlf=false",
        ]);
    cmd
}

fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd.output()?;
    ensure!(out.status.success(), "trusted Git operation failed");
    Ok(String::from_utf8(out.stdout)?.trim_end().to_owned())
}

pub(super) fn base(config: &Config) -> Result<String> {
    config.confirm()?;
    let sha = output(git(&config.checkout).args([
        "rev-parse",
        "--verify",
        &format!("{}^{{commit}}", config.trusted_ref),
    ]))?;
    ensure!(crate::config::commit_id(&sha), "invalid trusted base");
    Ok(sha)
}

pub(super) fn cli(config: &Config, dir: &Path) -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.env_clear()
        .env("PATH", "/usr/bin")
        .env("LC_ALL", "C.UTF-8")
        .current_dir(dir)
        .stderr(Stdio::null());
    if let Some(root) = &config.host.project.knowledge_root {
        cmd.env("RYVZ_OPENCTX_ROOT", root);
    }
    Ok(cmd)
}

fn call(config: &Config, dir: &Path, args: &[&str], input: &Value) -> Result<String> {
    let mut cmd = cli(config, dir)?;
    cmd.args(args);
    let mut file = process::invoke(cmd, input, Duration::from_secs(60), 2 * 1024 * 1024)?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    Ok(text)
}

fn json(config: &Config, dir: &Path, args: &[&str]) -> Result<Value> {
    Ok(serde_json::from_str(&call(
        config,
        dir,
        args,
        &Value::Null,
    )?)?)
}

#[derive(Clone)]
pub(super) struct Plan {
    pub graph: Value,
    pub policy: String,
    pub checker: Option<String>,
    pub lock: String,
}

pub(super) fn inspect(config: &Config, dir: &Path, route_id: &str, sha: &str) -> Result<Plan> {
    let route = config.host.routes.get(route_id).context("unknown route")?;
    ensure!(
        output(git(dir).args(["rev-parse", "HEAD"]))? == sha,
        "checkout is on a different base"
    );
    output(git(dir).args([
        "ls-files",
        "--error-unmatch",
        "--",
        lock::MANIFEST,
        lock::LOCK,
        &route.plan,
    ]))?;
    output(git(dir).args(["diff", "--quiet", sha, "--"]))?;
    let graph = json(
        config,
        dir,
        &[
            "flow",
            "validate",
            "--plan",
            &route.plan,
            "--config",
            config.file.to_str().context("non-UTF8 host path")?,
            "--route",
            route_id,
        ],
    )?;
    let policy = json(config, dir, &["rules", "check"])?;
    ensure!(
        (graph["version"] == 2) == route.checker.is_some(),
        "checker must match the plan version"
    );
    let implementation = route
        .implementation_task
        .as_deref()
        .context("missing implementation task")?;
    if config
        .delivery
        .as_ref()
        .is_some_and(|d| d.routes.contains(route_id))
    {
        ensure!(
            graph["version"] == 2
                && graph["inputs"]["review-feedback"].is_number()
                && graph["graph"][implementation]["needs"]
                    .as_array()
                    .is_some_and(|needs| needs.iter().any(|name| name == "review-feedback")),
            "remote routes need a checked v2 implementation consuming review-feedback"
        );
    }
    ensure!(
        graph["graph"][implementation]["kind"] == "task"
            && graph["owners"]
                .as_object()
                .is_some_and(|files| files.values().any(|id| id == implementation)),
        "implementation_task must own a declared artifact"
    );
    let input = route.input.as_deref().unwrap_or("report");
    ensure!(
        graph["inputs"][input].is_number(),
        "missing tracker input in route plan"
    );
    ensure!(
        graph["drivers"].as_object().is_some_and(|v| !v.is_empty()),
        "missing verified drivers"
    );
    ensure!(
        route
            .approval_tasks
            .iter()
            .all(|task| graph["graph"].get(task).is_some()),
        "unknown approval task"
    );
    let checker = route
        .checker
        .as_ref()
        .map(|path| crate::flow::checker_identity(path, route.checker_args.clone()))
        .transpose()?;
    Ok(Plan {
        graph,
        checker,
        policy: policy["policy_digest"]
            .as_str()
            .context("missing policy digest")?
            .to_owned(),
        lock: hash::file(&dir.join(lock::LOCK))?,
    })
}

#[derive(Clone)]
pub(super) struct Project {
    pub root: PathBuf,
    pub base: String,
    pub plan: Plan,
    pub route: String,
}

pub(super) fn prepare(config: &Config, issue: &Issue, sha: &str) -> Result<Project> {
    let route = &config.host.routes[&issue.route];
    let id = hash::hash_bytes(&serde_json::to_vec(&(issue.key(), &issue.route, sha))?);
    let root = config.settings.state_dir.join("worktrees").join(&id[7..]);
    fs::create_dir_all(root.parent().context("invalid worktree")?)?;
    if !source::exists(&root)? {
        output(
            git(&config.checkout)
                .args(["worktree", "add", "--quiet", "--detach", "--"])
                .arg(&root)
                .arg(sha),
        )?;
    }
    ensure!(root.is_dir(), "invalid controlling worktree");
    let manifest =
        crate::project::ProjectManifest::parse(&source::text(&root.join(lock::MANIFEST))?)?;
    ensure!(
        manifest.project.source == "builtin",
        "managed pilot requires the locked builtin catalog"
    );
    if !root.join(".agents/skills/ryvz").is_dir() {
        call(config, &root, &["sync"], &Value::Null)?;
    }
    let plan = inspect(config, &root, &issue.route, sha)?;
    let state = root.join(".ryvz/flows/flow-delivery/state.json");
    if !source::exists(&state)? {
        json(
            config,
            &root,
            &[
                "flow",
                "start",
                "delivery",
                "--plan",
                &route.plan,
                "--config",
                config.file.to_str().context("non-UTF8 host path")?,
                "--route",
                &issue.route,
            ],
        )?;
    }
    let report = route.input.as_deref().unwrap_or("report");
    for (name, value) in [
        (report, &issue.report),
        ("review-feedback", &issue.review_feedback),
    ] {
        if plan.graph["inputs"][name].is_null() {
            ensure!(
                value.is_empty(),
                "review feedback requires a declared input"
            );
            continue;
        }
        let current = json(config, &root, &["flow", "get", "delivery", name])?;
        if current["value"] != value.as_str() {
            call(
                config,
                &root,
                &[
                    "flow",
                    "set",
                    "delivery",
                    name,
                    "--revision",
                    &current["revision"].to_string(),
                ],
                &json!(value),
            )?;
        }
    }
    Ok(Project {
        root,
        base: sha.into(),
        plan,
        route: issue.route.clone(),
    })
}

impl Project {
    pub fn dispatcher(&self, config: &Config) -> Result<Command> {
        let route = &config.host.routes[&self.route];
        let mut cmd = cli(config, &self.root)?;
        cmd.args([
            "flow",
            "run",
            "delivery",
            "--jobs",
            &config.settings.steps_per_issue.to_string(),
            "--timeout",
            &config.settings.timeout_seconds.to_string(),
            "--config",
        ])
        .arg(&config.file)
        .args(["--route", &self.route]);
        if let Some(checker) = &route.checker {
            cmd.arg("--checker").arg(checker);
            for arg in &route.checker_args {
                cmd.arg("--checker-arg").arg(arg);
            }
        }
        Ok(cmd)
    }

    fn check(&self, config: &Config, snapshot: &str, export: Option<&str>) -> Result<Value> {
        let mut args = vec!["flow", "check", "delivery", "--expect", snapshot];
        if self.plan.graph["version"] == 2 {
            args.extend(["--require-plan", &config.host.routes[&self.route].plan]);
        }
        if let Some(out) = export {
            args.extend(["--export", out]);
        }
        json(config, &self.root, &args)
    }

    /// Build a local review ref only. No push, pull request, tracker mutation or merge.
    pub fn candidate(
        &self,
        config: &Config,
        snapshot: &str,
        previous: Option<&str>,
    ) -> Result<String> {
        ensure!(
            lock::checksum(snapshot) && base(config)? == self.base,
            "base changed before review"
        );
        let current = inspect(config, &self.root, &self.route, &self.base)?;
        ensure!(
            current.lock == self.plan.lock
                && current.policy == self.plan.policy
                && current.graph == self.plan.graph,
            "review contract changed"
        );
        let staging = tempfile::tempdir_in(&config.settings.state_dir)?;
        let ready = staging.path().join("ready");
        let receipt = self.check(
            config,
            snapshot,
            Some(ready.to_str().context("non-UTF8 stage path")?),
        )?;
        let files = receipt["files"].as_object().context("no reviewed files")?;
        ensure!(!files.is_empty(), "nothing to review");
        let index = staging.path().join("index");
        let git_index = || {
            let mut cmd = git(&self.root);
            cmd.env("GIT_INDEX_FILE", &index);
            cmd
        };
        output(git_index().args(["read-tree", &self.base]))?;
        for (path, digest) in files {
            files::require_safe(path)?;
            ensure!(
                config.host.routes[&self.route].allows(path)
                    && self.plan.graph["owners"].get(path).is_some(),
                "outside approved write scope"
            );
            let file = ready.join(path);
            files::single_link(&file.symlink_metadata()?)?;
            ensure!(hash::file(&file)? == *digest, "staged bytes changed");
            let existing = output(git(&self.root).args(["ls-tree", &self.base, "--", path]))?;
            ensure!(
                existing.is_empty() || existing.starts_with("100644 blob "),
                "refuse mode change or non-file"
            );
            let blob = output(
                git(&self.root)
                    .args(["hash-object", "-w", "--no-filters", "--"])
                    .arg(&file),
            )?;
            output(git_index().args([
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                &blob,
                path,
            ]))?;
        }
        let tree = output(git_index().arg("write-tree"))?;
        let changed = output(git(&self.root).args([
            "diff-tree",
            "--no-renames",
            "--no-commit-id",
            "-r",
            "--name-only",
            "-z",
            &self.base,
            &tree,
        ]))?;
        ensure!(
            !changed.is_empty()
                && changed
                    .split_terminator('\0')
                    .all(|path| files.contains_key(path)),
            "unexpected or empty candidate diff"
        );
        let parent = previous.unwrap_or(&self.base);
        ensure!(crate::config::commit_id(parent), "invalid review parent");
        if parent != self.base {
            output(git(&self.root).args(["merge-base", "--is-ancestor", &self.base, parent]))?;
            // A replay of the same snapshot keeps the original commit reachable.
            if output(git(&self.root).args(["rev-parse", &format!("{parent}^{{tree}}")]))? == tree
                && output(git(&self.root).args(["show", "-s", "--format=%s", parent]))?
                    == format!("review: proposed flow {snapshot}")
            {
                self.check(config, snapshot, None)?;
                return Ok(parent.to_owned());
            }
        }
        let when = output(git(&self.root).args(["show", "-s", "--format=%cI", &self.base]))?;
        let head = output(
            git(&self.root)
                .env("GIT_AUTHOR_DATE", &when)
                .env("GIT_COMMITTER_DATE", &when)
                .args([
                    "-c",
                    "user.name=ryvz",
                    "-c",
                    "user.email=review@example.invalid",
                    "commit-tree",
                    &tree,
                    "-p",
                    parent,
                    "-m",
                    &format!("review: proposed flow {snapshot}"),
                ]),
        )?;
        // Recreate the commit in a clean tree and verify its actual bytes, including filters.
        let candidate = staging.path().join("candidate");
        fs::create_dir(&candidate)?;
        output(
            git_index()
                .arg("checkout-index")
                .arg("--all")
                .arg(format!("--prefix={}/", candidate.display())),
        )?;
        call(
            config,
            &candidate,
            &["flow", "verify", "--expect", snapshot],
            &receipt,
        )?;
        self.check(config, snapshot, None)?;
        ensure!(
            base(config)? == self.base,
            "base changed while checking candidate"
        );
        // Keep the object reachable for local inspection. Only the current
        // supervisor outbox entry marks a commit ready for human review.
        output(git(&self.root).args([
            "update-ref",
            &format!("refs/ryvz/candidates/{head}"),
            &head,
        ]))?;
        Ok(head)
    }
}
