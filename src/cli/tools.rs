//! Report optional tools without invoking them or reading project settings.

use {super::write_line, anyhow::Result, std::env};

fn on_path(name: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    let binary = format!("{name}{}", env::consts::EXE_SUFFIX);
    env::split_paths(&path).any(|dir| {
        let Ok(file) = dir.join(&binary).metadata() else {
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
    })
}

pub(super) fn show() -> Result<()> {
    for (name, purpose) in [
        (
            "openctx",
            "Use openctx 0.3.0 with ryvz context. Verify the workspace with ryvz context check.",
        ),
        ("rtk", "Filter command output with RTK's own agent hooks."),
    ] {
        let status = if on_path(name) { "found" } else { "missing" };
        write_line(format_args!("{name} ({status} on PATH)\n  {purpose}"))?;
    }
    write_line(
        "
Both tools are optional. Reuse an existing installation or run the desired
command from a trusted checkout of https://github.com/0xFilosoF/skills

  ./install.sh openctx    # openctx
  ./install.sh rtk-core   # RTK without the engine
  ./install.sh rtk        # RTK with the engine

Add the install directory to PATH (default ~/.local/bin).
This check runs neither tool. Configure agent hooks separately.",
    )?;
    Ok(())
}
