# skills

A collection of agent skills for code review, design discussions, product
discovery, marketing, delivery and research. Pick one skill or use **ryvz**
to share procedures, prepare prompts and keep work current through review.

[Quick start](#quick-start) · [Available skills](#available-skills) · [Install for your user](#install-for-your-user) · [ryvz CLI](#ryvz-cli) · [Contributing](CONTRIBUTING.md)

## Quick start

From your project directory, use Git and the [Skills CLI](https://github.com/vercel-labs/skills)
through `npx`. You can browse the collection before installing anything.

```sh
npx skills add 0xFilosoF/skills --list
```

Run the interactive picker to choose skills and agents.

```sh
npx skills add 0xFilosoF/skills
```

Or install just `code-review` for Codex in the current project.

```sh
npx skills add 0xFilosoF/skills --skill code-review --agent codex --copy -y
```

Open a new agent session and try “Review the changes since main. Which
failure cases are missing tests?” The Codex example writes
`.agents/skills/code-review/` and `skills-lock.json`. Installation works
without Python, Rust or `ryvz`. Some skills use additional tools at runtime.

## Available skills

| Category | Skills | Examples |
| --- | ---: | --- |
| [Engineering](skills/engineering/README.md) | 6 | `evidence-driven-engineering`, `code-review`, `grilling` |
| [Product](skills/product/README.md) | 23 | `interview-script`, `pricing`, `last30days` |
| [Marketing](skills/marketing/README.md) | 13 | `gtm-strategy`, `copywriting`, `writing-clearly-and-concisely` |
| [Agents workflow](skills/agents-workflow/README.md) | 5 | `using-git-worktrees`, `subagent-driven-development` |
| [Core](skills/core/README.md) | 2 | `context-terms`, `ryvz` |

Try `competitor-analysis` to discover who serves a market. Use
`competitor-profiling` when you already have company names or URLs.
For a landing page, `copywriting` helps choose the message. For an article,
release note or a draft that needs a clearer voice, try
[writing-clearly-and-concisely](skills/marketing/writing-clearly-and-concisely/SKILL.md).

```sh
npx skills add 0xFilosoF/skills --skill writing-clearly-and-concisely --agent codex --copy -y
```

Engineering, Product and Marketing skills reuse the project's documentation.
An optional [openctx 0.3.0](https://github.com/0xFilosoF/openctx/releases/tag/v0.3.0)
workspace can supply reviewed definitions and mandatory rules for affected files.
No separate glossary, marketing profile or tracker setup is required.

The native picker installs exactly what you select. Choose these skills
together when you need the full workflow.

| Selection | Also select |
| --- | --- |
| `grill-me` | `grilling` |
| `subagent-driven-development` | `using-git-worktrees`, `finishing-a-development-branch` |

Use agent delegation only where permitted. `last30days` uses Python 3.12+ for
research. Review the [upstream setup](https://github.com/mvanhorn/last30days-skill)
before enabling providers.

The collection combines local skills with imports from seven pinned
[Git submodules](.gitmodules). Discovery can fetch all seven repositories even
when you select a single skill. See [sources and adaptations](THIRD_PARTY.md).

## Install for your user

To install one skill across projects, clone this repository. This requires
Bash, Git and Python 3.11+ with only the standard library.

```sh
git clone https://github.com/0xFilosoF/skills.git
cd skills
./install.sh skill code-review
```

The installer includes dependencies from `[requires]`. For example,
`./install.sh skill grill-me` installs both `grill-me` and `grilling`.
Skills go into `~/.agents/skills/`. Set `RYVZ_USER_SKILLS` to an absolute path
for another destination. The installer stops on unmanaged or edited skills.
Use one installer per destination.

### Full installation

From the checkout, install **all 49 skills and all four commands** with
Python 3.12+, Rust 1.94+, Cargo and a native linker.

```sh
./install.sh all
export PATH="$HOME/.local/bin:$PATH"
ryvz tools
```

The installer restores pinned sources and checks their notices. Cargo
downloads locked dependencies and builds `ryvz`, `openctx` and full `rtk`
with its [engine](THIRD_PARTY.md#other-software). The `last30days` launcher
runs the installed Python skill. Commands go into `~/.local/bin/` by default.
Set `RYVZ_PREFIX` to change the prefix.

Agent hooks, provider credentials and optional research integrations remain
separate. Run `./install.sh help` for individual installs and see the
[tool notes](docs/cli.md#tool-installation) for build details.

<a id="experimental-cli"></a>

## ryvz CLI

**ryvz 0.2.0** coordinates repeatable work across roles. A team versions
the procedures, owners and acceptance checks in its project. A local
flow can deliver verified files. A Linux service can follow a ticket
through review while the team works in its existing board and GitHub.

| What the team needs | Start here |
| --- | --- |
| Choose skills or prepare one handoff | `ryvz index` and `ryvz prompt` |
| Run a checked process and repair failed work | `ryvz flow example --export demo` and the [Flow guide](docs/flow.md) |
| Handle tickets, review and delivery | [Configure the optional Linux service](docs/native-orchestration.md) |
| Check which capabilities are installed | `ryvz tools` or `ryvz tools --json` |

Start with an outcome. For example, ask your agent to **prepare a prompt for
the next session to propose pricing tiers from a product brief**. The entry
skill helps it choose the product role and the pricing procedure, read the
brief and preserve constraints. The CLI can assemble the handoff locally.
The [worked example](examples/README.md#turn-a-brief-into-a-prompt) works
with ordinary Markdown and no openctx installation.

A **bundle** groups skills. A **role** describes when the agent might use
them. The `engineering` role includes the `review` bundle, `grill-me` and
`evidence-driven-engineering`. Use `--roles product,marketing` for both
collections or `--bundles publishing` for writing and editing.
Run `ryvz bundle` to see all six groups. The CLI and the user installer resolve `[requires]`
automatically.

From this checkout, build with Rust 1.94+ and a native linker.

```sh
./install.sh ryvz
export PATH="$HOME/.local/bin:$PATH"
ryvz list
cd "$(mktemp -d)"
ryvz init
```

Choose roles, agents and optional bundles in the terminal. Press Space to
toggle, Enter to continue and **y** to confirm after reviewing the files.
For scripts, try `ryvz plan --bundles review` in a fresh directory, then
`ryvz init --bundles review`.

Commit `ryvz.toml` and `ryvz.lock` together. Teammates with the same build
run `ryvz onboard` to restore the project's `.agents/skills/` directory.
Use `ryvz index` to see the project's roles, selected bundles and individual
skills. `ryvz prompt --task "Review the diff against main"` prints a Markdown
prompt for another agent in this checkout. The receiving agent chooses by
intent. Add `--role engineering --skills code-review` to focus the prompt
when those choices are available. Nothing is sent to a model by the CLI.
Use `ryvz tools` to check for optional openctx and RTK installations.

### Work in parallel

When a decision changes while people or agents are working, `ryvz flow`
reopens the affected tasks and rejects replies based on superseded inputs.
A reviewer can return specific corrections to their owners. An independent
checkout can then verify the exact files that passed review.

The [one-minute example](docs/flow.md#try-it-in-a-minute) runs two
authors in parallel with Node 24. It needs no model, hooks or openctx.
The [combined delivery trial](docs/flow-trial.md)
uses the same CLI for code, tests, help, a launch audience and review.
Teams supply the plan and their own checks.

Try the [checked FAQ](docs/flow.md#require-independent-checks).
An author starts with a 30-day answer. A separate checker enforces the
14-day policy. Only that author repeats. Final review receives both corrected
texts and the results of the two named cases. Run `scripts/checked.sh`
with the new CLI on PATH to reproduce the rejection, repair and export.

Plan v2 is opt-in. Existing v1 flows keep their original contract. The
[Linux team pilot](docs/native-orchestration.md) adds isolated adapters and
an optional foreground service. Use [ticket delivery](docs/delivery.md) to
run a reviewed process from a board, apply checks, revise one GitHub pull
request and report the outcome on the same card. Ordinary projects need
no service, tracker account or model.

See the [workflow checks and priorities](docs/business-checks.md),
[comparison with plain skills](docs/pdf-trial.md),
[parallel delivery trial](docs/team-trial.md),
[examples](examples/README.md), [CLI reference](docs/cli.md),
[design decisions](docs/adr/) and [changelog](CHANGELOG.md).

## Contributing

See the [contributing guide](CONTRIBUTING.md), [skill maintenance guide](docs/skills.md)
and [release checklist](docs/release.md). Report sensitive issues
[privately](SECURITY.md). Original work is [MIT licensed](LICENSE).
Imported skills retain their [upstream notices](THIRD_PARTY.md).

## Special thanks

- [ThePrimeagen](https://github.com/ThePrimeagen/skills) for showing how to turn personal programming and review habits into skills
- [Matt Pocock](https://github.com/mattpocock/skills) for focused engineering skills and the approach to design interviews and code review
- [PM Skills](https://github.com/phuryn/pm-skills) for organizing practical product discovery and strategy workflows
- [Marketing Skills](https://github.com/coreyhaines31/marketingskills) by Corey Haines for practical positioning, pricing and campaign guides
- [Superpowers](https://github.com/obra/superpowers) by Jesse Vincent for the worktree, delegation and verification workflows
- [Mars](https://github.com/haowjy/mars-agents) for the hashing, lockfile and change detection code adapted for `ryvz`
- [SKM](https://github.com/skills-yaml/skm) for the approach to bundles, shared skills and safe installation
