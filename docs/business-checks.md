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

## What we observed

These are synthetic checks in disposable projects. They cover local CLI
behavior and individual agent responses. They do not measure adoption,
revenue, saved time or a statistically reliable change in model quality.

| Task | Acceptance check | Observed result |
| --- | --- | --- |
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

## Next priorities

| Priority | Pain and next experiment | How to decide |
| --- | --- | --- |
| P0 | A reviewer found that previously accepted code could limit existing customers. Turn each confirmed defect into a reusable project test. | Run it against all candidate snapshots, including earlier approvals. Track false acceptances and require a fresh review after a change. |
| P0 | Test adoption with an existing team skill. Compare the team's current Git and native skill setup with ryvz in two repositories using the same automation. | Count setup changes, failed transfers, review minutes and cost per accepted task. Keep the simpler setup on a tie. |
| P0 | Support drafted a $22 charge for a paused account. Check the versions of upstream results and decisions again before publishing. | Reject a stale answer, retain its draft and return it only to affected authors. Compare integration time with a team-owned script. |
| P0 | A brief copied a provisional rate and outlived its source. Give authors the stable rules and let the owners of changing terms query them directly. | Change one rule during concurrent work. Check downstream outputs and the brief itself for superseded claims. |
| P1 | Teammates can have different embedded packages under one version. Make the reviewed build identifiable and obtainable alongside the lock. | A clean machine can reproduce the selected procedures or name the exact build it needs without replacing the lock. |
| P1 | Compare structured handoffs and ordinary links on less familiar tasks with ambiguous ownership. | Require fewer missed requirements or less review time across repeated tasks with the same model, tools and checks. Track input, cache and output separately. |
| P2 | Add roles, provider integrations or automatic ranking only for repeated gaps in the pilot. | Record the failed task, the missing decision and a passing counterexample before expanding the catalog. |

Evaluate path policies separately on tasks with mandatory evidence. Leave
openctx optional for teams already served by linked Markdown. Collect pilot
results with consent, outside the CLI. No prompt telemetry is needed.
