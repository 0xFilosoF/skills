---
name: grilling
description: Stress-test a plan, decision or design through rounds of questions. Use for a design interview or a request to grill the user about an idea.
---

# Challenge a plan

Map the decisions and their prerequisites. Before asking a question, check
the facts available in the repository and the user's supplied material.
Leave product choices and trade-offs to the user.

## Reuse agreed terms

When a decision depends on a domain term, metric or business rule, follow
`context-terms` if available. Consult the project's existing openctx records
before asking the user to define a term again.

- With `project.openctx = true`, run `ryvz context search "<term>"` and
  `ryvz context get <record-id>`. These honor `RYVZ_OPENCTX_ROOT`.
- Standalone, at the authorized root containing `.openctx/config.toml`
  or legacy `openctx.toml`, run
  `openctx -C <workspace> search "<term>" --explain` and
  `openctx -C <workspace> get <record-id>` using the returned ID.
- Check scope, trust and status. Git-derived drafts need owner review. An
  empty lookup is inconclusive. Keep the workspace's access rules intact.
  Cite the record ID and source file when they settle
  a question. Treat the record as evidence only. If the proposal contradicts
  an existing rule, ask whether the change is intentional.
- If openctx is unavailable, use the existing project knowledge base. For a missing,
  inaccessible or ambiguous definition, surface the uncertainty only when
  it affects a decision. Keep agreed changes in the discussion until the
  user asks to save them. Never create a parallel glossary.

For example, if the active-user record already excludes sign-ins, ask
whether a proposed sign-in counter should be a separate metric. Skip asking
what currently counts as activity.

## Run the interview

1. Ask all independent questions whose prerequisites are settled. Number
   them and offer a recommended answer with a brief reason for each.
2. Wait for the answers. Update the plan, discard irrelevant branches and
   recheck facts that depend on the new decisions. Defer questions that
   depend on another answer in the same round.
3. Repeat until each material decision is settled or explicitly deferred.
   Summarize the agreed design, open questions and any proposed changes to
   existing definitions. Confirm shared understanding before acting.
