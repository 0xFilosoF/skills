# ryvz 0.2.0-rc.2 — quality checks and task orchestration

**Proposed specification** · Baseline [0.2.0-rc.1 at 8b58751](https://github.com/0xFilosoF/skills/commit/8b587516622e2a25535f02f68cd455cfd095928d) · Local CLI, opt-in flow plan v2

## 1. Product decision

A team should be able to give an agent one brief, reuse its existing rules
and tests, and know **which requirements passed on the exact work it is
about to deliver**. A failed requirement should reach the author who can
fix it. An unanswered business question should reach the person who owns
the decision.

The unit of adoption is a project with an existing acceptance process.
A maintainer defines the plan and checks once. The host can draft a plan
from a brief and the locked catalog. The maintainer reviews the choices
before the first run. A subsequent brief can enter the same plan as a
versioned input. Keep the model, editor, workspace tool and openctx optional.

**Example of success.** Two authors draft the FAQ and box office rule
in parallel. The checker returns the FAQ alone. After the repair it checks
both texts again. Only then does the reviewer see the package. That path
takes three author calls, two checker calls and one review. An unchanged
rerun starts zero workers.

**A project is ready for one-brief use** when a second operator can pick
the reviewed plan, start a new flow, supply the brief through `flow set`
and reach an accepted package or a specific decision request without
manually forwarding work. The entry skill should use `index`, `role` and
`bundle` to propose the smallest relevant selection. Reuse an approved
plan when one fits. Otherwise draft a plan, list uncovered requirements
and run `validate` before asking for review. Never invent passing tests.

### Where RC1 stops

The [current flow](flow.md) already schedules parallel work, rejects stale
writes, propagates changes, routes explicit returns and verifies exported
bytes. Reuse its dependency graph, locks, dispatcher and receipt format.

| Observed on RC1 | Required outcome in a v2 flow |
| --- | --- |
| With the [FAQ plan](../examples/flow/faq.toml), manually submit a 30-day FAQ, a 14-day policy and `{"value":{"approved":true}}`. Both `check` and `verify` succeed. The supplied adapter catches the contradiction when invoked. | The mandatory window check runs through a trusted checker. A reviewer cannot substitute a boolean for that run. |
| Changing the checker leaves the previous approval current unless its files are declared in `watch`. Adding the missing watch reopens review. | Declare test sources for each check. A changed suite invalidates its evidence and dependent approval. |
| Two separate `run --attempts 1` invocations repeat the same failed correction. | Persist a limit on requested repairs across restarts. Explain what must change before resuming. |
| The [PDF adapter](../tests/flow/adapter.mjs) knows the exact recipient IDs, invokes tests and supplies a count of 13. | The project owns the tests. The CLI requires results for named cases and handles routing, currency and completion for any domain. |

The [first study](pdf-trial.md#original-outcomes-and-independent-audit)
found that all 14 original approvals failed an expanded test suite.
The [parallel study](team-trial.md#comparison) reached 13/13 with both
native skills and ryvz. The [combined trial](flow-trial.md) exercised the
new CLI without a matched control. These results justify testing this
design. They do not establish that ryvz improves a model's judgment.

## 2. P0 — the acceptance contract

### One plan, three responsibilities

- **Author tasks** use existing roles, bundles, individual skills and
  prerequisites. Each deliverable has one owner. A narrow skill selection
  stays valid inside a broader role.
- **Checks** are graph nodes run by a separate project checker. They
  consume named decisions and candidates. They require no role, prompt,
  skill or model. They never author deliverables.
- **Final review** is a named ordinary task with a positive `accept`
  predicate. It receives passing evidence and the candidate values.
  It can still return a contradiction or an uncovered case. It cannot
  override a failed check.

The proposed plan adapts the theatre example. The checker and worker in
the commands below are new v2 fixtures to deliver.
A reusable plan carries the brief in `inputs` so that a new request has
a revision. Keep changeable facts out of the common goal.

```toml
version = 2
goal = "Prepare consistent customer and box office instructions."
final = "review"
max_repairs = 2

[inputs]
brief = "Update the Lyric Theatre refund policy. Do not publish."
days = 14

[tasks.faq]
instruction = "Write the customer FAQ."
role = "marketing"
skills = ["writing-clearly-and-concisely"]
needs = ["brief", "days"]
artifacts = { text = "help/refunds.md" }

[tasks.policy]
instruction = "Write the box office rule."
role = "product"
skills = ["prioritize-assumptions"]
needs = ["brief", "days"]
artifacts = { text = "box-office.txt" }

[checks.refunds]
needs = ["days", "faq", "policy"]
watch = ["qa/refunds.mjs"]
cases = { customer-window = "faq", staff-window = "policy" }

[tasks.review]
instruction = "Check that both documents agree and match the brief."
role = "engineering"
bundles = ["review"]
needs = ["brief", "days", "faq", "policy", "refunds"]
accept = { approved = true }
```

`ryvz flow validate --plan FILE` must use the same validation as `start`.
Print the resolved graph, expanded skills, case IDs, owners and uncovered
outputs as JSON. Run no workers and create no flow state. Preserve RC1
source and optional evidence checks. Refuse an invalid plan before work.

For v2, use one namespace for decisions, tasks and checks. Apply the RC1
node limit to tasks and checks together. Require a nonempty check set,
unique case IDs per check and a nonempty list of watched test sources.
Each case targets one direct author dependency. Each exported file owner
must have at least one case. Require the final task to depend directly on
every check and every deliverable owner. It produces no files. Reject cycles,
unknown owners, nodes outside the final dependency chain and a missing
final predicate. Structural coverage cannot establish test quality.

### Provisional command sequence

```sh
ryvz flow validate --plan tickets.toml
ryvz flow start tickets --plan tickets.toml
ryvz flow run tickets --jobs 2 --checker node --checker-arg qa/refunds.mjs -- node work.mjs
ryvz flow status tickets
ryvz flow report tickets
# Obtain the reviewed ID from a trusted record before export.
ryvz flow check tickets --require-plan tickets.toml --expect "${SNAPSHOT:?}" --export ready > receipt.json
ryvz flow verify --root ready --expect "$SNAPSHOT" < receipt.json
```

The operator obtains `SNAPSHOT` from the completed run and pins it in a
trusted review record before export. CI supplies the reviewed plan from a
trusted checkout. `--require-plan` requires v2 and matches the exact plan
bytes saved at start, including the original input defaults. `set` changes
the live input revisions separately. A modified plan requires a new flow.

### Checker boundary

Preserve the worker after `--`. Require an explicit `--checker PROGRAM`
and repeatable literal `--checker-arg ARG` on every v2 run. Only the host
chooses executables. Plans, replies, skills and hooks cannot launch commands.
For manual authors, `flow run NAME --checks-only --checker …` omits the
worker command. It runs ready checks and stops when the next step requires
an author or reviewer. It returns success for a clean handoff, even if the
flow is incomplete. Only `check` establishes acceptance. Reject manual
`submit` for check nodes, including a replayed successful checker reply.

The dispatcher sends the checker one JSON packet on stdin with check ID,
case IDs, current `inputs` in RC1 form, declared artifact paths and exact
candidate text, plus a digest of those inputs and artifacts. No answer key,
expected verdict, credentials or private transcript belongs in a model
prompt. A checker that runs generated code must isolate it, as in the
[existing test fixture](../tests/pdf/fixture.mjs). The CLI supplies no sandbox.

A completed check exits zero and writes one JSON object. Example for the
first pass of the theatre case follows.

```json
{"cases":{"customer-window":{"status":"fail","reason":"FAQ says 30 days. The approved period is 14."},"staff-window":{"status":"pass"}}}
```

Require each declared ID exactly once, with `status` equal to `pass` or
`fail`. A failure requires a nonempty `reason`. Use the strict RC1 JSON
reader and size limits. Reject skipped, missing, duplicate or
unexpected cases. A timeout, malformed output, unavailable tool or nonzero
exit is an execution error. Preserve valid work and stop new dispatches. Exit 1.
Never send an infrastructure failure to an author as a product defect.

The dispatcher binds the result to the original read, never to an ID
asserted by the model. Record the check ID, case outcomes, input revisions,
artifact hashes, watched source digests and checker identity. Pin the
resolved checker executable digest and argument vector on the first v2
run. Refuse a different binding on resume. Require the project checker
script and its test sources in `watch` when using an interpreter. Recheck
their hashes before committing the result and during source acceptance.
Changing a watched test reopens that check and review.
A different runner requires a new flow. Toolchain dependencies outside
the declared inputs remain the host's responsibility.

## 3. P0 — orchestration and recovery

Reuse the existing optimistic submission path for workers and checks.
Do expensive work outside the state lock. Rebuild the dependency view under
the writer lock before accepting either a pass or a finding. Persist state,
evidence and counters together.

| Event | Dispatcher action | What stays valid |
| --- | --- | --- |
| All named cases pass | Publish the check revision and make its evidence available downstream. | Unrelated results and still-current checks. |
| One or more cases fail | Group findings by the owners in `cases`. Return all affected tasks in one transaction. Run checks again on repaired work. | Other independent authors. |
| Reviewer returns work | Reuse RC1 `return` for direct author dependencies. Reopen their checks and review. | Checks whose basis is unchanged. |
| A decision changes during a check | Discard the outdated pass or failure. Recompute the affected branch. | Other branches and the repair allowance. |
| An author lacks a business decision | Record `{"blocked":{"input":"days","reason":"Two approved records disagree."}}`. Require a direct input and a reason. Pause that branch. | Independent tasks may finish. |
| Repair limit reached | Record the unresolved cases and owner. Hold the affected branch. | Completed independent work and the last diagnostics. |
| Process stops or checker fails | Leave uncommitted results pending. Resume from persisted state with the same checker. | All current commits and repair counters. |

Use `max_repairs` per author, default 2, range 0–10. Count one granted
return per owner per transaction, including reviewer returns. Concurrent
findings against an obsolete revision are stale. A third failed review
after two repairs must block acceptance. If any target is exhausted, hold
the whole return together and publish none of it. Retain the RC1
`--attempts` limit per invocation as a separate execution safeguard.

A new revision of a named missing input clears its decision hold. Key
the repair count to the author's dependency basis, excluding the author's
own output and review messages. A new basis starts a fresh allowance.
A repair hold can be cleared only by a real change to that basis or
`flow retry NAME TASK --revision N --reason TEXT` against the current
hold revision. A retry grants one extra repair for that owner and records
the override. It never grants approval. For a held group, dispatch the
return once every exhausted target has an allowance. An ordinary restart
or unchanged `set` cannot clear a hold. Once runnable work drains, a held
flow exits 1 with remediation in `status`. No busy loop.

### Evidence for people and CI

- Extend v2 `status` with held tasks, hold revisions, reason codes, repair
  counts and pending checks. Show the next action without printing private values.
  A completed run keeps the existing `snapshot` and `events` fields.
- `flow report NAME` returns JSON even for incomplete work. Include plan
  digest, current decisions by revision, case IDs, responsible tasks,
  evidence revisions, affected file hashes, returns, stale counts,
  overrides and the final snapshot if accepted. Omit raw prompts, inputs,
  commands, findings and generated files. Keep detailed reasons local
  to the assigned task. Store counters and the latest outcome per case
  within the existing state limit.
- Block `check`, pinned reads and export until all current checks pass,
  no holds remain and final review succeeds. Include the v2 contract and
  accepted evidence in the context digest. Keep the portable v1 receipt
  format and existing four-file fixture compatible.
- Verify delivered files against a separately trusted snapshot in a clean
  checkout. Immediately before a release, run `check --require-plan …
  --expect …` again at the source. If the source is unavailable, CI must
  withhold release. Offline verification alone proves byte equality.

Assume cooperative local clients, a trusted checker and a reviewed plan.
A checker can itself be wrong. Local hashes do not authenticate a person,
prevent edits by a privileged operator or prove independent human approval.
Keep the [existing trust boundaries](adr/0004-shared-context.md).

## 4. Acceptance tests and product evaluation

### RC2 engineering gate

These scenarios must run offline in disposable projects. Use a second,
independent evaluator to score exported results. Keep model access out of CI.

| ID | Scenario | Required observation |
| --- | --- | --- |
| Q1 | Replay the 30/14-day mismatch. Submit a raw `approved=true` or fake a check through the worker. | No snapshot or export. Only the FAQ author repeats. Both documents say 14 before review passes. |
| Q2 | Change a watched test after acceptance. Then change one byte in the exported FAQ. | The original source approval becomes invalid. The receiver separately rejects the changed file. |
| Q3 | Fail a code case and a copy case together. Include multiple findings for one owner. | Both owners receive their own findings once. No unrelated task repeats. |
| Q4 | Change C-17 to C-18 while two replies and an old check are running. Repeat with a late failure. | C retains the quota, only A and E can be contacted. Neither stale outcome can approve or reopen corrected work. |
| Q5 | Supply partial, duplicate or invented cases, crash the checker, then resume. | No false pass, no charged repair, current work reused. A different checker binding fails. |
| Q6 | Two unsuccessful repairs, restart, retry with a stale revision, then grant one valid retry. | Hold survives the restart. Only the valid override allows one more repair. |
| Q7 | Missing cutoff with another independent task ready. Set a real decision and resume. | No guessed cutoff. Independent task finishes once. Only affected tasks resume. |
| Q8 | Replace the reviewed plan with v1 or remove one mandatory case. Present an old receipt after a new decision. | Pinned source check fails in every case. The unchanged historical package still verifies offline. |
| Q9 | Eight simultaneous writes, interruption during save, stale feedback and an older v1 flow. | One winner, readable state, current feedback only, unchanged v1 semantics. |
| Q10 | Replay the [PDF regression](../tests/flow/README.md) with and without openctx. | Name all 13 cases and reject a count-only reply. The recorded application still passes 20 tests and 13 independent checks. Draft or missing required policy blocks the enabled variant. |

Run Q10's optional integration with the pinned openctx build. Match the
original contract without openctx using approved Markdown. Run all plain
cases without hooks, a model, Rift or an external knowledge service.

### Does the CLI improve final quality?

Measure two questions separately. Can a team get a better result from one
brief? Given the same tools and corrective opportunities, does the CLI add
anything beyond a good project script?

| Track | Variants |
| --- | --- |
| Natural use | A. Brief and project docs only. B. A plus `AGENTS.md`. C. B plus local skills. D. The same catalog with ryvz selection and `prompt`. Allow the same native tools and delegation in all four. |
| Matched orchestration | E. Project runner and local skills. F. RC1 flow and the same adapter logic. G. RC2 with mandatory checks. Keep workers, source materials, cases, feedback, parallelism and repair opportunities equal. |

Run both tracks on two distinct pinned model IDs, the strongest available
and a smaller model. Record the IDs, reasoning settings and client builds.
Lower effort on one model cannot substitute for a second model. If only
one is available, mark the cross-model question unanswered. Disable
ambient instructions, personal skills, hooks and prior sessions in the
clean baseline. Isolate repositories so the baseline cannot discover
the skill catalog or answer keys.

Use the PDF change, a price and consent amendment, and a previously unseen
stock reservation task with two warehouses, concurrent cancellations and
a customer notice. Freeze inputs, change triggers and a hidden evaluation
suite before sampling. For the amendment, deliver the same update through
the shared project record immediately after each variant first reads the
old list. Log who saw each revision. Record unreached triggers. Use three
randomized paired repeats per task and model. The full screening matrix is
126 task runs, separate from CI and subject to an explicit live-run budget.
Do not recycle model answers between variants. Score the same final
deliverables blind and retain failures and holds in the denominator.

1. Primary outcome is the fraction of all starts with a complete deliverable,
   no critical defect and a pass on the independent evaluation. Report false
   approvals, justified holds, unnecessary holds and incomplete runs separately.
2. A wrong charge, disallowed contact, quota applied to a protected customer
   or acceptance of a superseded decision fails the run regardless of score.
3. For diagnosis, score requirements 30, hidden correctness 25, architecture
   and maintainability 15, response to changes 15, regression tests 10 and
   consistency of documentation 5. Use fixed checklist items per category.
   Blind reviewers resolve subjective disagreements against the rubric.
4. Compare G against A for the total workflow and against E and F for the
   added CLI behavior. Compare C against B for local skills and D against C
   for selection. Compare each model against itself first. Then compare
   smaller-model G against stronger-model A. Report paired
   wins, ties and losses by task and model. Report time and tokens separately.
   Never substitute review votes or a count of tests for independent scoring.

A clean engineering gate permits an experimental candidate. A claim of
better model output requires separate evidence. If G ties E, report parity
and assess reuse in a second project. If G cuts false approvals by blocking
valid tasks, report both changes. If G is worse, publish the counterexamples
and stop expanding orchestration until the regression is understood.

## 5. Delivery order and release boundary

| Order | Change | Exit condition |
| --- | --- | --- |
| PR 1 | Freeze the RC1 counterexample, v1 compatibility fixtures and external scoring rubric. Add v2 graph validation and a proposed plan example. | Invalid graphs fail before any worker starts. v2 execution remains disabled until enforcement lands. |
| PR 2 | Implement checker dispatch, evidence binding, targeted corrections, holds, recovery, reporting and pinned acceptance. | Q1–Q9 pass, including interrupted runs. Existing v1 plans, state and receipts remain usable. |
| PR 3 | Move the FAQ and PDF use cases to opt-in v2 examples. Update the entry skill, guide, ADR, CI example, release smoke test and comparison harness. | Q10 and existing verification pass. An independent project can reproduce the FAQ using just the CLI, project checker and worker. |

Keep implementation in the Rust CLI and use existing Node fixtures for
tests. Preserve both manifest schemas, skill format, `ryvz.lock`, prompt
behavior and the status-only hook. Never migrate an active v1 flow in
place. Start a new named v2 flow. Roll back by returning to the v1 plan
in a separate flow. Old binaries must refuse v2 state.

Update package, lock and plugin versions together only in the candidate
cut. Follow the [release checklist](release.md) from a clean checkout.
Verify the archive installs and the installed binary runs the negative
FAQ case. Keep notes under Unreleased until a separate release decision.

**P1 after the candidate.** Trial the same checker protocol with a second
team's own skill and existing CI. Measure setup changes, missed defects and
false stops. Evaluate a reusable bundle-to-check mapping only after repeated
use reveals a stable interface. Test separating eligibility from final
contact permission to reduce obsolete work without weakening acceptance.

**Deferred.** Distributed locks, workspace provisioning, identity and
signatures, model routing, reviewer quorums, automatic publishing and a new
skill standard. Keep these out of the RC2 acceptance path.
