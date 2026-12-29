# From one request to a reviewable change

This report covers the original 0.1.1 comparison. The [combined
trial](flow-trial.md) reuses the project checks with parallel work
and revision control in the CLI.

**The original acceptance checks missed an eligibility error.** A workspace
created before launch could be limited to 50 exports. Both the plain
script and ryvz could automate delivery. Both depended on the quality
of the checks that the project supplied.

The Russian request asked for a limit of 50 PDF exports for new Team
workspaces, with tests, a help page and a short customer announcement. The [request](../examples/pdf-team/task.txt)
did not spell out the cutoff, reset, accounting or retry rules. The planner
had to find the [approved decision](../examples/pdf-team/docs/product/exports.md)
and distinguish it from [sales proposals](../examples/pdf-team/docs/product/launch.md).

After we added five executable checks, both setups could repair the same
broken change. Both also completed a fresh task from the original brief
without manual transfers. See the [standalone application](#application-change)
for a replay of the repair.

The [protocol and reproduction commands](../tests/pdf/README.md) include
offline checks, the optional live matrix and failure scenarios. The
[portability check](cli-value.md) covers a second project and a different
team procedure.

## Can one brief reach acceptance?

Yes, in two fresh trials with the expanded checks. We started from the
unmodified service and ran the same request with and without ryvz. Neither
run received an existing solution or a hint about the date issue. Both
found the approved record, produced code, tests, help and an announcement,
then submitted a change for independent review.

| Fresh run | First review | First date checks | Returned to | Project tests | Independent checks | Seconds |
| --- | --- | ---: | --- | ---: | ---: | ---: |
| full-B1 · local procedures | Approved | 0/5 | Engineering | 26/26 | 13/13 | 318 |
| full-E1 · ryvz | Approved | 0/5 | Engineering | 35/35 | 13/13 | 324 |

The reviewer missed the defect in both runs. The tests sent each change
back to engineering once. Each corrected patch cleared all tests and a
new review. Neither needed a second copywriting pass. A person had already
translated the earlier finding into a test before starting these runs.
Each setup ran once. The times do not establish a speed advantage.

## The failure that changed the conclusion

The [input contract](../examples/pdf-team/README.md#contract) accepts ISO
8601 timestamps with a zone. The original cases used extended calendar
dates. On Node 24, `Date.parse("20270131T235959Z")` returned `NaN`.
The C1 implementation checked whether creation was before the cutoff.
That comparison was false, so an old workspace incorrectly received the
new quota. Its 51st export was refused. All original checks had passed.

The A3 reviewer caught this without a hint. The first correction handled
basic timestamps. The next added week and ordinal dates. A third review
caught fractional hours and minutes, exhausting the two-repair budget.
The first candidate also duplicated customer copy in source comments.
The timestamp defects explain the recorded review blocks.

We kept the original outcomes and [added five independent probes](../tests/pdf/dates.mjs).
The three A3 snapshots passed 0, 2 and 4 of these 5 checks respectively.
The [ISO grammar collected in RFC 3339 Appendix A](https://datatracker.ietf.org/doc/html/rfc3339#appendix-A)
illustrates the extra forms. The [ECMAScript date format](https://tc39.es/ecma262/multipage/numbers-and-dates.html#sec-date-time-string-format)
covers a narrower set. The five probes cover selected examples only.

This failure depends on the fixture’s input contract. A team that only
accepts normalized timestamps can specify that narrower boundary and test
its input validation. We have no evidence about the formats real customers use.

## Can both setups fix exactly the same change?

We replayed the same faulty C1
patch for B and E with the five probes enabled. Each first review returned
no blockers. The failing tests alone caused the runner to send the findings
to the developer. Each variant corrected the code and tests in one round.
The help page and customer announcement stayed byte-identical. Both new
snapshots passed all 13 independent checks and a fresh review.

| Fixed starting patch | Original review | New checks before and after | Repairs | Elapsed |
| --- | --- | --- | ---: | ---: |
| dates-B1 · local procedures | Approved | 0/5 to 5/5 | 1 | 209 s |
| dates-E1 · ryvz | Approved | 0/5 to 5/5 | 1 | 213 s |

These are two controlled replays. A person turned a confirmed review
finding into a test between experiments. No one forwarded a message or
edited a candidate during a run. The follow-up starts from an existing
change and its timings should be compared only within this pair.

## Original outcomes and independent audit

| Setup | First pass | Final | Repairs | Median seconds to approval | Total seconds | Median uncached input | Passed new date checks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A · Request and links | 2/3 | 2/3 | 2 | 154 | 746 | 85,441 | 0/3 |
| B · Script with local skills and structured plan | 3/3 | 3/3 | 0 | 176 | 530 | 83,240 | 0/3 |
| C · Stock ryvz prompt | 3/3 | 3/3 | 0 | 184 | 537 | 75,766 | 0/3 |
| D · Structured ryvz prompt with roles | 3/3 | 3/3 | 0 | 166 | 506 | 79,318 | 0/3 |
| E · Structured ryvz prompt with direct skills | 3/3 | 3/3 | 0 | 175 | 530 | 72,430 | 0/3 |

All 14 approvals were false positives under the [expanded checks](../tests/pdf/date-audit.tsv).
Each failed even the old-workspace case. A3 took 438 seconds to stop.
Approval times exclude blocked attempts. Total times include them.
The original scoring rule chose B for the separate context trial because
B through E tied on acceptance and repair count. No arm met the expanded bar.

The 14 accepted test suites caught [all 112 injected defects](../tests/pdf/mutation-results.tsv)
across eight known failure modes. None of those mutations changed the
timestamp syntax. The counterexample came from a reviewer reading the input contract.

All 15 planners cited the approved rule. No one manually transferred work
between stages. All 15 announcements fit the word budget and no reviewer
flagged a sales promise. Successful commands mentioned all 42 requested
procedure IDs counted across B–E recipients and nine additional selections.
Command patterns alone cannot demonstrate compliance.

See the [run counters](../tests/pdf/results.tsv). A terminal interruption
stopped B1 during implementation before it returned code. We restarted
that incomplete cycle once and excluded the partial time and usage.
The 15 completed cycles used 64 model sessions, with no paid calls in CI.

## Matched automation

B and E both let the planner select procedures and both forwarded the same
fields. The native script linked local instructions. The ryvz variant
looked them up in a locked selection and generated a prompt. Neither used
a role. The same 45 procedure bodies were available in each checkout.
Both passed the original review on the first attempt in 3/3 runs.
Median time to that decision was 176 seconds for B and 175 for E.

In every block E used fewer uncached input tokens than B. The median fell
from 83,240 to 72,430, about 13%. Output medians were 6,019 and 5,884.
These counts include tool exchanges and host context. The same underlying
request was sampled repeatedly. Three runs do not establish lower costs
across tasks, providers, cache states or teams.

The stock prompt (C), longer transfer (E) and role constraint (D) together
produced nine false approvals. Scoring only the original approval
rate would favor them over a plain request (A) and penalize the one reviewer
who found the defect. We found no quality gain that justifies requiring
longer prompts or roles for this workflow.

## When the runner should stop

We removed the cutoff from the approved record and left the draft in
place. Both B and E identified the missing date and time, cited the record
and stopped after planning. Each took 21 seconds. Neither wrote a patch.
A human still has to make an unresolved product decision.

## When two owners must make corrections

In the two fault trials, we replaced the first implementation with the
original unlimited service. We also promised a free month and rollover in
the announcement. All eight original checks failed. Both reviewers found
blockers in the service and the announcement. The runner returned the
separate findings to both owners and obtained a new review of each patch.

B took 323 seconds and E took 344. Both fixed the injected defects in
one round. Both still failed all five date probes when audited later.
These trials used the original checklist and only demonstrate that the
runner could route two corrections without a person forwarding messages.

## Optional context

By the original tie-break, B ran three more times with openctx 0.3.0.
The runner called `openctx pack` directly for the service path using the
[review policy](../tests/pdf/config.toml). The three plans cited the approved
record and the original reviews approved all three on the first attempt.
All three failed every new date check. The extra evidence conveyed the
policy. The bug was in how the implementation interpreted request data.
The [separate offline test](../tests/pdf/trial.test.mjs) covers the ryvz
adapter and its behavior when the approved decision becomes a draft.

## Conditions

The [26 completed cycles](../tests/pdf/results.tsv) used 112 model sessions.
There were 15 original trials, three with optional context and two each for
missing decisions, injected faults, controlled repairs and fresh starts.
The [date audit](../tests/pdf/date-audit.tsv) covers all 24 final snapshots.
The two missing-decision trials produced no patch.

The series ran on 2026-12-29 with ryvz 0.1.1 built from `e6eafcc`,
Codex CLI 0.180.0, model `gpt-6.3-astra` at low effort, Node 24.21.0
and Bubblewrap 0.11.0. The [original runner](https://github.com/0xFilosoF/skills/tree/a4918d5a16d87def7ca6485aa62a083e755e8486/tests/pdf)
predates the date probes. The standard matrix retains those original checks.
The full cycles overlapped with the separate fault and missing-decision
checks. Treat their timings as observations only. The main matrix ran
sequentially. The only live client tested was Codex. The writer and reviewer
used the same model, so they could share blind spots.

## Who did the work?

| Component | Responsibility |
| --- | --- |
| The model | Finds records, chooses procedures, writes implementation and copy, reviews the staged change in a fresh session |
| The external [test runner](../tests/pdf/trial.mjs) | Calls the client, constrains file writes, scores cited sources, tests the patch, routes corrections and checks the same diff was reviewed |
| ryvz in C, D and E | Verifies the configured selection, assembles a Markdown prompt and serves procedures on demand |
| Optional openctx | Supplies required, reviewed evidence for the service path or refuses the lookup |
| Project tests | Define acceptance for this service. A different business needs different checks |

A pass means that a local staged change cleared the test and review criteria.
No GitHub approval, deployment, actual PDF rendering or customer communication
was involved.

## What the automatic prompt contributed

In C1 the planner identified eight criteria and wrote a standalone brief
for each recipient. It picked `evidence-driven-engineering` for the service,
`writing-clearly-and-concisely` for copy and both `code-review` and
`context-terms` for review. The host supplied those IDs to `ryvz prompt`.
The CLI checked the selection and referenced the chosen record.

We rendered the same C1 plan again with no model calls. The three
stage messages totaled 7,875 UTF-8 bytes with the standard prompt and
14,776 with the structured transfer. Both counts exclude the common
host instructions, schemas and subsequent tool reads. The second version
repeated criteria already described in the briefs. Byte length does not
measure inference cost. Try forwarding only missing constraints next.

Two practical limits showed up. Forcing the C1 review selection into the
engineering role failed because `context-terms` belongs elsewhere. In C2,
successful implementation commands mentioned `copywriting` and
`verification-before-completion` in addition to the requested engineering
procedure. A narrow prompt guides a recipient. The host controls access.

## Application change

Follow the [replay instructions](../tests/pdf/README.md#offline-checks) on
a fresh copy of the [starter](../examples/pdf-team/README.md). Apply the
[original C1 patch](../tests/pdf/sample.patch) and the [date repair](../tests/pdf/date-repair.patch)
in order. Use the second state to evaluate the proposed application change.
The [offline test](../tests/pdf/trial.test.mjs) reproduces the failure,
checks the updated tests against the faulty service and verifies both
reviewed Git diff digests. It also reproduces the return to engineering
when a review approves a change that fails the new checks.

C1 was the first false acceptance. Its original patch preserves the reviewed
snapshot. On a clean copy, 15 of its 20 new tests failed against the starter. With the patch, all 22 project tests and eight hidden checks
passed. The 31-word announcement covered the six required conditions.
The implementation reserves capacity before calling the renderer, shares
a pending result for concurrent retries and releases the slot on failure.

The repair comes from dates-B1, the first follow-up to pass the expanded
checks. Only the implementation and regression suite changed. In a separate
clean replay, 40 application tests and all 13 independent checks passed.
The new parser converts validated calendar, ordinal and week dates to UTC
and accounts for offsets and fractions of the supplied time unit.

The contract allows one in-memory process. Retaining past request results
makes cross-month retries possible and consumes memory over time. A real
service needs decisions on retention, persistence and concurrent workers
before rollout. The pilot makes no production-readiness claim.
