//! Read-only role and bundle discovery and bounded host hook responses.

use {
    crate::{
        cli::{join_ids, role_summary, write_line},
        config::Names,
        workspace::Workspace,
    },
    anyhow::{Context, Result, bail},
    serde::Deserialize,
    serde_json::{Value, json},
    std::io::{self, Read},
};

fn role_index(workspace: &Workspace) -> String {
    workspace
        .definitions()
        .roles
        .iter()
        .map(|(id, role)| format!("{id}\t{}", role_summary(role)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One discovery view for hooks, manual inspection and unconstrained handoffs.
pub(crate) fn index(workspace: &Workspace) -> Result<String> {
    let mut lines = vec![role_index(workspace)];
    if let Workspace::Project {
        project,
        definitions,
        ..
    } = workspace
    {
        for id in &project.bundles {
            let names = join_ids(&definitions.bundle(id)?.skills);
            lines.push(format!("bundle {id}\t{names}"));
        }
        if !project.skills.is_empty() {
            let skills = definitions.expand(&project.skills)?;
            lines.push(format!("skills\t{}", join_ids(&skills)));
        }
    }
    Ok(lines.join("\n").trim_start().to_owned())
}

fn describe_skills(workspace: &Workspace, ids: Names) -> Result<Vec<Value>> {
    let mut skills = Vec::new();
    for skill in ids {
        let requires = workspace
            .definitions()
            .requires
            .get(&skill)
            .cloned()
            .unwrap_or_default();
        skills.push(json!({
            "id": skill,
            "description": workspace.description(&skill)?,
            "requires": requires,
        }));
    }
    Ok(skills)
}

#[derive(Deserialize)]
struct Event {
    hook_event_name: String,
}

fn hint(client: &str) -> Result<Value> {
    // The host may include prompt text. Deserialize only the name of the event.
    let mut bytes = Vec::new();
    io::stdin().take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Ok(json!({}));
    }
    let event: Event = serde_json::from_slice(&bytes)?;
    if event.hook_event_name != "UserPromptSubmit" {
        return Ok(json!({}));
    }
    let workspace = Workspace::open()?;
    let cmd = "ryvz";
    let mut instructions = include_str!("../hooks/guidance.md")
        .trim()
        .replace("{cli}", cmd);
    // The host may name a flow explicitly. Never load its private state, run
    // an adapter or invoke openctx during automatic discovery.
    if matches!(workspace, Workspace::Project { .. })
        && let Ok(name) = std::env::var("RYVZ_FLOW")
        && crate::config::valid(&name)
    {
        instructions.push_str(&format!(
            "\nFor assigned work in `{name}`, inspect `ryvz flow status {name}` and read the current task before editing. Check `ryvz flow check {name}` before reporting completion."
        ));
    }
    let rich = format!("{instructions}\n{}", index(&workspace)?);
    let hint = if rich.len() <= 2048 {
        rich
    } else {
        format!("{instructions}\nUse `{cmd} index` for the full selection.")
    };
    match client {
        "codex" | "claude-code" => Ok(
            json!({"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":hint}}),
        ),
        "antigravity" => Ok(json!({"additional_context":hint})),
        "opencode" | "pi" => Ok(json!({"context":hint})),
        _ => bail!("unknown client"),
    }
}

pub(crate) fn hook(client: &str) -> Result<()> {
    write_line(hint(client).unwrap_or_else(|_| json!({})))?;
    Ok(())
}

pub(crate) fn roles() -> Result<()> {
    write_line(role_index(&Workspace::open()?))?;
    Ok(())
}

pub(crate) fn role(name: &str) -> Result<()> {
    let workspace = Workspace::open()?;
    let role = workspace
        .definitions()
        .roles
        .get(name)
        .with_context(|| format!("unknown role {name}"))?;
    let value = json!({
        "role": name,
        "description": role.description,
        "bundles": role.bundles,
        "skills": describe_skills(&workspace, workspace.members(name)?)?,
    });
    write_line(serde_json::to_string_pretty(&value)?)?;
    Ok(())
}

pub(crate) fn bundle(id: &str) -> Result<()> {
    let workspace = Workspace::open()?;
    let definitions = workspace.definitions();
    let bundle = definitions.bundle(id)?;
    let roles = definitions
        .roles
        .iter()
        .filter(|(_, role)| role.bundles.contains(id))
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    let value = json!({
        "bundle": id,
        "roles": roles,
        "skills": describe_skills(&workspace, definitions.expand(&bundle.skills)?)?,
    });
    write_line(serde_json::to_string_pretty(&value)?)?;
    Ok(())
}
