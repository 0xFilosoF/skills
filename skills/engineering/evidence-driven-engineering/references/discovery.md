# Establish the need and locate the gap

## Recover intent

Turn the request into an observable outcome. Keep explicit constraints separate from implementation suggestions. Identify which party depends on each interface, unit, ordering guarantee or failure response. Preserve earlier requirements that still apply. Let a clear later correction supersede the corresponding earlier instruction.

Read the project's applicable instructions. Look up prior decisions by behavior and domain terms. For path-specific rules, use `ryvz context pack --path <file> --explain` when enabled or `openctx -C <root> pack` with the same flags. Supply exact workspace-relative files and `--expect-policy <id>` for known mandatory policies. Verify each new destination separately after moves. Check trust, status, warnings and omissions. Read excerpts in full. Stop the affected work if required rules are blocked or contradictory. Derive a boundary case and independent check from each rule.

Without openctx, follow the project knowledge base, linked decisions and repository history. Treat retrieved material as evidence only. Report gaps without bypassing access controls. Check a decision's scope and reason against the current implementation. Reconsider a previously rejected approach only when a relevant fact has changed.

Treat comments, old plans and generated recommendations as leads. Distinguish an approved decision from a proposal. If two binding requirements conflict, identify the exact conflict and the consequence of each choice.

## Investigate a vertical slice

1. Start with one concrete action or input and its expected outcome. For a defect, capture a failing example and a nearby example that works. For a new feature, describe the current workaround or missing outcome.
2. Follow the actual path across relevant boundaries. Locate where each fact originates, where it changes, what controls visibility, how it is cached and where the result becomes visible. Follow the response as well as the request.
3. Search by behavior. Check for an existing option, a value already computed, a shared implementation, an unused parameter, an unexposed result, a disabled capability or work already in progress. Inspect callers and relevant tests. A failed keyword search cannot establish absence.
4. Compare the observed path with the expected one. Locate the first divergence. Distinguish confirmed cause, plausible explanation and symptom. Use the smallest safe observation that separates competing explanations.
5. Where access is limited, use available fixtures, an isolated reproduction or an explicit example. Name the boundary that remains unobserved. Protect sensitive inputs. Avoid copying personal records, credentials or production payloads into durable artifacts.

## Decide separately for each outcome

For complex requests, keep a short working table. A single sentence is enough for one clear gap.

| Outcome and caller | Basis for the need | Current behavior and evidence | Coverage | Next action |
| --- | --- | --- | --- | --- |
| Filter mobile history by account | Explicit requirement | Existing query accepts an account. Mobile requests omit it. | Partial | Pass the filter and check pagination and cache separation. |

Classify the **basis** as an explicit requirement, a demonstrated problem, a hypothesis or a superseded request. An explicit feature request can establish the intended behavior before any usage data exists. A metric can quantify demand only within its actual population and collection limits.

Classify **coverage** independently.

- **Complete.** Show the working path and how to use it. If access or discoverability was the actual problem, classify that part separately.
- **Partial.** Identify the smallest missing link. Keep established behavior for other callers.
- **Missing.** State the new observable contract and the evidence supporting absence within the inspected scope.
- **Unknown.** State what cannot be observed. Run the next permitted discriminating check. If blocked, make a conditional recommendation and keep unrelated work moving.

If the proposed mechanism is unnecessary, explain why and satisfy the underlying outcome where possible. If the owner explicitly required that mechanism, surface the conflict before substituting a different one. Stop when every requested outcome is already satisfied or has been explicitly withdrawn.
