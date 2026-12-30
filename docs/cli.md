# CLI reference

Run `ryvz --help` or `ryvz <command> --help` for flags. Project commands
search upwards until they find either project file or reach a Git boundary.
An incomplete pair stops the search. `init` and `plan` target the current
directory. Start them in an application with no existing ryvz project files.

## Start a project

Follow the [build instructions](../README.md#ryvz-cli) first.
`RYVZ_PREFIX` defaults to `~/.local`. With initialized submodules, you can
also run `cargo install --locked --path .` from the skills repository.

### Upgrade from 0.1 or a release candidate

| Previous call | Current call |
| --- | --- |
| `roles` or `bundles` | `role` or `bundle`. The plural forms remain aliases. |
| `categories` | Read `.categories` in `list --json`. Use `list --from . --json` for a local publisher. |
| `route --role NAME` | Read `.skills[].id` in `role NAME`. The empty suggestions field was removed. |
| `adapter claude-code` | `hooks links claude-code` |
| `flow example` with a v1 worker | `flow example --v1` |

Installed clients still call `hook CLIENT` on stdin. The event handler is
hidden from the interactive command list. No hook reinstall is required.

### Select a project

```sh
ryvz list
ryvz plan --roles engineering --bundles onboarding --agents codex,pi
ryvz init --roles engineering --bundles onboarding --agents codex,pi
ryvz doctor
```

Run `ryvz init` alone for the terminal menu. Keep the defaults with Enter,
move with ↑ and ↓ and toggle with Space. Select roles and agents, then extras.
Choose **Pick individual skills** for an additional list. The review shows
the destination and separates files on disk from skills available on demand.
Press **y** to confirm. Enter at confirmation declines. Esc or Ctrl+C cancels.

The menu requires a terminal on stdin and stderr and a terminal type other
than `dumb`. `--from` alone still permits the menu. Any selection flag skips
it. Pass a selection to `plan` and to scripts. `--agents` by itself needs a
selection too. Comma-separated lists are accepted for all four ID flags.

| Flag | Effect |
| --- | --- |
| `--roles engineering,product` | Copy these role definitions into the application. The menu preselects engineering. |
| `--agents codex,pi` | Record the intended clients. The default is codex. |
| `--bundles review,onboarding` | Select these groups with or without a role. See [bundles](#bundles). |
| `--skills ponytail` | Include extra individual skills. The entry skill is always included. |
| `--minimal` | Write just the entry skill. With no role, bundle or individual selection, include all built-in roles on demand. |
| `--openctx` | Include context-terms and the context role when defined. Enable a strict workspace check during onboarding. |
| `--from SOURCE` | Choose the publisher. The default is `builtin`. |

Run `ryvz list --from ../skills` to inspect an initialized local publisher.
`--from owner/repo` resolves the default branch once and records the full
commit. `--from owner/repo@COMMIT` accepts an exact 40- or 64-digit hexadecimal
commit ID. Review the publisher before using it. Resolving a remote source can
contact GitHub even during a preview. Minimal mode requires `builtin`.

`ryvz init` writes [a project manifest](../examples/team.toml), a project lock
and a single `.agents/skills/` tree. Commit `ryvz.toml` and `ryvz.lock` together.
Keep the same build available when using the built-in skills. Git publishers
need network access to restore missing packages. A relative local source path
is resolved from the project directory and can change over time.

## Bundles

The [source manifest](../ryvz.toml) defines groups in `[bundles.<id>]`.
Select one with `ryvz init --bundles review`. To do this in the menu, clear
the default role with Space, confirm your agents and select **Bundle · review**.
The [bundles example](../examples/bundles.toml) shows a project with two groups.

| Selection | What stays installed besides the entry skill |
| --- | --- |
| `--bundles review` | `code-review` and `grilling` |
| `--roles engineering` | The `review` bundle plus `grill-me` and `evidence-driven-engineering` |
| `--roles engineering --bundles onboarding` | The above plus `context-terms`. Both selections own `code-review`. |
| `--bundles market-research` | `last30days`, `competitor-analysis`, `competitor-profiling` and `market-sizing` |
| `--roles product,marketing` | 23 Product and 13 Marketing skills, including `last30days` |
| `--roles agents-workflow,guided-implementation` | All five Superpowers workflows including the `delivery` bundle |
| `--bundles publishing` | `content-strategy`, `copywriting`, `social` and `writing-clearly-and-concisely` |

The team manifest snapshots the groups and their members. The project lock
records resolved skills, checksums and owners. Bundles share the same source
revision. A bundle carries no execution order or instructions for the agent.
Selecting `onboarding` alone leaves the openctx integration disabled.

## Inspect and restore

| Command | Result |
| --- | --- |
| `ryvz list` | Publisher roles, bundles, grouped skills and agent IDs |
| `ryvz list --json` | Publisher JSON with `roles`, `bundles`, `categories` and `agents`. Use `--from .` inside a publisher. |
| `ryvz index` | Active role summaries plus explicitly selected bundles and individual skills with prerequisites |
| `ryvz prompt --task "…"` | Local Markdown handoff for a session in this locked project |
| `ryvz role` | Active team and personal role summaries |
| `ryvz role engineering` | JSON with referenced bundles, resolved skills, descriptions and requirements |
| `ryvz bundle` | Named groups and direct members in the current manifest, or the built-in groups outside a project |
| `ryvz bundle review` | Roles using this group and verified skill descriptions, including dependencies |
| `ryvz tools [--json]` | Show the build profile, host prerequisites and optional tools without executing or installing anything |
| `ryvz why grilling` | A locked item's upstream, digests and owners |
| `ryvz read code-review [FILE.md]` | Verified Markdown, defaulting to `SKILL.md` |
| `ryvz doctor` | Verify the manifest, lock, installed trees and embedded on-demand entries without writing |
| `ryvz sync` | Restore missing packages using the current lock |
| `ryvz onboard` | Run a frozen sync and then the configured openctx check |

A complete locked installation can be checked offline. Digests cover paths
and bytes. They omit timestamps, empty directories, executable bits and model
state. Clients reading files directly can bypass CLI verification. For
instructions that need scripts on disk, use a full installation. This
includes the workspace helpers in `subagent-driven-development`. Selecting
the skill also installs `using-git-worktrees` and `finishing-a-development-branch`.

## Prepare a prompt

Start with the [brief example](../examples/README.md#turn-a-brief-into-a-prompt).
The CLI checks the project manifest and lock, then writes a Markdown prompt
to stdout. It calls no model and saves no task history. The receiving agent
needs the same checkout and a compatible build. With only a task, the prompt
includes the team's index so the agent can choose by intent in any language.

```sh
ryvz index
ryvz prompt --task "Which pricing assumptions should we test first?" --doc docs/brief.md
printf '%s\n' "Compare two paid tiers. Preserve the Free tier." |
  ryvz prompt --task-file - --role product --skills pricing --doc docs/brief.md
```

| Input | Effect |
| --- | --- |
| `--task TEXT` or `--task-file -` | Supply one nonempty task up to 64 KiB. Use stdin to keep text out of the argument list. The prompt itself contains the task. |
| `--role ID` | Focus on a team role or explicitly select a personal one. The default prompt omits personal profiles. |
| `--skills ID,ID` | Verify each selected procedure and its prerequisites. With a role, all must belong to it. The prompt points to `ryvz read` for the full text. |
| `--bundles ID,ID` | Add all members to the skill selection before expanding prerequisites. The same role restriction applies. |
| `--doc FILE` | Reference an existing project-relative Markdown file. Paths are relative to the project root even from a subdirectory. Symlinks and parent traversal are refused. The CLI leaves the document in place. |
| `--path FILE` | Name an affected file. With openctx enabled, include a packet for the supplied paths. Task text stays out of that lookup. |
| `--expect-policy ID` | Require an enabled workspace and matching path policy. A failed lookup produces no prompt. |

Repeat document, path and policy flags as needed. Check recipient access
before sharing. The prompt can contain private text, procedure descriptions
and complete evidence. An index is for discovery. The host still needs to
read the relevant skills and documents and test its result. For a tailored
prompt, ask the `ryvz` entry skill to interpret the brief, choose a role,
add acceptance checks and return only the prompt.

## Keep a shared task current

Use the [flow guide](flow.md) for a runnable example, a plan reference,
adapter replies and file verification. `ryvz flow example` prints a starter
plan. `flow start` takes a private copy. `flow read` and `flow submit` let
separate clients work from one project. `flow run` schedules an explicitly
supplied adapter. `flow set` changes a decision by revision. `flow status`
explains what needs to run again.

Use `flow check` in the controlling project to obtain a receipt for current
work. Pin the reviewed snapshot to get or export results. `flow verify`
checks delivered files against that ID from the current directory or
an explicit `--root`. It never searches parent directories for a project.
Setting `RYVZ_FLOW` to a valid flow ID adds a status command hint to an
existing hook. It grants no permissions and performs no flow operations.

### Checked plans

`ryvz flow example` prints a v2 plan that watches `qa/refunds.mjs`.
Use `ryvz flow example --export demo` to create a new directory containing
the plan, worker and required checker. See the [complete run](flow.md#try-it-in-a-minute).
Use `--v1` for the original plan. Existing v1 state and receipts remain
valid. Keep `ryvz.toml` at schema 2 if you need only checked plans.

| Command after `ryvz` | Purpose |
| --- | --- |
| `flow validate --plan FILE` | Resolve the graph, owners, skills, evidence and cases before creating state. |
| `flow run NAME --checker PROGRAM --checker-arg ARG -- WORKER` | Require an explicit checker for each v2 invocation. Repeat the argument option in order. |
| `flow run NAME --checks-only --checker PROGRAM` | Run ready checks for manual authors. Success can mean that an author must act next. |
| `flow report NAME` | Read current and previous evidence, holds, returns and revision counters. |
| `flow retry NAME TASK --revision N --reason TEXT` | Authorize one extra repair for a current hold. |
| `flow check NAME --require-plan FILE --expect ID --export DIR` | Require exact reviewed v2 plan bytes and a separately pinned snapshot. |

### Optional Linux team mode

See the [host setup and operator commands](native-orchestration.md).
`rules check` and `rules explain fs.read PATH` work in locked projects on
all platforms. Schema 3 enables extra project rules and role driver IDs.
The CLI never upgrades your manifest automatically.

Use `flow validate --plan FILE --config /absolute/host.toml --route ID`
to inspect the selected drivers. Supply the same pair on `flow start`
to bind the route before the first read, or bind it on the first configured
`flow run`. Repeat the pair on every run in place of `-- WORKER`.
The configured `project.knowledge_root` takes precedence over
`RYVZ_OPENCTX_ROOT` when resolving Flow evidence. A v2 run still needs
the checker. A schema 3 dispatcher requires isolation. A schema 2 explicit
command runs with the operator's permissions. Do not pass an untrusted
executable to it.

`serve` and `work` appear in the team build's help. On Linux x86-64 or
arm64 run `./install.sh ryvz --features orchestrator` from the checkout.
Plain `./install.sh ryvz` and `./install.sh all` install the local profile.
The `orchestrator` field in `ryvz tools --json` describes the installed
binary. Executable discovery alone cannot verify user namespaces or seccomp.
Use `rules verify` for a live isolation check.
No service starts during project setup, prompt preparation or local dispatch.
Use `serve --dry-run --config FILE` to preview intake. Use `work list --json`
or `work show ISSUE --json` to inspect a running service.
Use `work submit ID --route ROUTE --owner TEAM --file BRIEF` on the trusted
host to create a reviewed file ticket, or a Linear ticket when writes are
enabled. This operator command also works before service startup. See
[delivery modes and the board contract](delivery.md) for the separate
launch, review and merge decisions.

## Review an update

Maintainers edit `ryvz.toml`. Role and bundle definitions are a project
snapshot. Copy any new definitions or dependencies you want from the approved
publisher. A bundle declaration alone installs nothing. Use `project.bundles`
to keep a bundle independent of a role. A dependency can have several owners.

```sh
ryvz preview
ryvz lock
git diff -- ryvz.toml ryvz.lock
ryvz doctor
```

`preview` shows changes without writing, including changes to on-demand
skills that have no project directory. `lock` applies the reviewed selection
and replaces the lock last. A clean package can be removed when its last owner
goes away. `sync` keeps the lock frozen.

Before pulling a team update, save the previous **application** commit.
This matters when old files will lose their owner or change their digest.

```sh
previous=$(git rev-parse HEAD)
git pull --ff-only
ryvz preview --previous "$previous"
ryvz sync --previous "$previous"
ryvz doctor
```

With `--previous`, both commands compare the old pair in Git with the current
frozen selection. Plain `sync` cannot infer ownership after an entry has gone.
Preserve locally edited or unmanaged directories outside the managed path,
inspect them and retry. Keep the old lock available for comparison.

An apply uses `.ryvz-applying` as a guard and `.ryvz-stage-*` for new files and
backups. It rechecks the affected paths and attempts rollback on write errors.
After an interruption, stop other writers, preserve the stage and backups,
and compare the manifest, lock and affected skills against a known good copy.
Restore a consistent pair and any local edits before removing a stale guard.
Run `ryvz doctor` before resuming. Multi-directory changes have no automatic
crash recovery.

## Personal roles

In a locked project with code-review, try a private role using a team skill.

```sh
ryvz role add my-review --description "Review changes before I send them." --skills code-review
ryvz role my-review
ryvz role remove my-review
```

`--bundles` accepts project bundles. For an existing private skill use
`user:rust-style` under `~/.agents/skills/` or `local:company-style` under the
project's `.agents/skills/`. Supply a matching `name` and a nonempty
`description` in `SKILL.md`. A personal skill cannot shadow a locked ID.
See the [example profile](../examples/personal.toml).

Roles live in `$XDG_CONFIG_HOME/ryvz/projects/<path-sha256>/ryvz.toml`, with
`~/.config` as the default configuration root. The key hashes the canonical
checkout path. Adding or removing a role leaves project files and skill
contents untouched. Recheck mutable personal references after a team update.

## Optional integrations

Run `./install.sh` commands from the publisher checkout. All client setup
requires a separate action. `ryvz hooks print codex` shows a template.
`./install.sh hooks codex` installs it for the user. Review the result and
approve it in the client. A changed JSON file gets a backup before the merge.
A differing TypeScript adapter needs a manual merge.

| Client ID | Adapter or discovery |
| --- | --- |
| `codex` | `$CODEX_HOME/hooks.json`, default `~/.codex/hooks.json` |
| `claude-code` | `$CLAUDE_CONFIG_DIR/settings.json`, default `~/.claude/settings.json`. `ryvz hooks links claude-code` prints optional shell commands for project links. |
| `opencode` | `$XDG_CONFIG_HOME/opencode/plugins/ryvz-on-demand/index.ts` |
| `pi` | `$PI_CODING_AGENT_DIR/extensions/ryvz.ts`, default `~/.pi/agent/extensions/ryvz.ts` |
| `antigravity` | [Plugin](../hooks/antigravity/) installed through `agy` |
| `cursor`, `gemini-cli`, `github-copilot` | Check shared directory discovery in the installed client. No ryvz hook installer. |

`ryvz hook CLIENT` consumes a host event on stdin and returns JSON. It selects
no skills based on prompt text. A valid `UserPromptSubmit` gets a short list
of roles, explicitly selected project bundles and individual skills. Over
2,048 bytes, it points the host to `ryvz index`. Malformed or oversized
input returns `{}`. Use the [manual checks](../examples/model-checks.md)
to test actual host behavior.

### Tool installation

Run `ryvz tools` anywhere. It checks for openctx and RTK on PATH without
running either executable. If a tool is already available, check its version
with `openctx --version` or `rtk --version` before using it.

The optional `./install.sh` commands fetch the exact commit from the
[repository lock](../ryvz.lock) into a temporary directory, verify the
registered notices and run `cargo install --locked`. The checkout is removed
after the build. Use a separate `RYVZ_PREFIX` to keep an existing build.
These binaries have their own updates and stay outside application locks.
Agents can report missing tools. Installation and hook changes require an
explicit request.

### openctx

Install [openctx 0.3.0](https://github.com/0xFilosoF/openctx/releases/tag/v0.3.0)
with `./install.sh openctx`. Check `openctx --version` on PATH. Enable `--openctx`
at project creation or review a `project.openctx` change with `preview` and
`lock`. Choosing only the context role makes the instructions available.
ryvz stages the configured Markdown roots privately before querying
OpenCtx. Protected names and hidden entries are excluded. Links, special
files or suspected credentials stop the handoff. Non-Markdown files are
represented by empty placeholders for link checks. Keep reviewed bundles
small and dedicated to knowledge.

Use an existing authorized workspace containing `.openctx/config.toml`
or legacy `openctx.toml`. Keep the configured bundle roots. ryvz neither
initializes a workspace nor moves existing records. It checks the project
root unless `RYVZ_OPENCTX_ROOT` specifies another absolute directory.
Missing or conflicting configurations stop the lookup. It never searches
parent directories for another workspace.
See the [complete example](../examples/README.md#look-up-a-product-metric).

`ryvz init --bundles review --openctx` includes `context-terms` alongside
`code-review` and `grilling`. Reviews and interviews consult existing
records when a decision depends on a domain rule. These lookups leave the
workspace unchanged. Without an openctx workspace, use the review bundle
on its own with the project's existing documentation. Product, marketing
and engineering skills can consult the existing project knowledge base if
openctx is absent. Enabling `--openctx` still requires a successful workspace
check during `ryvz onboard`.

```sh
export RYVZ_OPENCTX_ROOT="$HOME/work/skills/examples/openctx"
ryvz context check
ryvz context search "active user"
ryvz context get local:terms/active-user
ryvz context pack --path src/metrics/daily.mjs --role reviewer \
  --expect-policy daily-metric --format json --explain
```

`ryvz context` runs the strict check too. An onboarding check failure leaves
successfully restored skills in place. Correct access or configuration and
retry. The lock contains no workspace documents or access credentials.

Use `pack` for file rules. Supply a task with `--task` or `--task-file -`,
exact workspace-relative files with `--path`, or both. `--role` is an
openctx ranking hint. It does not choose a ryvz role. `--require` asks for a
specific record. `--expect-policy` checks that the policy actually matches.
Each assertion needs at least one match among all paths, so check new
destinations separately after a move. `--explain` includes the matching paths
and required IDs. The default output is Markdown.

Review the packet's outcome, scope, trust, warnings and omissions. A new
workspace may contain only Git drafts. An empty lookup supplies no decision.
Use the owner's review process for missing evidence. A successful strict
check does not guarantee delivery for a particular path or correct behavior
in an application.

### Standalone skills and tools

`RYVZ_PREFIX` defaults to `~/.local` and `RYVZ_USER_SKILLS` to `~/.agents/skills`.
Use absolute paths. `./install.sh skill ID` installs the requested package
and its transitive `[requires]` dependencies with their notices. For example,
`./install.sh skill grill-me` also installs `grilling`. The command checks
all destinations for conflicts before replacing any skills. It installs
no executables.
`./install.sh all` installs every entry from `[skills]` plus `ryvz`, `openctx`,
full `rtk` and the `last30days` launcher in `$RYVZ_PREFIX/bin/`. It requires
Bash, Git, Python 3.12+ for the launcher, Rust 1.94+, Cargo and a native
linker. Cargo downloads each build's locked dependencies. The pinned RTK
lockfile uses yanked versions of `serde`, `serde_core` and `serde_derive`
1.0.229. Cargo warns about these during installation.

The installer records skill ownership in `$RYVZ_PREFIX/share/ryvz/receipts/`.
It checks for unmanaged or edited skills, launcher conflicts and changed
notices before starting the builds. If a build fails, earlier Cargo installs
remain in the prefix. Skills and the launcher are applied after all builds
succeed. Failed skill replacements attempt to restore prior skills and receipts.
Run `./install.sh all` again after fixing the error. Hooks and agent settings
require separate commands.

- `./install.sh last30days` installs just that skill and its launcher.
  Review the helper and run `last30days --preflight` before enabling external
  providers. A team installation of the skill creates no global launcher.
- RTK filters command output independently of ryvz.
  `./install.sh rtk-core` builds the core. `./install.sh rtk` includes the engine.
  Inspect `./install.sh rtk-hooks codex` before opting into `--apply`. For
  OpenCode the pinned RTK also configures Claude Code. Applying that combination
  requires `./install.sh rtk-hooks opencode+claude --apply`.

## Exit status

Success and declining final confirmation return 0. A requested correction
is a valid submission. A stale submission prints `{"status":"stale"}` and
returns 1. An incomplete flow fails `flow check`. Operational errors return
1, argument parsing errors return 2, and interrupting the terminal dialog with
Esc or Ctrl+C returns 130. Use `plan` in scripts when the only desired result
is a preview.
