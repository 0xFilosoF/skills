# 0002. Separate publisher and project configuration

Accepted for the first ryvz prototype.

## Problem

The two files named `ryvz.toml` have different owners. The publisher describes
available skills. A team records its selection. A combined Rust structure made
both sections optional and allowed ambiguous intermediate states. A separate
registry parsed the same publisher again and rearranged its fields.

## Decision

[Publisher](../../src/config/publisher.rs) requires the top-level `[agents]` and
`[skills]` tables. An imported package has both a source and a path. Only skill
pins enter the executable. The build and the CLI share this reader.

[ProjectManifest](../../src/project.rs) requires `[project]`. It stores agent and
skill IDs, the selected role and bundle definitions, and the dependency rules.
Both formats share [Definitions](../../src/config/mod.rs) in memory. Their TOML
tables stay at the top level. Personal roles live outside the team manifest.

The [compatibility reader](../../src/source/legacy.rs) handles earlier publisher
layouts only at the input boundary. The build, installer maintenance commands
and project writer use the current schema. A document mixing older and newer
forms is rejected.

## Implementation and checks

The small process entry point and separate argument parser follow
[openctx](https://github.com/0xFilosoF/openctx/tree/f84c58adce256b8655de96aebf78195827c746be/src/cli).
The handling of old configuration at load time follows
[RTK](https://github.com/rtk-ai/rtk/blob/a73d9bb7546d175c1fcf2cf3bc9a0dd3e1bd6caa/src/core/config.rs).
The CLI uses `anyhow` to retain error context. Both readers use `toml` 1.2.
Python maintenance scripts also read the publisher, so keep its syntax
compatible with Python 3.11 `tomllib`.

Check both valid and mixed documents, the serialized [team example](../../examples/team.toml)
and restoration using a prior lock before changing the reader. A change to
serialized field order can affect the normalized manifest checksum.
