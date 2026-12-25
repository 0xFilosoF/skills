# Design before committing to a mechanism

## Identify the consequential choice

Scale design effort to the harm of a mistake and the cost of undoing it. A one-line change to ownership or units can deserve more care than a mechanical rename across many files.

For each consequential choice, write a compact note before implementing the permanent solution.

- **Outcome.** Which behavior changes for whom? Which observable behaviors must stay stable?
- **Ownership.** Who owns the authoritative value? Where is it written, derived, cached, consumed and invalidated? Name the relevant project locations.
- **Boundaries.** Which callers, inputs, permissions, versions, limits and failure responses constrain the solution?
- **Change over time.** What happens under retries, concurrent actions, partial failure, stale readers, restarts or mixed versions? Include only relevant risks.
- **Acceptance.** Name the check that would catch the most expensive plausible mistake. State an observation that would overturn the recommendation.

Keep the note in working context unless the project or the durability of the choice warrants a record. Share material tradeoffs early. Continue authorized work without creating an approval round for routine details.

## Look for the smallest coherent change

Inspect the nearest existing owner and representative neighbors. Consider using an existing capability, removing a redundant step, correcting the owning logic, or extending a compatible interface. Introduce a new concept only when the current boundary cannot meet the contract cleanly.

Prefer an extra component over an unsafe extension when ownership, lifecycle, trust boundaries or failure isolation genuinely differ. Count the number of sources of truth and transitions a future maintainer must reason about. A smaller diff can carry a larger long-term cost.

## Compare real alternatives

For an expensive or hard-to-reverse choice, use three prompts to find candidates.

1. What could the current system do with the smallest safe change?
2. Which design would fit the requirements if the legacy shape were optional?
3. Is there a relevant established pattern with similar constraints? Inspect a primary source when the choice depends on an external claim.

Include the current approach as a reference where useful. Respect any explicit request to compare named options. Combine variants that differ only superficially. State why an option is infeasible rather than building a doomed prototype. One viable option is enough when constraints settle the question.

| Candidate and mechanism | Required behavior | Failure and recovery | Adoption and reversal cost | Evidence or open question |
| --- | --- | --- | --- | --- |
| Extend current read path | Preserves old callers | An omitted filter must preserve existing results | One compatible parameter | Confirm cache entries include the filter |
| Separate read model | Can isolate an expensive query | Requires freshness and rebuild rules | New owner and migration | Justified only if the existing path cannot meet the read contract |

Check hard constraints before preferences. When inspection cannot settle the choice, use a targeted example, replay, prototype or measurement. Label estimates and show their assumptions. Avoid assigning numerical scores to unsupported judgments.

## Make the choice explicit

Choose one option or explain why none qualifies. State the decisive observation, the strongest downside, the main rejected option and what would reopen the choice. If the decision changes a public contract, plan compatibility, transition and recovery before removing any old path.
