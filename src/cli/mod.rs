//! Parse command arguments and dispatch to the project, publisher and host operations.

mod args;
mod tools;

#[cfg(all(feature = "orchestrator", target_os = "linux"))]
pub(crate) use args::WorkCommand;

pub(crate) use args::{Context, FileScope, Flow, Prompt, RulesCommand, Run, Selection};
use {
    crate::{
        config::{self, Role},
        context, hooks, init, lock, prompt, runtime,
        source::{self, Source},
        sync::{self, Mode},
        workspace::{self, Workspace},
    },
    anyhow::{Context as _, Result},
    args::{Action, Cli, RoleEdit},
    clap::{CommandFactory, Parser},
    std::{
        ffi::OsString,
        fmt,
        io::{self, Write},
        path::Path,
        process::ExitCode,
    },
};

// A downstream filter can finish before us. A closed pipe must not panic or
// interrupt a requested sync. Other stdout errors remain visible to callers.
pub(crate) fn write_stdout(value: impl fmt::Display) -> io::Result<()> {
    match write!(io::stdout().lock(), "{value}") {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

pub(crate) fn write_line(value: impl fmt::Display) -> io::Result<()> {
    write_stdout(format_args!("{value}\n"))
}

pub(crate) fn join_ids<'a>(ids: impl IntoIterator<Item = &'a String>) -> String {
    ids.into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn role_summary(role: &Role) -> String {
    let mut summary = role
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !role.bundles.is_empty() {
        summary.push_str(&format!(" Bundles: {}.", join_ids(&role.bundles)));
    }
    summary
}

/// Construct the full CLI without parsing arguments or accessing the filesystem.
///
/// ```
/// let command = ryvz::command();
/// assert!(command.find_subcommand("init").is_some());
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}

/// Only a publisher in this directory overrides the embedded category list.
fn categories() -> Result<()> {
    let manifest = Path::new(lock::MANIFEST);
    let source = if source::exists(manifest)? {
        let table = config::document(&source::text(manifest)?)?;
        if table.contains_key("project") {
            crate::project::ProjectManifest::from_table(table)?;
            Source::builtin()?
        } else {
            Source::here(table)?
        }
    } else {
        Source::builtin()?
    };
    write_line(serde_json::to_string_pretty(&source.categories())?)?;
    Ok(())
}

fn edit_role(edit: RoleEdit) -> Result<()> {
    match edit {
        RoleEdit::Add {
            name,
            description,
            skills,
            bundles,
        } => Workspace::edit_role(
            &name,
            Some(Role {
                agent: None,
                description,
                skills: skills.into_iter().collect(),
                bundles: bundles.into_iter().collect(),
            }),
        ),
        RoleEdit::Remove { name } => Workspace::edit_role(&name, None),
    }
}

fn dispatch(action: Action) -> Result<()> {
    use Action::*;
    if !matches!(
        action,
        Init(_)
            | Plan(_)
            | List { .. }
            | Categories
            | Serve { .. }
            | Work { .. }
            | Rules {
                command: args::RulesCommand::Verify { .. }
            }
            | Hooks(_)
            | Tools
            | Flow { root: Some(_), .. }
            | Flow {
                command: args::Flow::Verify { .. } | args::Flow::Example,
                ..
            }
    ) {
        workspace::locate()?;
    }
    match action {
        Init(selection) => init::run(selection, false),
        Plan(selection) => init::run(selection, true),
        List { from } => init::list(&from),
        Categories => categories(),
        Tools => tools::show(),
        Hooks(args::Hooks::Print { client }) => hooks::print(&client),
        Hook { client } => runtime::hook(&client),
        Adapter { .. } => hooks::links(),
        Roles => runtime::roles(),
        Index => write_line(runtime::index(&Workspace::open()?)?).map_err(Into::into),
        #[cfg(all(feature = "orchestrator", target_os = "linux"))]
        Serve { config, dry_run } => crate::orchestrator::serve(config, dry_run),
        #[cfg(all(feature = "orchestrator", target_os = "linux"))]
        Work { config, command } => crate::orchestrator::work(config, command),
        #[cfg(not(all(feature = "orchestrator", target_os = "linux")))]
        Serve { .. } | Work { .. } => {
            anyhow::bail!("managed commands require a Linux build with --features orchestrator")
        }
        Prompt(input) => prompt::run(input),
        Rules { command } => crate::rules::run(command),
        Flow { root, command } => {
            if let Some(root) = root {
                std::env::set_current_dir(root).context("cannot open flow root")?;
            }
            crate::flow::run(command)
        }
        Role {
            edit: Some(edit), ..
        } => edit_role(edit),
        Role { name, edit: None } => runtime::role(&name.context("expected role name")?),
        Read { id, file } => {
            write_stdout(Workspace::open()?.read(&id, &file)?)?;
            Ok(())
        }
        Route { role } => {
            let ids = Workspace::open()?.members(&role)?;
            write_line(serde_json::json!({"role":role, "skills":ids, "suggested":[]}))?;
            Ok(())
        }
        Context { command } => context::run(command.unwrap_or(args::Context::Check)),
        Bundle { id } => runtime::bundle(&id),
        Bundles => {
            write_line(serde_json::to_string_pretty(
                &Workspace::open()?.definitions().bundles,
            )?)?;
            Ok(())
        }
        Why { id } => {
            let workspace = Workspace::open()?;
            let item = workspace
                .lock()?
                .items
                .get(&id)
                .context("skill not selected")?;
            write_line(serde_json::to_string_pretty(item)?)?;
            Ok(())
        }
        Onboard => {
            let project = sync::run(Mode::Frozen, None)?;
            if project.openctx {
                context::run(args::Context::Check)
                    .context("Skills restored. Resolve the openctx error and retry ryvz onboard")?;
            }
            write_line("Use ryvz index to explore the project and ryvz prompt to prepare a task.")?;
            Ok(())
        }
        Preview(args) => sync::run(Mode::Preview, args.previous).map(drop),
        Sync(args) => sync::run(Mode::Frozen, args.previous).map(drop),
        Doctor => sync::run(Mode::Doctor, None).map(drop),
        Lock => sync::run(Mode::Relock, None).map(drop),
    }
}

/// Run the CLI with process-style arguments, including the executable name.
/// Returns a status to the caller without exiting from the argument parser.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let parsed = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            let code = error.exit_code() as u8;
            let _ = error.print();
            return ExitCode::from(code);
        }
    };
    let Some(action) = parsed.action else {
        return match command().print_help() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    };
    match dispatch(action) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::Interrupted) =>
        {
            eprintln!("ryvz: interrupted");
            ExitCode::from(130)
        }
        Err(e) => {
            eprintln!("ryvz: {e:#}");
            ExitCode::FAILURE
        }
    }
}
