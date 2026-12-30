//! Resolve one selection for the terminal, explicit flags and read-only previews.

mod wizard;

use {
    crate::{
        cli::{Selection, join_ids, role_summary, write_line},
        config::Names,
        project::{Project, ProjectManifest},
        source::Source,
        sync::{self, Plan},
    },
    anyhow::{Result, ensure},
    std::io::{self, IsTerminal},
};

pub(crate) fn list(from: &str, json: bool) -> Result<()> {
    let source = Source::resolve(from)?;
    let publisher = &source.publisher;
    if json {
        let value = serde_json::json!({
            "schema":"catalog.v1",
            "roles":publisher.definitions.roles,
            "bundles":publisher.definitions.bundles,
            "categories":source.categories(),
            "agents":publisher.agents.keys().collect::<Vec<_>>(),
        });
        return Ok(write_line(serde_json::to_string_pretty(&value)?)?);
    }
    for (name, role) in &publisher.definitions.roles {
        write_line(format_args!("role {name}: {}", role_summary(role)))?;
    }
    for (id, bundle) in &publisher.definitions.bundles {
        write_line(format_args!("bundle {id}: {}", join_ids(&bundle.skills)))?;
    }
    for (group, skills) in source.categories() {
        write_line(format_args!("{group}: {}", skills.join(", ")))?;
    }
    write_line(format_args!(
        "agents: {}",
        join_ids(publisher.agents.keys())
    ))?;
    Ok(())
}

impl Selection {
    fn empty(&self) -> bool {
        self.roles.is_empty() && self.bundles.is_empty() && self.skills.is_empty()
    }

    fn resolve(mut self, source: &Source) -> Result<ProjectManifest> {
        let roles = &source.publisher.definitions.roles;
        if self.minimal && self.empty() {
            self.roles.extend(roles.keys().cloned());
        }
        if self.openctx && roles.contains_key("context") {
            self.roles.push("context".into());
        }
        if self.agents.is_empty() {
            self.agents.push("codex".into());
        }
        let project = Project {
            source: source.spec.clone(),
            agents: Names::from_iter(self.agents),
            bundles: Names::from_iter(self.bundles),
            skills: Names::from_iter(self.skills),
            openctx: self.openctx,
            minimal: self.minimal,
        };
        ProjectManifest::select(&source.publisher, self.roles.into_iter().collect(), project)
    }
}

pub(crate) fn run(mut selection: Selection, preview: bool) -> Result<()> {
    sync::check_new()?;
    let needs_choice = selection.empty() && !selection.minimal && !selection.openctx;
    let interactive = needs_choice
        && !preview
        && selection.agents.is_empty()
        && io::stdin().is_terminal()
        && io::stderr().is_terminal()
        && std::env::var("TERM").as_deref() != Ok("dumb");
    ensure!(
        !needs_choice || interactive,
        "choose --roles, --bundles, --skills or --minimal. Try --roles engineering --agents codex"
    );
    ensure!(
        !selection.minimal || selection.from == "builtin",
        "minimal mode requires the builtin source"
    );
    let source = Source::resolve(&selection.from)?;
    if interactive {
        wizard::choose(&source.publisher, &mut selection)?;
    }
    let project = selection.resolve(&source)?;
    let plan = Plan::new_project(project, &source)?;
    if preview {
        plan.describe(None)?;
        write_line("Preview only. No files written.")?;
    } else {
        if interactive && !wizard::confirm(&plan)? {
            return Ok(());
        }
        let project = plan.apply()?;
        if project.openctx {
            write_line(
                "Onboarding needs openctx on PATH and an existing workspace. See `ryvz tools`.",
            )?;
        }
        if interactive {
            cliclack::outro("Verify with ryvz doctor. Explore with ryvz index and ryvz bundle.")?;
        }
    }
    Ok(())
}
