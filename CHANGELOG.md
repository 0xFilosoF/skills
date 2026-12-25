# ryvz changelog

## [Unreleased]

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
