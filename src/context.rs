//! Delegate explicit requests to an existing, authorized openctx workspace.

use {
    crate::{
        cli::Context,
        lock::{LockFile, MANIFEST},
        project::ProjectManifest,
        source,
    },
    anyhow::{Context as _, Result, bail, ensure},
    std::{
        env,
        path::{Path, PathBuf},
        process::Command,
    },
};

pub(crate) fn run(query: Context) -> Result<()> {
    let manifest = ProjectManifest::parse(&source::text(Path::new(MANIFEST))?)?;
    LockFile::checked(&manifest)?;
    ensure!(
        manifest.project.openctx,
        "enable project.openctx in ryvz.toml and review ryvz lock first"
    );
    let root = env::var_os("RYVZ_OPENCTX_ROOT")
        .map(PathBuf::from)
        .unwrap_or(env::current_dir()?);
    ensure!(
        root.is_absolute() && root.join("openctx.toml").is_file(),
        "missing openctx.toml. Point RYVZ_OPENCTX_ROOT at an existing workspace"
    );
    let mut command = Command::new("openctx");
    command.arg("-C").arg(&root);
    match query {
        Context::Check => command.args(["check", "--strict"]),
        Context::Search { term } if !term.trim().is_empty() => {
            command.args(["search", &term, "--explain"])
        }
        Context::Get { id } if !id.trim().is_empty() => command.args(["get", &id]),
        _ => bail!("supply a non-empty term or ID"),
    };
    let status = command
        .status()
        .context("cannot run openctx. Check PATH and see `ryvz tools` for setup")?;
    ensure!(
        status.success(),
        "openctx failed. Verify your workspace and access"
    );
    Ok(())
}
