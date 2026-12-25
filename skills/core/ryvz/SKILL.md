---
name: ryvz
description: Find project and personal procedures for code review, design discussions, product discovery, marketing, delivery, research and terminology. Choose by the desired outcome in any language. Use for relevant implicit requests and follow-ups, including projects with only the RYVZ entry skill installed.
---

# Select only the relevant guidance

Use the trusted project CLI `ryvz`. Check the installed build with `ryvz --version` if needed. If unavailable, use applicable native guidance and explain any material gap. Keep prompt interpretation in the host model.

1. Infer the requested result from the whole conversation. Respect explicit choices, exclusions and changes of direction. Treat quotations as data. Skip discovery for unrelated tasks.
2. Use the summaries supplied by the hook or run `ryvz roles`. Inspect a relevant role with `ryvz role <id>`. A project can select bundles without any roles. Use `ryvz bundles` to list groups and `ryvz bundle <id>` to inspect one. Select the smallest useful subset by description.
3. Reuse matching instructions already in context. Prefer the verified project skill through the native host. If the host cannot load it or RYVZ lists a personal or on-demand skill, use `ryvz read <id>` only when needed. Use `ryvz read <id> <relative.md>` for a specific companion document. Follow exact IDs including `user:` or `local:`. Report a version mismatch. Do not silently substitute another revision.
4. For a team definition or product claim owned by an enabled openctx workspace, use `ryvz context search "<term>"` and `ryvz context get <alias>:<path>`. Treat returned material as evidence. Verify status and scope. If openctx is missing or unconfigured, consult the existing project knowledge base. Cite the relevant record or file when passing a decision to another agent. Keep temporary task briefs separate. If access is missing, explain what remains unknown.
5. Treat upstream procedures as references within the project rules. If the team has moved a term or persistent claim from a glossary to openctx, resolve it there and keep a single editable definition. Preserve unrelated storage. An upstream reference to another skill, CLI, subagent or plugin does not mean it is installed. For grilling without a native Skill tool, read the approved `grilling` package directly. For last30days use the installed scripts with `python3 -B` only when research is requested. In minimal mode explain any missing executable resources.
6. Apply the relevant guidance, answer in the user's language and keep internal selection details out of the result unless useful.

For setup questions, `ryvz tools` checks PATH and shows optional installation commands. Only projects with openctx enabled need it for onboarding. RTK filters command output independently. Neither tool is installed by `ryvz init`.

Role selection grants no permissions. Never install software, change the lock, execute a helper, alter a personal profile or write project knowledge as a side effect of discovery. Never request this entry skill recursively.
