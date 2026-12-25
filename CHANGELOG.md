# ryvz changelog

## [Unreleased]

## [0.1.0] - 2026-12-26

This first release includes 74 skills across six categories. Install individual
skills with `npx skills add 0xFilosoF/skills`. The experimental `ryvz` CLI
requires Rust 1.94 or newer to build.

### Skills

- Choose from 30 Product and 30 Marketing skills. Start with the 29 P0
  selections or pick a specialist from the 31 P1 entries.
- Use `evidence-driven-engineering` to trace a request from discovery to
  verification. Five Superpowers workflows cover worktrees, parallel tasks,
  delegated implementation, verification and branch completion.
- Look up agreed definitions and decisions in openctx or the existing project
  knowledge base. Code reviews and design interviews work without setting up
  a glossary. Product and Marketing reuse the same records.
- Run `last30days` separately from the Product role through Research.

### CLI and installation

- Preview a selection with `ryvz plan` or use the interactive `ryvz init`
  menu to choose from nine roles, ten bundles and eight agent integrations.
- Commit `ryvz.toml` and `ryvz.lock` together. Restore locked skills with
  `ryvz onboard`, inspect ownership with `ryvz why` and verify with `ryvz doctor`.
- Install a skill and its dependencies with `./install.sh skill ID`.
  `./install.sh all` installs the collection, builds `ryvz`, `openctx` and
  full `rtk`, and adds the `last30days` launcher.
- Seven Git submodules pin the external sources. Installation verifies
  upstream notices and checks for unmanaged files or local edits before
  replacing skills.
