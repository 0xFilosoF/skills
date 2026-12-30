//! Terminal-only presentation. File writes and source resolution belong to the plan.

use {
    crate::{
        cli::{Selection, join_ids, role_summary},
        config::Publisher,
        lock,
        sync::Plan,
    },
    anyhow::Result,
    cliclack::{Theme, ThemeState, intro, log, multiselect, note, outro_cancel},
};

// Keep the focus visible even with NO_COLOR or a monochrome terminal.
struct Menu;
impl Theme for Menu {
    fn checkbox_symbol(&self, state: &ThemeState, selected: bool, active: bool) -> String {
        if matches!(state, ThemeState::Submit | ThemeState::Cancel) {
            return String::new();
        }
        let cursor = if active { "›" } else { " " };
        let mark = if selected { "x" } else { " " };
        format!("{cursor} [{mark}]")
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Extra<'a> {
    Minimal,
    Openctx,
    Pick,
    Bundle(&'a str),
}

pub(super) fn choose(publisher: &Publisher, selection: &mut Selection) -> Result<()> {
    cliclack::set_theme(Menu);
    intro("ryvz init")?;
    log::remark("↑ ↓ move   Space toggle   Enter continue   Esc cancel")?;

    if !publisher.definitions.roles.is_empty() {
        let mut roles = multiselect("Roles").required(false).max_rows(8);
        for (name, role) in &publisher.definitions.roles {
            roles = roles.item(name.clone(), name, role_summary(role));
        }
        selection.roles = roles
            .initial_values(vec!["engineering".into()])
            .interact()?;
    }

    let mut agents = multiselect("Agents").max_rows(8);
    for id in publisher.agents.keys() {
        let hint = if id == "claude-code" {
            "Optional links via ryvz hooks links claude-code"
        } else {
            ""
        };
        agents = agents.item(id.clone(), id, hint);
    }
    selection.agents = agents.initial_values(vec!["codex".into()]).interact()?;

    let mut options = Vec::new();
    if selection.from == "builtin" {
        options.push((
            Extra::Minimal,
            "Minimal mode".to_owned(),
            "Only ryvz on disk, other skills on demand".to_owned(),
        ));
    }
    if publisher.skills.contains_key("context-terms") {
        options.push((
            Extra::Openctx,
            "Enable openctx".to_owned(),
            "Requires openctx on PATH and an existing workspace".to_owned(),
        ));
    }
    if publisher.skills.len() > 1 {
        options.push((
            Extra::Pick,
            "Pick individual skills".to_owned(),
            "Choose skills on the next screen".to_owned(),
        ));
    }
    for (name, bundle) in &publisher.definitions.bundles {
        options.push((
            Extra::Bundle(name),
            format!("Bundle · {name}"),
            join_ids(&bundle.skills),
        ));
    }
    if options.is_empty() {
        return Ok(());
    }
    let mut pick = false;
    let extras = multiselect("Options and extra bundles (optional)")
        .items(&options)
        .required(false)
        .max_rows(8)
        .interact()?;
    for choice in extras {
        match choice {
            Extra::Minimal => selection.minimal = true,
            Extra::Openctx => selection.openctx = true,
            Extra::Pick => pick = true,
            Extra::Bundle(id) => selection.bundles.push(id.to_owned()),
        }
    }
    if pick {
        let mut menu = multiselect("Individual skills").required(false).max_rows(8);
        for id in publisher.skills.keys().filter(|id| *id != "ryvz") {
            menu = menu.item(id.clone(), id, "");
        }
        selection.skills = menu.interact()?;
    }
    Ok(())
}

pub(super) fn confirm(plan: &Plan) -> Result<bool> {
    let (installed, pending): (Vec<_>, Vec<_>) = plan
        .wanted
        .items
        .keys()
        .partition(|id| plan.wanted.disk(id).is_some());
    let mut summary = format!(
        "{}\nCreate {} and {}\n{}/  ({})\n{}",
        std::env::current_dir()?
            .display()
            .to_string()
            .escape_debug(),
        lock::MANIFEST,
        lock::LOCK,
        lock::STORE,
        installed.len(),
        join_ids(installed)
    );
    if !pending.is_empty() {
        summary.push_str(&format!(
            "\nOn demand ({})\n{}",
            pending.len(),
            join_ids(pending)
        ));
    }
    if plan.project.source != "builtin" {
        summary.push_str(&format!("\nSource: {}", plan.project.source.escape_debug()));
    }
    if plan.project.openctx {
        summary.push_str("\nOnboarding runs openctx check --strict. See ryvz tools for setup.");
    }
    note("Review installation", summary)?;
    let apply = cliclack::confirm("Create project files?")
        .initial_value(false)
        .interact()?;
    if !apply {
        outro_cancel("Cancelled. No files written.")?;
    }
    Ok(apply)
}
