//! Inspect build support and executable paths without running a program or opening a project.

use {
    super::write_line,
    anyhow::Result,
    std::{collections::BTreeMap, env, path::Path},
};

const LINUX_HOST: bool = cfg!(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
));
pub(super) const MANAGED: bool = LINUX_HOST && cfg!(feature = "orchestrator");

fn executable(path: &Path) -> bool {
    let Ok(file) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if file.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    file.is_file()
}

fn on_path(name: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    let binary = format!("{name}{}", env::consts::EXE_SUFFIX);
    env::split_paths(&path).any(|dir| executable(&dir.join(&binary)))
}

pub(super) fn show(json: bool) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let (os, arch) = (env::consts::OS, env::consts::ARCH);
    let paths: BTreeMap<_, _> = ["openctx", "rtk", "gh", "node"]
        .into_iter()
        .map(|name| (name, on_path(name)))
        .collect();
    let host: BTreeMap<_, _> = [
        "/usr/bin/python3",
        "/usr/bin/bwrap",
        "/usr/bin/git",
        "/usr/bin/curl",
    ]
    .into_iter()
    .filter(|_| LINUX_HOST)
    .map(|name| (name, executable(Path::new(name))))
    .collect();
    if json {
        let report = serde_json::json!({
            "schema":"tools.v1", "version":version,"os":os,"arch":arch,"flow_versions":[1,2],
            "orchestrator":MANAGED,"isolation_supported":LINUX_HOST,"isolation_probed":false,
            "host_executables":host,"on_path":paths,
        });
        return Ok(write_line(serde_json::to_string_pretty(&report)?)?);
    }
    write_line(format_args!(
        "ryvz {version} · {os}/{arch} · Flow v1 and v2"
    ))?;
    if MANAGED {
        write_line(
            "Team commands included (serve, work). Review host settings before starting a service.",
        )?;
    } else if LINUX_HOST {
        write_line(
            "Local build. To add serve and work, run ./install.sh ryvz --features orchestrator",
        )?;
    } else {
        write_line(
            "Local build. Isolated routes and team commands require Linux x86-64 or arm64.",
        )?;
    }
    if LINUX_HOST {
        write_line(
            "Host paths (curl is used by Linear). Test isolation separately with ryvz rules verify.",
        )?;
        for (path, found) in host {
            let state = if found { "found" } else { "missing" };
            write_line(format_args!("  {path} ({state})"))?;
        }
    }
    for (name, purpose) in [
        (
            "openctx",
            "Use openctx 0.3.0 with ryvz context. Check the workspace with ryvz context check.",
        ),
        ("rtk", "Filter command output with RTK's own agent hooks."),
        ("node", "Run the exported Flow example with Node 24."),
        (
            "gh",
            "GitHub delivery uses the absolute CLI path configured on the host.",
        ),
    ] {
        let status = if paths[name] { "found" } else { "missing" };
        write_line(format_args!("{name} ({status} on PATH)\n  {purpose}"))?;
    }
    write_line(
        "
Optional installs from a trusted checkout of https://github.com/0xFilosoF/skills

  ./install.sh openctx    # openctx
  ./install.sh rtk-core   # RTK without the engine
  ./install.sh rtk        # RTK with the engine

Add the install directory to PATH (default ~/.local/bin).
This inventory runs no programs. Configure agent hooks separately.",
    )?;
    Ok(())
}
