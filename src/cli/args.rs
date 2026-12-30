//! Command line contract. Only `init` can start a terminal dialog.

use {
    crate::config::valid,
    clap::{Args, Parser, Subcommand},
};

const CLIENTS: [&str; 5] = ["codex", "claude-code", "opencode", "pi", "antigravity"];

#[derive(Parser)]
#[command(
    version,
    about,
    after_help = "Start with `ryvz init`. Explore a project with `ryvz index`.\nTry a checked workflow with `ryvz flow example --export demo`.\nUse `ryvz tools` to see which capabilities this build includes."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub action: Option<Action>,
}

#[derive(Subcommand)]
pub(crate) enum Action {
    /// Set up a new project. With no selection flags, open a terminal menu.
    #[command(
        after_help = "Examples\n  ryvz init\n  ryvz init --bundles review\n  ryvz init --roles engineering,product --agents codex,pi\n  ryvz init --minimal --openctx"
    )]
    Init(Selection),
    /// Preview a new project without writing files.
    Plan(Selection),
    /// List roles, bundles, skills and supported agents.
    List {
        /// Use builtin, ./path, owner/repo or owner/repo@COMMIT.
        #[arg(long, default_value = "builtin")]
        from: String,
        /// Print publisher roles, bundles, categories and agent IDs as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Preview manifest edits or compare with a previous project commit.
    Preview(Previous),
    /// Apply reviewed changes and update the project lock.
    Lock,
    /// Restore the locked selection without updating the lock.
    Sync(Previous),
    /// Restore skills and check the existing openctx workspace when enabled.
    Onboard,
    /// Check the lock and skill contents without modifying the project.
    Doctor,
    /// Show the source and owners of a locked skill.
    Why { id: String },
    /// List available bundles or inspect one with its skill dependencies.
    #[command(alias = "bundles")]
    Bundle { id: Option<String> },
    /// Show active roles, selected bundles and individual skill choices.
    Index,
    /// Prepare a local Markdown prompt for an agent in this project. Never send or run it.
    #[command(
        after_help = "Example\n  ryvz prompt --role engineering --skills code-review --task \"Review the change\" --doc README.md"
    )]
    Prompt(Prompt),
    /// Run the optional Linux team supervisor in the foreground.
    #[command(hide = !super::tools::MANAGED)]
    Serve {
        #[arg(long, default_value = "/etc/ryvz/service.toml", value_name = "FILE")]
        config: std::path::PathBuf,
        /// Inspect the tracker and existing ownership once without writing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Submit a ticket or inspect and control the Linux team supervisor.
    #[command(hide = !super::tools::MANAGED)]
    Work {
        #[arg(
            long,
            global = true,
            default_value = "/etc/ryvz/service.toml",
            value_name = "FILE"
        )]
        config: std::path::PathBuf,
        #[command(subcommand)]
        command: WorkCommand,
    },
    /// Validate the locked project policy or explain one decision without accessing its target.
    Rules {
        #[command(subcommand)]
        command: RulesCommand,
    },
    /// Coordinate local tasks, verify shared inputs and route revisions.
    #[command(
        after_help = "Try a checked example with Node 24\n  ryvz flow example --export demo\n  cd demo\n  ryvz init --minimal --roles product,marketing,engineering\n  ryvz flow start tickets --plan faq.toml\n  ryvz flow run tickets --jobs 2 --checker node --checker-arg qa/refunds.mjs -- node work.mjs\n  ryvz flow report tickets\n\nUse one dispatcher per flow. A manual read does not reserve work."
    )]
    Flow {
        /// Explicit project that owns the shared state, including from another worktree.
        #[arg(long, global = true, value_name = "DIR")]
        root: Option<std::path::PathBuf>,
        #[command(subcommand)]
        command: Flow,
    },
    /// List active roles, inspect one or manage checkout-specific personal roles.
    #[command(alias = "roles", args_conflicts_with_subcommands = true)]
    Role {
        name: Option<String>,
        #[command(subcommand)]
        edit: Option<RoleEdit>,
    },
    /// Read a verified skill or one of its Markdown files.
    Read {
        id: String,
        #[arg(default_value = "SKILL.md")]
        file: String,
    },
    /// Show build capabilities, isolation prerequisites and optional tools.
    Tools {
        /// Print a machine-readable inventory without executing any tools.
        #[arg(long)]
        json: bool,
    },
    /// Query an existing workspace with openctx on PATH. See `ryvz tools`.
    Context {
        #[command(subcommand)]
        command: Option<Context>,
    },
    /// Respond to a host event on stdin with the active index.
    #[command(hide = true)]
    Hook {
        #[arg(value_parser = CLIENTS)]
        client: String,
    },
    /// Print a hook template or project link commands for review.
    #[command(subcommand)]
    Hooks(Hooks),
}

#[derive(Subcommand, serde::Serialize, serde::Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum WorkCommand {
    /// Create a ticket from a reviewed brief. Repeat the same ID to recover a submission.
    Submit {
        /// A local ticket key or a caller-generated Linear issue UUID.
        id: String,
        #[arg(long, value_parser = id)]
        route: String,
        #[arg(long)]
        owner: String,
        /// Private UTF-8 brief. The first line is the title.
        #[arg(long)]
        file: std::path::PathBuf,
    },
    /// List current owners, blocked issues, budgets and next actions.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one issue, including live steps and the current approval request.
    Show {
        issue: String,
        #[arg(long)]
        json: bool,
    },
    /// Read recent redacted events for one issue.
    Events {
        issue: String,
        #[arg(long)]
        follow: bool,
    },
    /// Stop work and preserve the reservation until explicit resume.
    Pause {
        issue: String,
        #[arg(long, default_value = "operator pause")]
        reason: String,
    },
    /// Clear a local pause. Tracker eligibility and remaining budgets still apply.
    Resume {
        issue: String,
        #[arg(long, default_value = "operator resume")]
        reason: String,
    },
    /// End this execution and release scopes after confirmed shutdown.
    Cancel {
        issue: String,
        #[arg(long, default_value = "operator cancellation")]
        reason: String,
    },
    /// Grant one pending operation for this issue and generation.
    Approve {
        issue: String,
        #[arg(long)]
        request: String,
    },
    /// Reject one pending operation without running it.
    Reject {
        issue: String,
        #[arg(long)]
        request: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum RulesCommand {
    /// Validate mandatory and optional project rules against the lock.
    Check,
    /// Check a pinned adapter and run synthetic isolation probes. No task is sent.
    Verify {
        #[arg(long, value_name = "FILE")]
        config: std::path::PathBuf,
        #[arg(long, value_parser = id, default_value = "team")]
        agent: String,
        #[arg(long, value_enum, default_value = "unattended")]
        mode: crate::agents::config::Mode,
    },
    /// Resolve a permission without opening or testing the target.
    Explain {
        #[arg(value_enum)]
        action: crate::rules::Action,
        target: String,
        #[arg(long, value_parser = id)]
        role: Option<String>,
        #[arg(long, value_parser = id)]
        task: Option<String>,
    },
}

#[derive(Subcommand)]
pub(crate) enum Flow {
    /// Print the checked plan. Use --export for its required qa/refunds.mjs and worker.
    Example {
        /// Create a new directory with the plan, Node worker and any required checker.
        #[arg(long, value_name = "NEW_DIR")]
        export: Option<std::path::PathBuf>,
        /// Select the original v1 plan and worker for compatibility.
        #[arg(long)]
        v1: bool,
    },
    /// Resolve a plan, its locked skills, owners and cases without starting a flow.
    Validate {
        #[arg(long)]
        plan: String,
        #[command(flatten)]
        routing: Routing,
    },
    /// Validate and start a named flow from a project-relative TOML plan.
    Start {
        #[arg(value_parser = id)]
        name: String,
        #[arg(long)]
        plan: String,
        #[command(flatten)]
        routing: Routing,
    },
    /// List current revisions, tasks ready to run and unresolved dependencies.
    Status {
        #[arg(value_parser = id)]
        name: String,
    },
    /// Show case evidence, holds and repair counts without candidate text (v2).
    Report {
        #[arg(value_parser = id)]
        name: String,
    },
    /// Grant one extra correction against the current repair hold (v2).
    Retry {
        #[arg(value_parser = id)]
        name: String,
        #[arg(value_parser = id)]
        task: String,
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        reason: String,
    },
    /// Require every task to be current and optionally match an earlier acceptance snapshot.
    Check {
        #[arg(value_parser = id)]
        name: String,
        /// Require a v2 flow started with exactly these reviewed plan bytes.
        #[arg(long, value_name = "FILE")]
        require_plan: Option<String>,
        /// Refuse a different revision even if all tasks are current again.
        #[arg(long)]
        expect: Option<String>,
        /// Export declared text to a new directory. Relative to the controlling project.
        #[arg(long, requires = "expect", value_name = "NEW_DIR")]
        export: Option<std::path::PathBuf>,
    },
    /// Compare local files with an acceptance receipt on stdin, even in a fresh checkout.
    Verify {
        /// Snapshot recorded by the trusted reviewer or build system.
        #[arg(long)]
        expect: String,
    },
    /// Read a task with its verified instructions and inputs. Does not reserve the task.
    Read {
        #[arg(value_parser = id)]
        name: String,
        #[arg(value_parser = id)]
        task: String,
    },
    /// Fetch a current result or shared input, or inspect the latest rejected draft.
    Get {
        #[arg(value_parser = id)]
        name: String,
        #[arg(value_parser = id)]
        key: String,
        #[arg(long)]
        draft: bool,
        /// Read only from this complete acceptance snapshot.
        #[arg(long, conflicts_with = "draft")]
        expect: Option<String>,
    },
    /// Replace a declared input with JSON from stdin if its revision still matches.
    Set {
        #[arg(value_parser = id)]
        name: String,
        #[arg(value_parser = id)]
        key: String,
        #[arg(long)]
        revision: u64,
    },
    /// Submit a JSON value or a request for corrections on stdin against one read.
    #[command(after_help = r#"Examples on stdin
  {"value":{"text":"Reviewed FAQ\n"}}
  {"return":{"faq":"Match the approved refund period."}}

Use the fields in the packet's artifacts and accept maps. A stale result is rejected."#)]
    Submit {
        #[arg(value_parser = id)]
        name: String,
        #[arg(value_parser = id)]
        task: String,
        #[arg(long)]
        receipt: String,
    },
    /// Run a trusted adapter for ready tasks. Pass the executable after --.
    Run(Run),
}

#[derive(Args)]
pub(crate) struct Routing {
    /// Trusted absolute host file for isolated drivers. Tracker access is unnecessary.
    #[arg(long, requires = "route", value_name = "FILE")]
    pub config: Option<std::path::PathBuf>,
    /// Reviewed host route.
    #[arg(long, requires = "config", value_parser = id)]
    pub route: Option<String>,
}

impl Routing {
    pub fn selection(self) -> Option<crate::agents::Selection> {
        self.config
            .zip(self.route)
            .map(|(config, route)| crate::agents::Selection { config, route })
    }
}

#[derive(Args)]
pub(crate) struct Run {
    #[command(flatten)]
    pub routing: Routing,
    #[arg(value_parser = id)]
    pub name: String,
    /// Maximum concurrent adapter processes.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=32))]
    pub jobs: u8,
    /// Maximum dispatches per task in this invocation, including revisions.
    #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(1..=32))]
    pub attempts: u8,
    /// Time limit in seconds for each invocation of the adapter.
    #[arg(long, default_value_t = 600, value_parser = clap::value_parser!(u32).range(1..=86400))]
    pub timeout: u32,
    /// Trusted test executable, required on every v2 run.
    #[arg(long, value_name = "PROGRAM")]
    pub checker: Option<std::path::PathBuf>,
    /// Literal argument to the checker. Repeat in order.
    #[arg(
        long,
        requires = "checker",
        value_name = "ARG",
        allow_hyphen_values = true
    )]
    pub checker_arg: Vec<String>,
    /// Run only ready checks and hand pending work back to manual authors.
    #[arg(long, requires = "checker", conflicts_with = "command")]
    pub checks_only: bool,
    /// Trusted program and fixed arguments. Reads one packet and writes one reply.
    #[arg(last = true, required_unless_present_any = ["checks_only","config"], conflicts_with = "config", num_args = 1..)]
    pub command: Vec<std::ffi::OsString>,
}

#[derive(Args)]
pub(crate) struct FileScope {
    /// Exact workspace-relative file. Repeatable.
    #[arg(long, value_name = "FILE")]
    pub path: Vec<String>,
    /// Fail unless the named openctx policy matches at least one path. Repeatable.
    #[arg(long, value_name = "ID", requires = "path")]
    pub expect_policy: Vec<String>,
}

#[derive(Args, Default)]
pub(crate) struct Selection {
    /// Use builtin, ./path, owner/repo or owner/repo@COMMIT.
    #[arg(long, default_value = "builtin")]
    pub from: String,
    /// Choose roles by ID, separated by commas.
    #[arg(long, value_delimiter = ',', value_parser = id)]
    pub roles: Vec<String>,
    /// Select named skill groups, with or without roles. See `ryvz bundle`.
    #[arg(long, value_delimiter = ',', value_parser = id)]
    pub bundles: Vec<String>,
    /// Include individual skills, separated by commas.
    #[arg(long, value_delimiter = ',', value_parser = id)]
    pub skills: Vec<String>,
    /// Record agent IDs, separated by commas. Defaults to codex.
    #[arg(long, value_delimiter = ',', value_parser = id)]
    pub agents: Vec<String>,
    /// Check an existing workspace on onboarding. Requires openctx on PATH.
    #[arg(long)]
    pub openctx: bool,
    /// Install only the entry skill. Other skills stay in the binary (all roles by default).
    #[arg(long)]
    pub minimal: bool,
}

#[derive(Args)]
pub(crate) struct Prompt {
    /// Desired result and constraints. Use --task-file - for private text.
    #[arg(
        long,
        required_unless_present = "task_file",
        conflicts_with = "task_file"
    )]
    pub task: Option<String>,
    /// Read up to 64 KiB of task text from stdin.
    #[arg(long, value_parser = ["-"])]
    pub task_file: Option<String>,
    /// Focus on a team or personal role. Otherwise let the receiving agent choose.
    #[arg(long, value_parser = id)]
    pub role: Option<String>,
    /// Include these project bundles and their prerequisites.
    #[arg(long, value_delimiter = ',', value_parser = id)]
    pub bundles: Vec<String>,
    /// Narrow to these skill IDs and their prerequisites.
    #[arg(long, value_delimiter = ',', value_parser = personal_id)]
    pub skills: Vec<String>,
    /// Reference an existing project Markdown file without copying its contents. Repeatable.
    #[arg(long, value_name = "FILE")]
    pub doc: Vec<String>,
    #[command(flatten)]
    pub scope: FileScope,
}

#[derive(Args)]
pub(crate) struct Previous {
    /// Use the full previous project commit ID to identify retired skills.
    #[arg(long, value_name = "COMMIT")]
    pub previous: Option<String>,
}

#[derive(Subcommand)]
pub(crate) enum RoleEdit {
    /// Refer to team skills or existing user:ID and local:ID skills.
    Add {
        name: String,
        #[arg(long)]
        description: String,
        #[arg(long, value_delimiter = ',', value_parser = personal_id)]
        skills: Vec<String>,
        #[arg(long, value_delimiter = ',', value_parser = id)]
        bundles: Vec<String>,
    },
    /// Remove a personal role without deleting skills.
    Remove { name: String },
}

#[derive(Subcommand)]
pub(crate) enum Hooks {
    /// Print optional project link commands for Claude Code.
    Links {
        #[arg(value_parser = ["claude-code"])]
        client: String,
    },
    /// Write a template to stdout without changing client settings.
    Print {
        #[arg(value_parser = CLIENTS)]
        client: String,
    },
}

#[derive(Subcommand)]
pub(crate) enum Context {
    /// Check the workspace in strict mode.
    Check,
    /// Search for a term with explanations.
    Search { term: String },
    /// Read one record by its qualified ID.
    Get { id: String },
    /// Fetch evidence for a task or exact workspace-relative files with openctx 0.3.
    #[command(group(clap::ArgGroup::new("scope").args(["task", "task_file", "path"]).multiple(true).required(true)))]
    Pack {
        /// Describe the task. Use --task-file - for private text on stdin.
        #[arg(long, conflicts_with = "task_file")]
        task: Option<String>,
        /// Read the task from stdin only.
        #[arg(long, value_parser = ["-"])]
        task_file: Option<String>,
        #[command(flatten)]
        scope: FileScope,
        /// Boost evidence relevant to this role.
        #[arg(long)]
        role: Option<String>,
        /// Require a qualified record and its prerequisites. Repeatable.
        #[arg(long, value_name = "ID")]
        require: Vec<String>,
        /// Include matched paths and the origins of requirements.
        #[arg(long)]
        explain: bool,
        /// Return the original openctx Markdown or JSON packet.
        #[arg(long, value_parser = ["md", "json"], default_value = "md")]
        format: String,
    },
}

fn id(value: &str) -> Result<String, String> {
    let value = value.trim();
    if valid(value) {
        Ok(value.to_string())
    } else {
        Err(format!("invalid ID {value:?}"))
    }
}

fn personal_id(value: &str) -> Result<String, String> {
    let value = value.trim();
    match value.split_once(':') {
        Some(("user" | "local", key)) if valid(key) => Ok(value.to_string()),
        _ => id(value),
    }
}

#[cfg(test)]
mod tests {
    use {super::*, clap::CommandFactory};

    #[test]
    fn public_help_tracks_the_installed_profile() {
        fn inspect(command: &clap::Command, path: Vec<String>, leaves: &mut Vec<String>) {
            let mut args = path.clone();
            args.push("--help".into());
            let err = Cli::try_parse_from(&args).err().expect("expected help");
            assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp, "{path:?}");
            assert!(err.to_string().contains("Usage: ryvz"));
            let mut child = false;
            for sub in command.get_subcommands().filter(|cmd| !cmd.is_hide_set()) {
                child = true;
                let mut next = path.clone();
                next.push(sub.get_name().into());
                inspect(sub, next, leaves);
            }
            if !child {
                leaves.push(path[1..].join(" "));
            }
        }
        let cli = Cli::command();
        let mut leaves = Vec::new();
        inspect(&cli, vec!["ryvz".into()], &mut leaves);
        for entry in [
            "flow report",
            "flow retry",
            "list",
            "role add",
            "hooks links",
            "tools",
        ] {
            assert!(leaves.iter().any(|name| name == entry), "{entry}");
        }
        for entry in ["serve", "work list", "work approve", "work reject"] {
            assert_eq!(
                leaves.iter().any(|name| name == entry),
                crate::cli::tools::MANAGED,
                "{entry}"
            );
        }
        for removed in ["categories", "route", "roles", "bundles", "adapter", "hook"] {
            assert!(
                !cli.get_subcommands()
                    .any(|sub| sub.get_name() == removed && !sub.is_hide_set())
            );
        }
    }

    #[test]
    fn command_contract() {
        Cli::command().debug_assert();
        for args in [
            vec!["ryvz", "role"],
            vec!["ryvz", "bundle"],
            vec!["ryvz", "role", "engineering"],
            vec!["ryvz", "role", "remove", "mine"],
            vec![
                "ryvz",
                "init",
                "--agents",
                "codex, pi",
                "--roles",
                "product",
            ],
        ] {
            assert!(Cli::try_parse_from(&args).is_ok(), "{args:?}");
        }
        for args in [
            vec!["ryvz", "prompt"],
            vec!["ryvz", "prompt", "--task-file", "notes.md"],
            vec!["ryvz", "prompt", "--task", "a", "--task-file", "-"],
            vec!["ryvz", "prompt", "--task", "a", "--expect-policy", "b"],
            vec!["ryvz", "route", "--role", "engineering"],
            vec!["ryvz", "categories"],
            vec!["ryvz", "adapter", "claude-code"],
            vec!["ryvz", "init", "--skills", "user:private"],
            vec!["ryvz", "plan", "--roles", "engineering,"],
            vec!["ryvz", "list", "--minimal"],
            vec!["ryvz", "context", "pack"],
            vec!["ryvz", "context", "pack", "--task-file", "local.md"],
            vec!["ryvz", "context", "pack", "--task", "a", "--task-file", "-"],
            vec![
                "ryvz",
                "context",
                "pack",
                "--task",
                "a",
                "--expect-policy",
                "b",
            ],
            vec!["ryvz", "context", "pack", "--path", "a", "--allow-drafts"],
            vec!["ryvz", "context", "pack", "--path", "a", "--bundle", "b"],
        ] {
            assert!(Cli::try_parse_from(&args).is_err(), "{args:?}");
        }
    }
}
