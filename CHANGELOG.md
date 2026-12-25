# ryvz changelog

## [Unreleased]

The first release targets `ryvz 0.1.0` and requires Rust 1.94 or newer.

### Added

- `./install.sh all` installs every skill, builds `ryvz`, `openctx` and full
  `rtk` with locked dependencies, and adds the `last30days` launcher.
- `ryvz init` offers a terminal menu with roles, agents, optional bundles and
  skills, a file summary and explicit confirmation. `ryvz plan` previews the
  same selection in scripts.
- A shared project skill tree, locked restoration, per-checkout personal roles,
  an optional openctx check and opt-in agent adapters.
- `ryvz bundles` lists groups and `ryvz bundle review` shows their skills and
  roles. Host hints include bundles selected without roles.
- `ryvz tools` checks PATH and explains how to set up openctx and RTK.
- [Runnable examples](examples/README.md) for pull requests, shared bundles,
  team onboarding and a dashboard metric in a local openctx workspace.
- Checks for submodule revisions, notice fingerprints, generated skill indexes,
  terminal behavior and a source archive built outside a Git working tree.

### Changed

- The CLI, project files and environment variables use the `ryvz` name.
  Existing project files and user settings require an explicit migration.
- The initial release includes 14 skills in core, engineering and product,
  six roles and two bundles. Five Git submodules supply the external packages.
- Third-party attribution lives in [THIRD_PARTY.md](THIRD_PARTY.md). Installed
  skills retain their package and upstream notices.
- Publisher and project manifests now have separate readers. The build and CLI
  use the same publisher validation and preserve the project lock format.

### Fixed

- Git checkouts use LF for upstream text on Windows. The native installation
  test accepts colored skill counts from GitHub Actions.
- A changed destination or project file stops an apply before it overwrites
  concurrent edits. Failed writes attempt to restore the prior state.
- Repository notice digests are validated during builds and source resolution.
  Git publishers are fetched independently of the application's object format.
- A downstream command closing stdout early no longer causes a panic or
  interrupts a requested sync.
