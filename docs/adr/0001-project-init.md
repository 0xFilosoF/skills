# 0001. Keep project setup small and reviewable

Accepted for the first ryvz prototype.

## Review

The original installer combined argument parsing, source resolution and file
changes in the setup path. An interactive confirmation there could expose a
different selection from the one ultimately installed. Remote lookups also
needed to handle Git repositories with a different object format, and the Rust
reader needed the same notice checks as the maintenance scripts.

## Decision

- Parse commands with Clap. Use cliclack only for interactive `init`. Keep
  scripts, help, previews and normal project commands free of terminal prompts.
- Collect roles, agents and optional extras in [the menu](../../src/init/wizard.rs).
  Feed that selection and explicit flags through [the same resolver](../../src/init/mod.rs).
  The menu never writes files.
- Resolve package bytes and ownership into a [plan](../../src/sync/mod.rs).
  Reject collisions before asking for confirmation. Decline by default.
  Recheck destinations and project files before replacing them. Stage on the
  project filesystem and install the lock last.
- Keep the pinned skill sources as Git submodules in the publisher. Fetch remote
  publishers and their requested sources in separate temporary repositories.
  Match each pinned object format, validate registered notice bytes, and reject
  drift when restoring a project lock.

## Evidence and limits

[Terminal tests](../../tests/terminal.py) drive a pseudo-terminal, compare flags
and menu output, cancel at several steps and modify files while confirmation
is open. [Project tests](../../tests/e2e.py) cover shared ownership, frozen
restore, source drift and Git object formats.

The menu adds a Rust dependency and assumes an interactive terminal. Explicit
flags are the fallback. Removing the menu leaves the same planning path usable.
Rollback covers ordinary failures. Power loss or a second writer may require
[manual recovery](../cli.md#review-an-update). Agent settings remain separate.
