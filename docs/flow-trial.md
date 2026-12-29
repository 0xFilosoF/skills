# Can the team still ship after a decision changes?

**Yes, in this controlled task.** In all three live runs the team removed
a customer from the launch list while keeping their product entitlement,
fixed a defect that could affect existing customers and delivered a
reviewed application. A person supplied no intermediate handoffs. The
first two runs used ordinary Markdown. The third also required a matching
openctx policy.

[Reproduce the run](../tests/flow/README.md) · [Inspect the application
patch](../tests/flow/accepted.patch) · [Read the attempt log](../tests/flow/runs.tsv)
· [Try the CLI on a different problem](flow.md#try-it-in-a-minute)

## What the team needed

The [brief](../examples/pdf-team/task.txt) asks for 50 PDF exports for
new Team workspaces, tests, help and a short announcement. The approved
product record establishes the cutoff, UTC reset and retry rules. A
conflicting sales proposal remains in the project.

The [first study](pdf-trial.md) showed that a reviewer could miss a
customer-impacting date error. The [second](team-trial.md) caught a
customer reply based on a superseded invoice. We combined those hazards
in one launch. The authors shared one controlling project through CLI
packets. No private conversation was shared.

| Task | Team guidance | What moves to the next step |
| --- | --- | --- |
| Rules | Context and `context-terms` | Approved operating rules with their source |
| Code | Engineering and `evidence-driven-engineering` | Service and regression tests |
| Copy | Marketing and the publishing bundle | English help and a Russian announcement |
| Accounts | Product and `cohort-analysis` | Eligible workspaces and permitted contacts kept separate |
| Campaign | Marketing and `launch` | Recipient list and exclusions |
| Support | Marketing and `writing-clearly-and-concisely` | What B and C get, and whether to contact them |
| QA | Guided implementation and the delivery bundle | Executable checks, repair requests or a digest of the passing package |
| Review | Engineering and the review bundle | Findings for owners or approval of the tested package |

The [plan](../examples/flow/pdf.toml), adapters, source paths and project
checks were prepared in advance. The CLI did not invent this process from
a sentence. Each model call was a fresh session. QA was a deterministic
program. The role and bundle selections supplied the procedures. The
CLI scheduled the work, checked revisions and routed corrections.

## What happened on the last run

1. After the approved rules arrived, code, copy and account analysis ran
   concurrently. A, B, C and E were covered. B had opted out of email.
   Campaign and support both read the first account result.
2. At 38.766 seconds, the controller changed C-17 to C-18. C was still
   covered by the quota but could no longer be contacted. We deliberately
   synchronized the amendment with two open tasks. Both first answers
   still allowed contact with C. The CLI rejected both, retained them as
   drafts and scheduled the affected work. Both revised answers used C-18.
   Only **A and E** remained on the list. No emails were sent.
3. At 81 seconds QA ran the proposed implementation and found five
   failures involving ISO date representations. It returned the findings
   to engineering. The approved rules, announcement and recipient work
   remained current. Engineering replaced its implementation and tests.
   QA reran and all 13 independent checks passed.
4. A separate reviewer checked the implementation, tests, six conditions
   in the announcement and current recipients. The adapter matched the
   quoted source and test lines and checked the reviewed package digest.
   The CLI required `independentChecks = 13` and `decision = "GO"`,
   exported four text files and verified them in a separate directory.
   The resulting patch passed **20 application tests and 13 independent
   checks** in a clean replay. The announcement had 31 words.

## Results and cost

| Live run | Evidence | Elapsed | Peak workers | Uncached input tokens | Output tokens | Result |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| 1 | Markdown | 181.904 s | 3 | 208,627 | 9,240 | GO |
| 2 | Markdown, stronger review | 175.764 s | 3 | 198,751 | 9,103 | GO |
| 3 | Markdown and openctx 0.3.0 | 183.988 s | 3 | 209,517 | 9,229 | GO |

Each run used 13 dispatches, including 11 model calls and two QA calls.
Each had two rejected stale replies, one review cycle through engineering
and a passing final review. The first reviewer supplied a digest as
supporting evidence. We tightened the review contract to require checkable
quotations and explanations. The third run also exercised explicit
acceptance fields and export. These runs differ in protocol. Their times
do not establish the performance impact of openctx or any model advantage.

The three C-17 calls in the last run used **50,503 uncached input tokens**
before their results became obsolete, about 24% of that run's uncached
input. The CLI avoided further use of those results. It did not refund
that work. Separating slow-changing eligibility from permission to send,
or delaying expensive work until a decision settles, is worth testing.

Elapsed time covers setup through dispatcher completion. Standalone replay
and transfer checks follow it. Model usage comes from Codex turn reports
and includes host overhead. The runs used Node 24.21.0, Codex CLI 0.180.0,
`gpt-6.3-astra` at low effort and bubblewrap 0.11.0. No prompts, customer
records, credentials or private state are required for offline verification.

## What transfers to another project

The local [FAQ example](../examples/flow/faq.toml) uses two writers and
a programmatic reviewer without a model or openctx. A changed venue
reopens the FAQ and review while preserving the box office rule. A
separate tester also applied the protocol to a flower shop. The receiving
checkout could reject a one-byte edit without any private project state.

Two independent agents used the same CLI to review ryvz itself. Changing
the candidate revision invalidated their earlier findings and a pending
release decision. Their tests uncovered mixed-version file reads, numeric
rounding, unreadable nested input and ambiguous duplicate verdicts. The
candidate now rechecks watched files, validates the next state before
replacement and refuses ambiguous values. Eight writers racing on one
read produced one accepted answer and seven rejected submissions.

The [Rift integration](team-trial.md#where-rift-fits) used two isolated
checkouts with the same controlling project. It also rejected an old reply
when the shared openctx definition changed. Rift, hooks and openctx remain
optional.

## Decision

Use the CLI when independent clients need to agree on what was reviewed
and detect when it has gone stale. Keep the team's domain tests and
authorization in its own tools. A single user editing a stable document
may need only a skill. The historical comparison showed that plain
instructions and a capable project runner can also succeed.

These are synthetic cases. The application stores quota and request state
in one process. It has no production retention, persistence or multi-worker
guarantee. The CLI coordinates cooperating processes on a local filesystem.
File receipts require a separately trusted snapshot. No agent identity,
approval signature or guarantee of safe deployment is implied. The next
[adoption check](business-checks.md#next-priorities) needs an existing
team and its own test suite.
