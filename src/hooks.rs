//! Render optional adapters without changing client settings.

use {
    crate::{
        cli::{write_line, write_stdout},
        lock, source,
        workspace::Workspace,
    },
    anyhow::{Result, bail},
};

pub(crate) fn print(client: &str) -> Result<()> {
    write_stdout(match client {
        "codex" => include_str!("../hooks/codex.json"),
        "claude-code" => include_str!("../hooks/claude-code.json"),
        "opencode" => include_str!("../hooks/opencode.ts"),
        "pi" => include_str!("../hooks/pi.ts"),
        "antigravity" => include_str!("../hooks/antigravity/hooks.json"),
        _ => bail!("no hook template for that client"),
    })?;
    Ok(())
}
pub(crate) fn links() -> Result<()> {
    let workspace = Workspace::open()?;
    let project_lock = workspace.lock()?;
    let paths = [".claude", ".claude/skills"];
    for root in paths {
        source::exists(std::path::Path::new(root))?;
    }
    write_line("# Optional shell commands for review only. Run at project root.")?;
    write_line("mkdir -p .claude/skills")?;
    for id in project_lock
        .items
        .keys()
        .filter(|k| project_lock.disk(k).is_some())
    {
        lock::verified(project_lock, id)?;
        write_line(format_args!(
            "if [ ! -e .claude/skills/{id} ] && [ ! -L .claude/skills/{id} ]; then ln -s ../../.agents/skills/{id} .claude/skills/{id}; fi"
        ))?;
    }
    Ok(())
}
