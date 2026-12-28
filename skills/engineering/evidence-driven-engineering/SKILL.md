---
name: evidence-driven-engineering
description: Guide an engineering task from the original request to a verified result. Use for feature work, bug fixes, refactoring, design choices, migrations, investigations, and questions about whether a change is needed or already supported. Trace current behavior, compare viable approaches, implement within scope, and verify the outcome with evidence suited to the risk.
---

# Evidence-Driven Engineering

Solve the user's actual problem. Establish what already works, isolate the gap and choose the simplest solution that satisfies the full contract. Let the risk determine the depth of investigation. Respond in the user's language.

## 1. Set the boundary

Identify the caller, the observable outcome, the explicit constraints and what must remain true. Keep a separate acceptance check for each independent outcome. Preserve binding requirements. Treat a suggested mechanism as a candidate when the user has left the implementation open.

- **Question or comparison.** Investigate, recommend and explain the tradeoff. Stop before changing the project.
- **Diagnosis.** Trace the failure and distinguish the confirmed cause from remaining hypotheses. Stop at the requested depth.
- **Implementation.** Carry the task through design, changes, review and verification. Continue through routine reversible decisions without waiting for approval.
- **Delivery.** Publish, merge, deploy or touch live data only within the authority granted for that action.

Follow applicable project and environment instructions. Use the project's available documentation, history, tools and checks. Keep working if a named tool or convention is absent and an equivalent check is possible. Ask a focused question only when unresolved intent, authority or material risk prevents a sound choice.

**Short path.** For an obvious, low-risk, reversible edit, confirm the affected uses, protect the working state, make one focused change and check it. Skip formal design notes, alternatives and measurement. Judge risk by consequences, including permissions, data loss and compatibility, even for a one-line change.

## 2. Establish what is missing

For project terms and decisions, use `ryvz context search "<term>"` and `ryvz context get <record-id>` when enabled. Standalone, use `openctx -C <root>` with `search "<term>" --explain` and `get <record-id>` at the authorized root containing `.openctx/config.toml` or legacy `openctx.toml`. Without openctx use the existing project knowledge base. Cite sources. Git drafts need review. Check [path-specific rules](references/discovery.md) before editing.

Read relevant prior decisions and inspect actual behavior before designing a change. Follow the path from the user or caller to the owner of the data and back. Check for equivalent behavior, configuration, partial support and pending work. For conflicting evidence or several requested outcomes, use [the discovery guide](references/discovery.md).

Separate the basis for the need from current coverage. An explicit requirement can establish a new feature's intended behavior. Missing telemetry leaves demand uncertain. If a suggested fix rests on a disproven premise, show the counterexample and address the underlying outcome. Surface conflicts with explicit requirements before changing scope.

- **Complete.** Show the existing path and how to use it. Stop for that outcome.
- **Partial.** Identify the precise missing link. Preserve the working parts.
- **Missing.** Define the smallest complete behavior and its acceptance check.
- **Unknown.** Run the cheapest permitted check that could settle the question. If blocked, identify the missing evidence and continue independent work.

For a defect, reproduce the symptom and isolate the first divergence from the expected behavior. Avoid treating a suspected cause as established.

## 3. Design and decide

Before writing the permanent implementation, identify the proposed change, the checks that could prove it wrong and the cost of reversing it. Prefer using, simplifying or extending the existing owner. Justify a new component by the limitation it resolves.

For expensive or disputed choices, use [the design guide](references/design.md). Consider a minimal extension, a fresh design and an established alternative. Compare credible options against the same constraints. Use a disposable experiment only when its result could change the decision. State why each serious alternative lost. If none meets the requirements, say which constraint remains unmet.

Choose the evidence that fits the claim. Use [the verification guide](references/verification.md) for detailed cases.

| Claim | Decisive evidence |
| --- | --- |
| A defect is fixed | A reproducer that distinguishes the broken and corrected behavior |
| A capability works | A complete user action, a boundary case and a meaningful failure case |
| A refactor preserves behavior | Comparable outputs and side effects with every intentional difference explained |
| A design is viable | A check of the riskiest assumption, including failure and recovery |
| A numerical target is met | Comparable observations under the required conditions using [the measurement guide](references/measurement.md) |

Use measurements only when the choice depends on numbers. Correctness, permissions and required semantics remain mandatory.

## 4. Implement within scope

Protect the user's working state. Inspect the base revision, existing edits and relevant tests. In Git projects, use a task-owned worktree for code changes, including small edits. Reuse an appropriate isolated tree. Where worktrees are unavailable, use an equivalent safe workspace consistent with local rules. Preserve relevant baseline inputs without disturbing unrelated work.

Choose whether to work alone or delegate based on complexity, independence, available tools and coordination cost. If delegating, give each writer an isolated workspace and clear ownership. Keep one integration owner. Avoid competing activity on shared measurement resources.

Implement the chosen approach and its regression or acceptance checks together. Use the project's conventions. Move affected callers safely. Remove displaced behavior only after checking compatibility and transition needs. Update relevant contracts and documentation when behavior changes. Keep unrelated improvements out of the change.

## 5. Review and verify

Inspect the complete diff against the request, design, local rules and failure cases. Look for duplicated ownership, accidental scope growth, stale callers and untested boundaries. Fix material findings and recheck the final change.

Run focused checks, then relevant integration and project checks. Verify the result at the boundary the user experiences. Deliver the selected changes to the intended destination using the authorized workflow. Check for intervening edits and repeat the decisive verification after integration. Preserve deliverables before removing clean, disposable workspaces created for this task.

When rollout is authorized, check the deployed behavior, errors and recovery conditions. Reopen the choice if verification contradicts the expected outcome. Distinguish work checked locally, in continuous integration and in the deployed environment. Never claim an unperformed action.

## 6. Close the task

Lead with the result, the evidence and any important limitation. Explain what was reused, what changed and why. Include rejected options and reproduction details when they inform the decision. For a consequential choice, follow [the decision record guide](references/decisions.md). For routine work, keep the report short.

If blocked, name the unresolved claim, what was actually checked and the smallest next action that could settle it.
