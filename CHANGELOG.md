# ryvz changelog

## [Unreleased]

## [0.2.0] - 2026-12-31

Run a repeatable process across project roles, check each deliverable and
return a failed check to its owner. Start locally with
`ryvz flow example --export demo`. Teams can keep their board as the
interface and opt into the Linux service for ticket delivery.

### Added

- Try [Flow plan v2](docs/flow.md#require-independent-checks) with a host-selected
  checker, named cases, direct corrections and mandatory final review. Validate
  plans without starting work, inspect redacted evidence with `flow report`,
  resolve decision holds, grant one audited repair and pin a reviewed plan for CI.
- Use optional application schema 3 for project rules and role preferences.
  Inspect decisions with `rules check` and `rules explain`. Verify and run
  [isolated Flow JSON adapters](docs/native-orchestration.md) on Linux.
- Build the optional `orchestrator` feature for the experimental single-host
  queue. Preview a file or Linear tracker, reserve write scopes,
  control launches with `work` and prepare a local commit for human review.
  Existing configurations stay local with read-only intake.
- Submit a reviewed brief with `work submit`. Opt in to [GitHub delivery](docs/delivery.md)
  for checked routes. Track one pull request through CI, developer revisions
  and manual or policy-controlled merge. Enable Linear writes independently
  for ticket creation, progress and closure.
- Replay a disposable [OpenBoard queue](docs/native-orchestration.md#replay-a-local-openboard-queue)
  offline or [check internal guides](examples/flow/wiki/README.md) against
  OpenCtx grants and project wording. Both integrations are optional examples.
- [Coordinate a change](docs/flow.md) with `ryvz flow`. Read verified
  instructions, update decisions by revision, reject superseded answers
  and return corrections to their owners. A trusted local adapter can run
  independent work in parallel and resume an interrupted task.
- Require explicit acceptance fields, export reviewed files and verify
  their exact bytes in another checkout. Try the checked FAQ or the
  [combined delivery trial](docs/flow-trial.md).
- Select bundles with `ryvz prompt --bundles`. Set `RYVZ_FLOW` to suggest
  a flow status command in an existing hook. The hook sees no task values.
- [Replay a team launch](docs/team-trial.md) with parallel authors, a contract
  change, rejected drafts and an optional Rift integration check.
- Compare plain skill links and ryvz in a [PDF delivery trial](docs/pdf-trial.md).
  Reproduce an incorrect quota refusal and its repair offline. Live model runs are optional.

### CLI changes

- Inspect the build and host tools with `ryvz tools --json`. To include
  `serve` and `work`, use `./install.sh ryvz --features orchestrator` on
  Linux x86-64 or arm64. Project setup starts no background service.
- `ryvz role` and `ryvz bundle` list available entries when called without
  an ID. The plural spellings are aliases. Use `ryvz index` for the active
  selection and `ryvz list --json` for the publisher catalog.
- Replace `categories` with the `categories` field of `list --json`, adding
  `--from .` for a local publisher. Replace `adapter claude-code` with
  `hooks links claude-code` and `route --role NAME` with `role NAME`.
- `flow example` now prints a v2 plan. Use `--export NEW_DIR` to include
  the worker and test sources, or `--v1` for the original starter.

### Compatibility

Keep v1 flows in place. Start a new named flow for v2. Both application
schemas enforce protected input names, single-link regular files and
sensitive output checks. Review the [trust boundaries](docs/adr/0005-checked-flows.md)
before upgrading. The entry skill changed. Check `ryvz preview` before a
maintainer updates the project lock and shares the matching build.
Stop the team service and back up its private state before upgrading.
The first writable start migrates its queue from schema 1 to 2.

## [0.1.1] - 2026-12-29

### Added

- Find active roles, bundles and individual skills with `ryvz index`. Prepare
  a local prompt from a task, role and project documents with `ryvz prompt`.
  The entry skill can choose procedures and write a prompt from a brief.
- Use optional openctx 0.3.0 with either workspace layout. Check evidence
  with `ryvz context pack` or require a path policy for a prompt.

### Changed

- Updated skills distinguish Git drafts from reviewed decisions. Onboarding
  now distinguishes skill restoration from a failed workspace check.
- Preview changes to on-demand skills before updating the project lock.
- Managed last30days installs omit upstream development scripts.

### Upgrading

The project manifest and lock formats are unchanged. Built-in skill contents
have changed. Maintainers should run `ryvz preview`, review the changes,
then run `ryvz lock` and share the matching build and lock with teammates.
Projects using openctx can upgrade the separate tool with `./install.sh openctx`.

## [0.1.0] - 2026-12-26

This first release includes 49 skills across five categories. Install individual
skills with `npx skills add 0xFilosoF/skills`. The experimental `ryvz` CLI
requires Rust 1.94 or newer to build.

### Skills

- Explore 23 Product and 13 Marketing skills. Use `discovery` to prepare
  customer interviews or `market-research` to compare competitors, estimate
  market size and research recent discussions with `last30days`.
- Use `writing-clearly-and-concisely` alone or in the `publishing` bundle
  to draft articles, edit announcements and simplify documentation.
- Use `evidence-driven-engineering` to trace a request from discovery to
  verification. Five Superpowers workflows cover worktrees, parallel tasks,
  delegated implementation, verification and branch completion.
- Look up agreed definitions and decisions in openctx or the existing project
  knowledge base. Code reviews and design interviews work without setting up
  a glossary. Product and Marketing reuse the same records.

### CLI and installation

- Preview a selection with `ryvz plan` or use the interactive `ryvz init`
  menu to choose from eight roles, six bundles and eight agent integrations.
- Commit `ryvz.toml` and `ryvz.lock` together. Restore locked skills with
  `ryvz onboard`, inspect ownership with `ryvz why` and verify with `ryvz doctor`.
- Install a skill and its dependencies with `./install.sh skill ID`.
  `./install.sh all` installs the collection, builds `ryvz`, `openctx` and
  full `rtk`, and adds the `last30days` launcher.
- Seven Git submodules pin the external sources. Installation verifies
  upstream notices and checks for unmanaged files or local edits before
  replacing skills.
