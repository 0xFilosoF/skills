# ryvz

> **Work in progress.** This first version is for testing in disposable
> projects. Commands and file formats may change. Build from source and see
> the [changelog](CHANGELOG.md) and [contributing guide](CONTRIBUTING.md).

**Roles You Version. Zero guesswork.**

Choose skills for a project, commit the selection and restore it on another machine.
`ryvz` installs one shared tree in `.agents/skills/`. The host model decides
which instructions to read. A prompt never triggers an install or a lock update.

[Quick start](#quick-start) · [Bundles](#bundles) · [Skills and agents](#skills-and-agents) · [Examples](examples/README.md) · [CLI reference](docs/cli.md)

## Quick start

Build from a checkout with Bash, Git, Python 3.11+, Rust **1.94** and a native
linker. The first build fetches five skill submodules and Cargo dependencies.

```sh
git clone https://github.com/0xFilosoF/skills.git
cd skills
./install.sh ryvz
export PATH="$HOME/.local/bin:$PATH"
ryvz --version
ryvz list
```

Set `RYVZ_PREFIX` to an absolute directory to change the default `~/.local`.
With initialized submodules, `cargo install --locked --path .` also works.
You can skip [openctx and RTK](#optional-tools) for a normal installation.

### In a project

Run `ryvz init` in your **application** directory or try it in an empty one.
The skills repository already has its own manifest.

```sh
cd "$(mktemp -d)"
ryvz init
```

```text
┌  ryvz init
├  ↑ ↓ move   Space toggle   Enter continue   Esc cancel
│
◆  Roles
│    [ ] context
│  › [x] engineering (Review code and question design decisions. Bundles: review.)
│    [ ] minimal-changes
│    [ ] product
│    [ ] research
│    [ ] terse
└
```

Choose agents, then optional bundles, individual skills, minimal mode or
openctx. Review the resolved packages and press **y** to write. Enter on the
last question declines. Esc or Ctrl+C cancels the menu. The defaults select
`engineering` and `codex`, installing `ryvz`, `code-review`, `grill-me` and `grilling`.

For scripts, supply a selection explicitly. `plan` previews the same operation
without writing. Run the following in a fresh application directory.

```sh
ryvz plan --roles engineering --agents codex
ryvz init --roles engineering --agents codex
ryvz doctor
ryvz why grilling
git add ryvz.toml ryvz.lock
```

| Project path | Purpose |
| --- | --- |
| `ryvz.toml` | Editable team roles, bundles, agents, source and options |
| `ryvz.lock` | Resolved owners, origins and checksums for deterministic restoration |
| `.agents/skills/<id>/` | One directory per installed skill, shared across agents |

On another machine, install the same build, clone the application and run
`ryvz onboard`. It restores the lock and checks an existing openctx workspace
when enabled. Use `ryvz roles` and `ryvz role engineering` to explore.

To change the selection, edit `ryvz.toml`, inspect `ryvz preview`, then run
`ryvz lock`. A regular `ryvz sync` never updates the lock. Locally edited skills
and unmanaged collisions stop the operation. See the [update and recovery
guide](docs/cli.md#review-an-update) before removing a team skill.

## Bundles

A **skill** is one procedure. A **bundle** installs a group of skills together.
A **role** tells the agent when a group or individual skill might help.
For example, the `engineering` role includes the `review` bundle and `grill-me`.

| Bundle in [ryvz.toml](ryvz.toml) | Skills | Use it to |
| --- | --- | --- |
| `review` | `code-review`, `grilling` | Review a change and question design decisions |
| `onboarding` | `code-review`, `context-terms` | Learn how to review code and look up team terminology |

Try a bundle on its own in a fresh directory. In the menu, clear the default
role with Space, confirm your agents and select **Bundle · review**.

```sh
ryvz bundles
ryvz bundle review
ryvz plan --bundles review
ryvz init --bundles review
ryvz why code-review
```

The project gets `ryvz`, `code-review` and `grilling`. If two bundles use
`code-review`, the lock tracks both owners and keeps one copy. Try the
[two-bundle example](examples/README.md#share-a-skill-between-bundles).

## Skills and agents

The `[skills]` table in [ryvz.toml](ryvz.toml) defines 14 skills. Two are
maintained here. Twelve come from pinned [Git submodules](.gitmodules).

| Category | Skills |
| --- | --- |
| [Core](skills/core/README.md) | ryvz, context-terms |
| [Engineering](skills/engineering/README.md) | code-review, grill-me, grilling, ponytail, caveman |
| [Product](skills/product/README.md) | interview-script, summarize-interview, prioritize-assumptions, gtm-strategy, competitor-analysis, market-sizing, last30days |

The `[agents]` table lists Codex, Claude Code, OpenCode, Pi, Antigravity,
Cursor, Gemini CLI and GitHub Copilot. Use `ryvz list` for their IDs.
Dependencies expand automatically. For example, `grill-me` requires `grilling`.

- `ryvz init --minimal` installs just the entry skill and serves the remaining
  built-in roles on demand. Use `ryvz read code-review` to inspect verified text.
  Choose a full install for helpers that need files on disk.
- `./install.sh skill code-review` installs one skill with its notices for the
  current user. Run this from the skills repository.
- For direct discovery from an initialized checkout, run
  `npx skills@1.12.2 add ../skills --skill code-review --agent codex --copy -y`
  from a sibling application. After the repository is published, use `0xFilosoF/skills`
  as the source. This client owns `skills-lock.json` and can fetch all five
  submodules for a single skill. Use one installer per destination.

## Optional tools

Run **`ryvz tools`** from any directory to check PATH and see setup commands.
Reuse existing installations or run one of these commands from the skills
repository to build the revision pinned in [ryvz.lock](ryvz.lock).

| Tool | When to use it | Optional build |
| --- | --- | --- |
| [openctx](https://github.com/0xFilosoF/openctx) | Query team knowledge with `ryvz context` or check it during `ryvz onboard` when enabled | `./install.sh openctx` |
| [RTK](https://github.com/rtk-ai/rtk) | Filter terminal output through RTK's own agent hooks | `./install.sh rtk-core` or `./install.sh rtk` with the engine |

`ryvz init --openctx` records the integration. It requires an existing workspace
when you run `onboard` or `context`. Try the [active user example](examples/README.md#look-up-a-product-metric).
RTK works independently. Neither tool is installed during project setup.

`ryvz init` leaves agent settings alone. Inspect `ryvz hooks print codex` or
`ryvz adapter claude-code` first. The [integration guide](docs/cli.md#optional-integrations)
covers user hooks, private roles, openctx, RTK and last30days.

## Development

```sh
./install.sh sources
scripts/verify.sh
```

See [contributing](CONTRIBUTING.md), [maintaining skills and agents](docs/skills.md),
[design decisions](docs/adr/), [release checks](docs/release.md) and the
[changelog](CHANGELOG.md). Report sensitive issues [privately](SECURITY.md).

Original project code uses the [MIT license](LICENSE). See
[third-party notices](THIRD_PARTY.md) for the Mars attribution, source credits
and the terms carried by the imported packages.
