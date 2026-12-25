# Compare quantitative claims

Use this procedure only when a number affects the decision. A direct behavioral test is sufficient for a purely functional claim.

## Set the decision rule

Write down the metric, unit, direction, population, target, unacceptable regressions and stopping condition. Separate the required conditions from those actually observed. Agree on equivalent output, quality, freshness and error behavior. A candidate that violates a required property is ineligible until corrected and retested.

Choose a reference. Use the current version if valid, otherwise a simple correct implementation or an independent oracle. For a new capability, a budget or acceptance threshold can be more useful than a speedup over a system doing less work.

## Test the mechanism

1. Measure the path that matters to the caller. Break it into stages to locate the constraint. Stop exploring a mechanism if a defensible upper bound shows it cannot affect the decision. Stage percentiles cannot be added or subtracted to reconstruct a full-path percentile.
2. Select representative cases, including common inputs, extremes and the reported failure. Use permitted sanitized data or label generated cases as synthetic. Record distribution, concurrency, duration and failures. Avoid production load testing.
3. Keep the harness, build settings, fixtures, random seeds, output consumption, host conditions and effective load comparable. Record revisions, patch identity, environment and reproduction commands. Include setup and deferred work paid by the real caller.
4. Distinguish cold starts, warm operation and mixed workloads. Choose which governs from the requirement. Compare like environments. Never use an unrelated environment as the before measurement.
5. Alternate or rotate candidates in paired rounds. Exclude competing benchmarks, builds and profilers on shared measurement resources. Record variation and sample counts. Compute request percentiles from individual requests or a suitable merged distribution. A handful of round summaries cannot establish a reliable tail.
6. For borderline results, repeat within the declared budget. If uncertainty could change the choice, report it. Recheck the integrated result using the same acceptance conditions.

## Report what the data support

| Candidate | Required and observed conditions | Samples and rounds | Outcome and spread | Contract checks | Decision |
| --- | --- | --- | --- | --- | --- |
| Current | Same environment and workload as candidate | State both counts | Absolute value | Pass or concrete failure | Establish the baseline |
| Proposed | Identify any mismatch | State both counts | Value and change from baseline | Pass or concrete failure | Select, reject or leave unresolved |

Distinguish preliminary comparisons from verified outcomes. For example, an export taking 3.3 seconds at five concurrent callers does not establish a four-second objective at twenty. Report the observed improvement and identify the missing load condition. Keep a correct existing solution when the gain is too uncertain to justify the extra complexity.
