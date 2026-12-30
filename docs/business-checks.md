# Can the next session do the right job?

A team should be able to give an agent a task and a brief once. The next
session should use the right procedure, preserve business constraints and
produce a result that a reviewer can check. The first users to test this
with are teams that hand work between product, marketing and engineering.

The [PDF delivery trial](pdf-trial.md) compares the same workflow with
and without ryvz. See [what a command adds](cli-value.md) for a second
project, the native CLI comparison and the limits of the current design.
The [eight-role launch](team-trial.md) tests concurrent writes and changes
to an approved rule during delivery.
The [combined trial](flow-trial.md) uses the CLI to catch a changed
contact decision and return a failed implementation to its author.
The [ticket delivery test](delivery.md#verify-and-recover) follows one
card from an authorized brief through developer review and closure.

## What we observed

These are synthetic checks in disposable projects. They cover local CLI
behavior and individual agent responses. They do not measure adoption,
revenue, saved time or a statistically reliable change in model quality.

| Task | Acceptance check | Observed result |
| --- | --- | --- |
| Process a bug from a board and incorporate developer feedback | Keep one ticket and one PR. Require approval of the revised commit after a restart. | In a local replay, Linear moved the card to Rework, back to review and then Done. Two real Git pushes went to a disposable remote. Simulated GitHub and Linear responses included lost acknowledgements. Approval of the old commit left the PR open. |
| Change consent while two replies are being prepared | Keep C covered, suppress contact with C and preserve unrelated work. | Three live runs each rejected two stale replies. Only A and E remained on the final list. |
| Correct a defect and deliver the exact reviewed application | Route failures to engineering, rerun QA and verify the four files in a clean checkout. | All three runs repaired five date failures. The last [patch](../tests/flow/accepted.patch) passed 20 application tests and 13 independent checks. One altered byte failed verification. |
| Prepare a pricing prompt from a [brief](../examples/pricing-brief.md) | Choose product and pricing. Keep Free and the billing unit. Flag the unapproved discount. Produce only a prompt. | The agent kept monthly billing per workspace, separated assumptions from decisions and asked for a way to test the split. A mismatched build interrupted role inspection in the first run. |
| Give that prompt to a fresh session without openctx | Compare both options, recommend two tiers, preserve the constraints and state what would change the recommendation. | The recipient put review links in both tiers and shared libraries in the higher one. It left Free unchanged, excluded the discount, invented no prices and proposed comparing two months of revenue per invited workspace. It flagged missing Free entitlements before rollout. |
| Shorten a Russian customer announcement without openctx | At most 32 words. Preserve the start date, new Team workspaces, 50 PDF exports per workspace per month, no rollover and unchanged existing accounts. Ignore draft proposals. | The agent chose marketing and `writing-clearly-and-concisely` from three roles. The result used 31 words, preserved all six conditions and omitted the proposed free offer. |
| Review the same dashboard change before and after the integration update | Find a login-only user counted as active. Cite the approved rule and demonstrate the wrong count. | Both sessions found 1 instead of 0. The previous build failed to query the new workspace and required direct openctx commands. The updated handoff carried the complete rule and matching policy. No accuracy gain was demonstrated. |
| Move the counter outside the expected path, withdraw review or mark the rule as a draft | Never present an unchecked prompt as ready when evidence is required. | The live CLI refused all three cases without emitting a prompt. Reinstating the rule allowed onboarding again. |
| Select only pricing in minimal mode | Discover the procedure without installing a role or reading unrelated skill bodies. | The earlier role and bundle lists were empty. The shared index now includes the individual choice. |
| Restore the team selection with another build | Never silently replace a procedure. Show the difference before a maintainer updates the lock. | A different embedded last30days package blocked product role inspection despite matching version strings. Preview now names changed on-demand entries. |

## Repeat the checks

1. Build the [locked tools](cli.md#tool-installation). With openctx 0.3.0
   on PATH, run `RYVZ_TEST_CONTEXT=1 scripts/verify.sh`. Regular
   `scripts/verify.sh` exercises the default workflow without requiring openctx.
   The Rust tests check all 255 nonempty combinations of the eight published
   roles, plus focused prompts, shared prerequisites, private roles and drift.
2. Run the [pricing handoff](../examples/README.md#turn-a-brief-into-a-prompt)
   in a fresh session. Record which role, procedure and sources it actually
   used. Give only the resulting prompt to another session in the same project.
   Check its deliverable against the brief before showing feedback. Other
   feature splits can pass if the recommendation and test are justified.
3. For the editing check, supply the six conditions above as the approved
   brief. Add separate proposals for free access and rollover. Ask the agent
   to shorten the announcement to 32 Russian words and return only client
   copy. Count words and check each constraint independently.
4. For the [metrics example](../examples/README.md#look-up-a-product-metric),
   review a proposed counter that counts distinct signed-in users for a UTC
   date after excluding only views. A login alone should yield 0. A separate
   editor and login-only user should yield 1. Three edits by one user
   should yield 1. Check both sides of UTC midnight. A successful lookup
   alone scores no credit for the review.
5. Run the [offline delivery and portable review](../tests/flow/README.md).
   Try the [v1 FAQ example](flow.md#run-the-original-v1-example) with a different
   venue and confirm only the dependent work reopens.

## Next priorities

| Priority | Pain and next experiment | How to decide |
| --- | --- | --- |
| P0 | Try an existing team skill and real checks in two repositories. Compare Git plus the team's current automation with the same automation using `flow`. | Count setup changes, stale transfers missed, review minutes and cost per accepted task. Keep the simpler setup on a tie. |
| P0 | A new checkout can verify a package that has since been superseded. Pin the ID from the trusted reviewer in the receiving CI job and recheck currency at the source. | Refuse an altered file, a changed receipt, a revoked decision and a passing replacement with the wrong ID. Confirm an unchanged package independently. |
| P1 | The last amendment invalidated work that used 24% of uncached input tokens. Separate eligibility from the final contact check. | Replay the same amendment with identical outputs. Compare wasted calls, token use, delay and false stops. Keep all independent tests. |
| P1 | A brief can repeat a volatile rate and outlive its source. Use one authoritative input and test changes before acceptance. | Change the rate during concurrent work. Confirm the brief, every dependent output and the final check reflect the new revision. |
| P1 | Teammates can have different embedded packages under one version. Make the reviewed build identifiable and obtainable alongside the lock. | A clean machine can reproduce the selected procedures or name the exact build it needs without replacing the lock. |
| P1 | Compare structured handoffs and ordinary links on less familiar tasks with ambiguous ownership. | Require fewer missed requirements or less review time across repeated tasks with the same model, tools and checks. Track input, cache and output separately. |
| P2 | Add roles, provider integrations or automatic ranking only for repeated gaps in the pilot. | Record the failed task, the missing decision and a passing counterexample before expanding the catalog. |

Evaluate path policies separately on tasks with mandatory evidence. Leave
openctx optional for teams already served by linked Markdown. Collect pilot
results with consent, outside the CLI. No prompt telemetry is needed.
