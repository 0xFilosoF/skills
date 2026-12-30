//! Delegate explicit requests to an existing, authorized openctx workspace.

mod snapshot;

use {
    crate::{
        cli::{Context, FileScope},
        lock::{LockFile, MANIFEST},
        project::ProjectManifest,
        source,
    },
    anyhow::{Context as _, Result, bail, ensure},
    std::{
        env,
        path::{Path, PathBuf},
        process::{Command, Stdio},
    },
};

// Pin discovery to this root even when it is nested inside another workspace.
// OpenCtx owns trust checks, path matching and packet construction.
fn config(root: &Path) -> Result<&'static str> {
    const MANAGED: &str = ".openctx/config.toml";
    const LEGACY: &str = "openctx.toml";
    ensure!(root.is_absolute(), "use an absolute RYVZ_OPENCTX_ROOT");
    let managed = source::exists(&root.join(".openctx"))? && source::exists(&root.join(MANAGED))?;
    let file = match (managed, source::exists(&root.join(LEGACY))?) {
        (true, false) => MANAGED,
        (false, true) => LEGACY,
        (true, true) => {
            bail!("found both {MANAGED} and {LEGACY}. Keep one workspace configuration")
        }
        (false, false) => bail!(
            "missing {MANAGED} or {LEGACY} at {}. Point RYVZ_OPENCTX_ROOT at an existing workspace",
            root.display()
        ),
    };
    ensure!(root.join(file).is_file(), "expected a file at {file}");
    Ok(file)
}

fn command(query: Context, configured_root: Option<&Path>) -> Result<(Command, tempfile::TempDir)> {
    let root = configured_root
        .map(Path::to_owned)
        .or_else(|| env::var_os("RYVZ_OPENCTX_ROOT").map(PathBuf::from))
        .unwrap_or(env::current_dir()?);
    let config = config(&root)?;
    let snapshot = snapshot::stage(&root, config)?;
    let mut command = Command::new("openctx");
    command.env_clear();
    if let Some(path) = env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
        .arg("-C")
        .arg(snapshot.path())
        .args(["--config", config]);
    match query {
        Context::Check => command.args(["check", "--strict"]),
        Context::Search { term } if !term.trim().is_empty() => {
            command.args(["search", "--explain", "--", &term])
        }
        Context::Get { id } if !id.trim().is_empty() => command.args(["get", "--", &id]),
        Context::Pack {
            task,
            task_file,
            scope,
            role,
            require,
            explain,
            format,
        } => {
            if let Some(text) = &task {
                crate::rules::files::scan(text)?;
            }
            if task_file.is_some() {
                use std::io::{Read, Seek, Write};
                let mut text = String::new();
                std::io::stdin().take(65537).read_to_string(&mut text)?;
                ensure!(text.len() <= 65536, "task exceeds 64 KiB");
                crate::rules::files::scan(&text)?;
                let mut data = tempfile::tempfile()?;
                data.write_all(text.as_bytes())?;
                data.rewind()?;
                command.stdin(data);
            }
            command.args(["pack", "--format", &format]);
            if explain {
                command.arg("--explain");
            }
            for (flag, values) in [
                ("--task", task.as_slice()),
                ("--task-file", task_file.as_slice()),
                ("--role", role.as_slice()),
                ("--path", scope.path.as_slice()),
                ("--require", require.as_slice()),
                ("--expect-policy", scope.expect_policy.as_slice()),
            ] {
                for value in values {
                    ensure!(!value.trim().is_empty(), "empty value for {flag}");
                    command.arg(format!("{flag}={value}"));
                }
            }
            &mut command
        }
        _ => bail!("supply a non-empty term or ID"),
    };
    Ok((command, snapshot))
}

const SETUP: &str = "cannot run openctx. Check PATH and see `ryvz tools` for setup";

pub(crate) fn run(query: Context) -> Result<()> {
    let manifest = ProjectManifest::parse(&source::text(Path::new(MANIFEST))?)?;
    LockFile::checked(&manifest)?;
    ensure!(
        manifest.project.openctx,
        "enable project.openctx in ryvz.toml and review ryvz lock first"
    );
    if let Context::Pack { scope, role, .. } = &query {
        let policy = crate::rules::Scope {
            rules: manifest.rules.as_deref(),
            role: role.as_deref(),
            task: None,
        };
        for file in &scope.path {
            policy.require(crate::rules::Action::Read, file)?;
        }
    }
    let (mut child, _snapshot) = command(query, None)?;
    let status = child.status().context(SETUP)?;
    ensure!(
        status.success(),
        "openctx failed ({status}). See the diagnostic above"
    );
    Ok(())
}

/// Called only for a checked project with openctx enabled and explicit paths.
/// Keep the user's prompt out of the child process. Do not emit partial handoffs.
pub(crate) fn evidence(scope: FileScope) -> Result<String> {
    pack(scope, None, "md", None)
}

/// Keep all delivered evidence and trust decisions. The query timestamp alone
/// changes on every call, even when the reviewed records are identical.
pub(crate) fn packet(
    scope: FileScope,
    role: Option<String>,
    root: Option<&Path>,
) -> Result<serde_json::Value> {
    let mut packet: serde_json::Value = serde_json::from_str(&pack(scope, role, "json", root)?)?;
    ensure!(
        packet["schema"] == "packet.v1"
            && packet["outcome"] == "ok"
            && packet["snapshot_id"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
            && packet["items"].is_array(),
        "expected an openctx 0.3 evidence packet"
    );
    packet
        .as_object_mut()
        .context("missing evidence")?
        .remove("as_of");
    Ok(packet)
}

fn pack(
    scope: FileScope,
    role: Option<String>,
    format: &str,
    root: Option<&Path>,
) -> Result<String> {
    let (mut child, _snapshot) = command(
        Context::Pack {
            scope,
            role,
            task: None,
            task_file: None,
            require: vec![],
            explain: true,
            format: format.into(),
        },
        root,
    )?;
    let output = child.stderr(Stdio::inherit()).output().context(SETUP)?;
    ensure!(
        output.status.success(),
        "openctx failed. No prompt generated"
    );
    let text = String::from_utf8(output.stdout)?;
    crate::rules::files::scan(&text)?;
    Ok(text)
}
