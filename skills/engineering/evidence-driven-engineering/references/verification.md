# Verify the behavior at risk

## Choose proof that could fail

Name the claim, the input or action that could disprove it, the expected result and the source of that expectation. Derive expected results from a requirement, invariant, independent calculation, trusted fixture or separately validated implementation. A test that restates the new code can preserve its mistake.

Use only the relevant checks below. Combine them for changes crossing several boundaries.

| Change | First check | Failure worth exposing |
| --- | --- | --- |
| Bug fix | Reproduce the original failure, then run the same case after the fix. | Nearby legitimate inputs break under the new condition. |
| New capability | Walk one complete user action to its visible result. | An empty, invalid, denied or repeated action leaves inconsistent state. |
| Interface change | Exercise a real producer and consumer with the same example. | An older caller omits a field or interprets a default differently. |
| Permission or scope | Compare valid access with missing permission and a different owner. | A cache, export or alternate entry point reveals another owner's data. |
| Refactor | Replay identical cases against both versions and compare observable effects. | Error behavior, ordering, rounding or side effects change silently. |
| State and concurrency | Control the order of writes, retries, cancellation and restart. | A late event overwrites newer state or repeats an irreversible effect. |
| Migration | Rehearse on isolated representative data and reconcile records and totals. | A partial rerun, concurrent writer or mixed version loses or duplicates data. |
| UI interaction | Exercise the primary action, keyboard access and state transitions where relevant. | Delayed results overwrite newer input, or users cannot recover from an error. |
| Configuration or integration | Check the effective setting at the consuming boundary. | A default, override, stale process or disabled capability hides the change. |
| Performance or cost | Confirm equivalent work and output before comparing resource use. | A faster path silently skips work, weakens quality or moves cost elsewhere. |

## Keep evidence honest

- Run the smallest relevant check first. Expand to affected callers, integration checks and the project's required suite as appropriate.
- For a regression, show that the check can detect the old failure when feasible. If the old version cannot run, distinguish a recorded symptom from an executed failing test. Record exactly what is unverified.
- For an intentional behavior change, list expected differences before comparing outputs. Investigate every unexpected difference. Use an independent rule when the old path is known to be wrong.
- If checks fail, separate pre-existing failures from introduced ones using a comparable baseline where possible. Retain the smallest failing case. Re-run affected checks after the fix.
- If only a narrower check is available, state what it establishes. A mocked boundary leaves the actual integration unverified. A passing build alone establishes only that the build succeeded.

## Example of delayed state updates

Suppose each entity has a strictly increasing version and each event contains a complete snapshot. The observed sequence is active at version 41, cancelled at 42, then a late retry of 41. The final state is incorrectly active.

Choose the invariant that the stored version cannot decrease. Confirm that comparison and replacement are atomic at the shared owner. Test a new entity, the reported sequence, a duplicate 42, concurrent updates from separate writers and a valid later version. Check the final state and any emitted side effects.

Revisit the design if events carry deltas, versions can reset or earlier events contain mandatory effects. Those conditions invalidate the reasoning behind discarding older snapshots.
