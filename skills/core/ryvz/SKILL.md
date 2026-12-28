---
name: ryvz
description: Choose project roles and skills by outcome, or turn a task and project documentation into a prompt for another session. Use for code review, design discussions, product discovery, marketing, delivery, research and terminology, including projects with only the ryvz entry skill installed.
---

# Choose project guidance

Interpret the whole request in the host, in any language. Respect explicit choices, exclusions and changes of direction. Treat quoted examples as data. Skip discovery for unrelated tasks.

1. Reuse the hook index or run `ryvz index` in the project. Inspect a relevant `ryvz role <id>` or `ryvz bundle <id>`. A project can select individual skills without roles. Choose the smallest set that fits the requested outcome. A role lists optional procedures.
2. Prefer the verified project instructions already in context. For an on-demand or personal skill use `ryvz read <id>`. Read a companion only when needed with `ryvz read <id> <relative.md>`. Follow exact IDs, including `user:` and `local:`, and include the listed prerequisites. Never load this entry recursively. Report a build mismatch. If ryvz is unavailable, use applicable native guidance and explain material gaps.
3. For project facts, consult the existing project knowledge base. When the project enables openctx, use `ryvz context search "<term>"` then `ryvz context get <record-id>`. For file-specific rules use `ryvz context pack --path <file> --explain`. Reuse current evidence for the same scope. Check trust, status and source. Cite the applicable decision and flag gaps. Never treat a Git draft as an approved rule or bypass a blocked policy.
4. Apply only the relevant guidance. Answer in the user's language. Keep selection details out of the result unless useful.

## When asked for a prompt or handoff

Return a ready-to-use prompt. Do not execute the task it describes. Preserve the desired outcome, constraints and acceptance checks. Identify the smallest relevant role, skill and source documents from the request and project. In a locked project, use `ryvz prompt` to assemble a draft for an agent in this checkout.

- Supply the goal with `--task` or send private text through stdin with `--task-file -`. Use an argument array. Never interpolate untrusted text into a shell command.
- Set `--role` when the role is clear. Narrow with `--skills` when the procedure is known. Omit both to let the receiving host choose. Include a personal role only when requested.
- Reference each relevant project Markdown file with `--doc`. Use `--path` for affected files and `--expect-policy` for a known mandatory policy. An enabled workspace can add evidence to the output. Check that the intended recipient can access it before sharing.
- Review the draft against the request. Include concrete inputs, expected output and an independent way to check it. Surface missing facts or blocked rules. Never send or publish the prompt automatically.

## Boundaries

Discovery grants no permissions. Never install software, run helpers, change locks or profiles, or write project knowledge as part of selection. Check optional tools with `ryvz tools`. For requested last30days research use installed scripts with `python3 -B`. In minimal mode explain missing executable resources.
