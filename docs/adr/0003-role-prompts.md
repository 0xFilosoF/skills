# 0003. Prepare prompts from the active project

## Decision

Let the host interpret the request, choose relevant roles and documents,
and refine the acceptance checks. Keep the CLI responsible for reproducible
selection, verified reads and a local Markdown handoff. A user can also name
a role and procedures directly. The same workflow works with plain project
documentation and no external knowledge service.

## Responsibilities

- A team commits role definitions, selected bundles and individual skill IDs
  with their lock. A role describes a job and the available procedures. A
  bundle groups skill IDs. Neither grants permission to run a helper.
- The [index](../../src/runtime.rs) feeds the hook, manual discovery and the
  default prompt. Hooks see the event name and supply the same index regardless
  of prompt language. Shared prompts omit private profiles by default.
- The [prompt builder](../../src/prompt.rs) checks the manifest and lock. An
  explicit skill selection expands prerequisites and verifies their content.
  A role narrows the allowed set. An open-ended handoff lists choices for the
  host to resolve through verified reads. The CLI has no language model,
  prompt history or keyword classifier.
- A document reference points into the same checkout. The receiver reads
  the current document. This avoids copying an entire brief into each handoff
  but requires the recipient to have access. Documents can change between
  sessions. The project lock covers procedures only.
- With project opt-in and explicit affected files, the
  [openctx adapter](../../src/context.rs) requests evidence for those paths.
  It passes neither the task nor a transcript. It pins the configuration
  at the authorized root. Openctx owns selection, trust, budgets and policy
  checks. The CLI buffers the handoff so a failed assertion emits no prompt.
  Only explicit context queries accept a separate task for ranking.

## Trade-offs

A short index still leaves judgment to the receiving model. A pinned skill
cannot guarantee that a host follows it. A delivered policy cannot prove
that a change satisfies it. Test all three stages separately. See the
[workflow checks](../business-checks.md).

The same release string can identify different local builds. On-demand
checks must keep rejecting incompatible bytes. Review changes with
`ryvz preview` and share the matching build. This design adds no fields
to the project manifest or lock. To opt out, keep using role inspection
and verified reads. Existing documentation stays in place.
