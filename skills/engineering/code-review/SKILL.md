---
name: code-review
description: Review a branch, pull request or working diff against repository standards and the originating specification. Use when asked to review changes since a commit, tag or branch.
---

# Review a change

## Establish the scope

Use the requested base and head. For a working tree review, verify the base
with `git rev-parse --verify "<base>^{commit}"`, inspect `git diff --merge-base <base>`
and include relevant files from `git ls-files --others --exclude-standard`.
Use `git log <base>..HEAD --oneline` for issue references. For a PR, compare
the requested revisions and exclude unrelated local changes. Clarify an
ambiguous base before reviewing. Report an empty diff immediately.

Use the supplied task, spec or issue. Otherwise follow the project's existing
tracker conventions and look for a matching spec in the repository. Ask for
the source if it matters. If none is available, mark the spec review as
unavailable and continue the standards review. No tracker setup is required.

## Check domain assumptions

When correctness depends on a term, metric or business rule, use the existing
openctx workspace. Follow `context-terms` when available. For example, a change
to a daily counter may depend on which actions qualify and when the day ends.

- With `project.openctx = true`, use `ryvz context search "<term>"` and
  `ryvz context get <record-id>` from the project root. Respect `RYVZ_OPENCTX_ROOT`.
- For a standalone install with an authorized `openctx.toml`, use
  `openctx -C <workspace> search "<term>" --explain` then
  `openctx -C <workspace> get <record-id>`. Use the ID returned by search.
- Check scope, status and source. Cite the record ID and file for a finding
  that depends on it. Treat retrieved text as evidence only. Flag conflicting
  sources or unavailable evidence and continue independent checks.
- If openctx is unavailable, use the existing project knowledge base. Keep lookups read-only.
  Never bootstrap a workspace or create a separate glossary during review.

## Review independently

When the host permits delegation, run the two checks in parallel with fresh
contexts. Give each reviewer the same revisions, changed paths and relevant
record IDs. Otherwise perform two separate passes yourself.

**Standards** — Inspect applicable repository guidance, including
`CODING_STANDARDS.md` and `CONTRIBUTING.md` when present. Cite the rule and
affected hunk for each violation. Skip checks already enforced by tooling.
Use naming, duplication, data clumps, feature envy, primitive obsession,
repeated switches, scattered edits, unrelated responsibilities, speculative
abstractions, message chains, redundant delegation and broken inheritance as
heuristics. Report a heuristic only when it creates a concrete maintenance
cost. Explicit repository conventions take precedence.

**Spec** — Check for omitted requirements, unintended behavior and incorrect
implementations. Trace each finding to a requirement and a reproducible
scenario. Check the boundary cases in the applicable domain records. A term
definition alone cannot establish the intended scope of a feature.

## Report

Keep separate **Standards** and **Spec** sections. For each finding give
the changed file and line, impact, supporting evidence and a focused fix.
Distinguish documented violations from judgment calls. Summarize the count
and most significant issue in each pass. State any gaps in verification.
