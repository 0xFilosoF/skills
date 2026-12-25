# Maintain skills and agents

Run publisher commands in the repository containing this guide. A team project
has its own [manifest and lock](cli.md#review-an-update) with different contents.
The [manifest design](adr/0002-manifests.md) explains how the readers differ.

| Publisher file | Maintained by | Purpose |
| --- | --- | --- |
| [ryvz.toml](../ryvz.toml) | Contributors | Skills, categories, roles, bundles, dependencies and agent IDs |
| [.gitmodules](../.gitmodules) | Git | Paths and HTTPS URLs of seven skill repositories |
| `upstreams/<key>` | Git | A gitlink records each submodule commit in the parent index |
| [ryvz.lock](../ryvz.lock) | Source scripts | Repository names, revisions and SHA-256 notice digests for seven skill sources and two optional tools |
| `skills/<category>/` | Contributors and `render` | Local packages, generated links to external directories and a README per category |
| [plugin.json](../.claude-plugin/plugin.json) | `render` | Claude plugin metadata and the selected package directories |

## Choose the right table

| Table in [ryvz.toml](../ryvz.toml) | What belongs here |
| --- | --- |
| `[skills]` | Each skill ID, category and optional source directory |
| `[agents]` | Supported agent IDs and their discovery directories |
| `[bundles.<id>]` | A reusable group of skill IDs, for example [review](cli.md#bundles) |
| `[roles.<id>]` | A task description and the skills and bundles available for it |
| `[requires]` | Dependencies between individual skills |

Use `[requires]` when a skill needs another skill to work. Both `ryvz init`
and `./install.sh skill ID` follow the complete chain and reject cycles.
The native `npx skills` picker uses explicit selections. Keep optional
tools such as openctx outside the dependency table.

Agent IDs appear in `ryvz list` and the setup menu. Choosing an agent records
its ID in `project.agents`. All agents share `.agents/skills/`. If a client
needs a hook or project links, document that step in the
[integration guide](cli.md#optional-integrations) and test its adapter.

## Product and marketing

Select by the decision or deliverable. A role includes its whole category.
The `discovery`, `market-research` and `publishing` bundles cover smaller
tasks. A bundle can draw from both categories.

Keep a separate skill when it changes the decision, inputs or output.
For example, proposing an experiment and deciding when an A/B test may
stop require different evidence. Channel-specific examples and extra
templates can usually stay in a related skill's references.

| Question | Choose |
| --- | --- |
| Which revenue model fits the product? | `monetization-strategy` |
| Which tiers and prices should we offer? | `pricing` |
| Who already serves this market? | `competitor-analysis` |
| How do these companies compare? | `competitor-profiling` |
| Which audience and channel should we test first? | `gtm-strategy` |
| How large is the reachable market? | `market-sizing` |
| What have people discussed recently? | `last30days` |
| Have we collected enough data to stop the experiment? | `ab-testing` |
| Which channels account for sales? | `attribution` |
| What should our landing page promise? | `copywriting` |
| How can we tighten the draft without changing its claims? | `writing-clearly-and-concisely` |

The `overrides` list names tracked Markdown files in an imported package.
The [generator](../scripts/knowledge.py) adapts those files to use openctx
or the project's knowledge base. Helpers, unmodified references and notices
stay in the pinned source. Native clients follow links for those files.
The CLI and installer select the same resources directly from the checkout.

After updating a pin, inspect new instructions and companion documents for
hardcoded paths. Adjust the generator and override list together. Run
`python3 scripts/sources.py render` and inspect the diff. The generator
refuses to overwrite a symlink. If an existing reference becomes an
override, remove its generated link first. Never edit through a link.
`./install.sh check` compares the generated Markdown against the pinned input.

## Claude plugin

`python3 scripts/sources.py render` generates the `0xfilosof-skills` manifest
from the selected packages. It reads the version, repository and license
from `Cargo.toml`. Maintain the author, description and keywords in
[scripts/sources.py](../scripts/sources.py). Run `./install.sh check` after
regenerating the manifest.

## Restore and check

```sh
./install.sh sources
git submodule status
./install.sh check
```

In a clone, `sources` checks the staged gitlinks and performs a normal
`git submodule update --init --checkout`. It refuses dirty submodules. Check
the lock and index if a gitlink differs. After a reviewed URL change, run
`git submodule sync` before restoring. In a source archive without the parent
`.git` directory, the installer fetches the exact locked revisions instead.

The parent and its seven native submodules use the same Git object format
(SHA-1). The SHA-256 digests in the publisher lock cover file contents and
are independent of Git object IDs. An application can use SHA-1 or SHA-256.
The CLI checks out a remote publisher in a separate temporary repository.

`./install.sh sources matt pm` restores only two skill repositories.
`./install.sh check all` also fetches RTK and openctx in temporary checkouts
and checks their registered notices. Building ryvz does not require either tool.

## Change a pin

Start from an initialized, clean branch. Review changed package files, helper
scripts, new dependencies and licenses in each upstream commit range.

```sh
./install.sh outdated all
git switch -c review/skill-updates
./install.sh update matt pm
git diff --cached --submodule=short
./install.sh check all
scripts/verify.sh
```

`update` checks candidate default-branch commits, rejects changes to registered
notices or selected package names and stages the approved paths for inspection.
Use `update all` to include tool pins. An explicit [manual workflow](../.github/workflows/upstreams.yml)
can propose the same changes as a draft PR on the default branch. It needs
permission to open pull requests. Dependabot handles Cargo and Actions. Each
skill update must move its gitlink and lock record together.

For a specific reviewed commit, check out that revision in the submodule, stage
the gitlink and run `python3 scripts/sources.py record KEY`. This command accepts
the checked-out notice fingerprints. Inspect any license changes **before**
recording them and update [THIRD_PARTY.md](../THIRD_PARTY.md) as needed.

## Add or move a skill

1. Place an original package in `skills/<category>/<id>/SKILL.md` with matching
   frontmatter. Keep applicable notices with skills that can be copied
   independently. For an external package, select its
   directory inside a submodule. Avoid editing upstream files through the
   generated links.
2. For a new source, run
   `git submodule add --name KEY https://github.com/OWNER/REPO.git upstreams/KEY`,
   select a reviewed commit and stage `upstreams/KEY`.
3. Add a row in the existing `[skills]` table. A local entry needs `category`.
   An external entry adds `source` and `path`. Reference its ID in the intended
   roles, bundles or `[requires]`.
4. Use `python3 scripts/sources.py record KEY` for a new gitlink or
   `python3 scripts/sources.py render` for a change to skill definitions. Inspect and
   remove obsolete links after a move.
5. Run `./install.sh check` and `scripts/verify.sh`. Review generated files
   alongside the manifest, notices and gitlinks. Rebuild ryvz after merging.

Updating the publisher leaves existing application locks and installed CLIs
unchanged. Review each application update separately.

The [local Matt adaptations](../THIRD_PARTY.md#local-adaptations) ship from
`skills/engineering/` through all three installers. When updating `matt`,
compare both procedures with their linked originals and check that the
imported `grill-me` shortcut still calls `grilling`.
