//! Parse command arguments and dispatch to the project, publisher and host operations.

mod args;
mod tools;

#[cfg(all(feature = "orchestrator", target_os = "linux"))]
pub(crate) use args::WorkCommand;
pub(crate) use args::{Context, FileScope, Flow, Prompt, RulesCommand, Run, Selection};
use {
    crate::{
        config::Role,
        context, hooks, init, prompt, runtime,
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
            | Serve { .. }
            | Work { .. }
            | Rules {
                command: args::RulesCommand::Verify { .. }
            }
            | Hooks(args::Hooks::Print { .. })
            | Tools { .. }
            | Flow { root: Some(_), .. }
            | Flow {
                command: args::Flow::Verify { .. } | args::Flow::Example { .. },
                ..
            }
    ) {
        workspace::locate()?;
    }
    match action {
        Init(selection) => init::run(selection, false),
        Plan(selection) => init::run(selection, true),
        List { from, json } => init::list(&from, json),
        Tools { json } => tools::show(json),
        Hooks(args::Hooks::Print { client }) => hooks::print(&client),
        Hook { client } => runtime::hook(&client),
        Hooks(args::Hooks::Links { .. }) => hooks::links(),
        Index => write_line(runtime::index(&Workspace::open()?)?).map_err(Into::into),
        #[cfg(all(feature = "orchestrator", target_os = "linux"))]
        Serve { config, dry_run } => crate::orchestrator::serve(config, dry_run),
        #[cfg(all(feature = "orchestrator", target_os = "linux"))]
        Work { config, command } => crate::orchestrator::work(config, command),
        #[cfg(not(all(feature = "orchestrator", target_os = "linux")))]
        Serve { .. } | Work { .. } => {
            anyhow::bail!(
                "managed commands require a Linux build with --features orchestrator. Run ryvz tools for setup instructions"
            )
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
        Role {
            name: Some(name),
            edit: None,
        } => runtime::role(&name),
        Role {
            name: None,
            edit: None,
        } => runtime::roles(),
        Read { id, file } => {
            write_stdout(Workspace::open()?.read(&id, &file)?)?;
            Ok(())
        }
        Context { command } => context::run(command.unwrap_or(args::Context::Check)),
        Bundle { id: Some(id) } => runtime::bundle(&id),
        Bundle { id: None } => {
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
    let args: Vec<_> = args.into_iter().collect();
    let parsed = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) => {
            let replacement = match args.get(1).and_then(|arg| arg.to_str()) {
                Some("route") => Some("ryvz role NAME"),
                Some("categories") => Some("ryvz list --json and read the categories field"),
                Some("adapter") => Some("ryvz hooks links claude-code"),
                _ => None,
            };
            if let Some(command) = replacement {
                eprintln!("This command was removed in ryvz 0.2.0. Use {command}.");
                return ExitCode::from(2);
            }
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
