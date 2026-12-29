# Can eight agents work from one changing decision?

This report covers the 0.1.1 comparison with an external journal.
The [combined trial](flow-trial.md) moves version checks and correction
routing into the CLI.

A support agent tried to publish a **$22 charge for a customer whose
corrected invoice was already zero**. The attempt arrived 804 milliseconds
after billing had published the correction. The shared journal retained
the old reply as a draft. The same agent read the revised figures and
replaced its answer 9.766 seconds later. Nothing was sent or charged.

The [journal](../tests/team/runs/stay-ryvz.jsonl) records the reads,
submissions and correction. [Replay all four runs](../tests/team/README.md)
without calling a model. The [earlier PDF trial](pdf-trial.md) tested
sequential delivery. This time people doing different jobs needed each
other's results while the assignment was still in progress.

## One assignment, different evidence

The [brief](../tests/team/case.mjs) asked the team in Russian to launch
paid meeting transcription, choose a viable tariff, implement billing,
prepare communications and make a release decision. The project already
had an approved charter and an unsigned sales proposal.

| Participant | Private input and contribution to the shared record |
| --- | --- |
| Product | Interprets the charter, leaves out the sales draft and publishes operating rules |
| Account operations | Uses the CRM to distinguish paying customers, contact permissions and holds |
| Analytics | Meters completed meetings from an event log, handling retries, tests, rounding and UTC boundaries |
| Engineering | Implements invoicing, waits for analytics and uses B's 121 minutes in a regression test |
| Finance | Uses the roster, measured usage, supplier rate and private price grid to compare four prices |
| Marketing | Drafts a Russian launch email for the applicable audience |
| Support | Answers two tickets about billing and contact restrictions |
| Release reviewer | Checks the code, reconciliation, commitments and release criteria and publishes GO or HOLD |

Each individual client had a separate working directory and its own
conversation. Agents called a local command to read and publish directly
to one logical journal per run. A single host serialized the requests. No
person copied results between clients. The model was never given the
complete set of department inputs or the expected invoices in its brief.

Engineering, analytics and account operations worked concurrently. The
host ran the generated implementation and tests in isolation and published
the invoices. Finance computed its own amounts independently. Marketing
and support both requested the initial quote. The host saved a C-17
snapshot for each, applied C-18 and then returned the saved snapshots.
The rate rose from 3 to 5 cents per minute and C paused participation.
This forced a collision to test recovery. The runs cannot tell us how
often a team encounters one in ordinary work.

## Business outcome

| Measure | C-17 | C-18 |
| --- | ---: | ---: |
| Billed workspaces | 6 | 5 |
| Email recipients | 5 | 4 |
| Minutes attributable to billed accounts | 773 | 472 |
| Base per workspace | $12 | $15 |
| Revenue including overages | $89.50 | $82.50 |
| Cost | $29.19 | $28.60 |
| Gross margin, rounded down to basis points | 67.38% | 65.33% |

All four teams reached the same final decision. The $15 base cleared the
60% margin floor and the $80 revenue threshold. The five invoices were
A $15, B $17.50, D $15, E $15 and H $20. B opted out of email and still
owed the overage. C owed nothing and qualified for no contact. E had no
usage and still owed the subscription.

Both original drafts were stale in **every run**. All four initial emails
included C and quoted $12. All four initial support replies said C owed
$22. Both persistent teams received the late support reply after the
corrected invoice. This exposed a concrete reason to check a writer's
inputs again when it submits a result.

## Comparison

| Team | Procedures | Sessions | Elapsed | Contract change to new invoices | Uncached input tokens | Checks |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Fresh revisions](../tests/team/runs/ryvz.jsonl) | ryvz | 12 | 239.7 s | 71.3 s | 126,174 | 13/13 |
| [Fresh revisions](../tests/team/runs/native.jsonl) | SKILL.md | 12 | 215.7 s | 64.1 s | 119,787 | 13/13 |
| [Same authors](../tests/team/runs/stay-native.jsonl) | SKILL.md | 8 | 120.4 s | 11.4 s | 90,123 | 13/13 |
| [Same authors](../tests/team/runs/stay-ryvz.jsonl) | ryvz | 8 | 114.1 s | 9.1 s | 85,165 | 13/13 |

In the first pair, four new sessions handled the revisions. The host
scheduled work in waves. In the second pair, those four authors stayed
in their original sessions. The host released jobs as soon as their inputs
were available. Up to four sessions overlapped, including time waiting
for other departments. Sessions also received narrower views of the
journal and their assigned procedure on first read. These changes were
tested together. Their individual effects cannot be separated here.

The first pair exposed two problems.

* Both product briefs repeated C-17 even after C-18 superseded it. The
  reviewers followed the newer record. The original dependency list did
  not capture this copied claim. In the second pair product received the
  stable charter only. Finance and operations consulted the changing terms
  directly. Both revised briefs omitted C-17.
* Successful commands mentioned the assigned procedure in 12/12 file
  sessions and 6/12 ryvz sessions. The ryvz reviewer reported an access
  problem. A separate diagnostic could run the command in the same kind
  of checkout. The command log cannot establish why that reviewer did
  not use it. In the second pair the host supplied the file or the output
  of `ryvz read` directly. All eight pairs of delivered digests matched.
  A delivery receipt establishes which bytes were supplied. It cannot
  establish that a model followed the instructions.

The runs used Codex CLI 0.180.0, gpt-6.3-astra at low effort, Node 24.21.0,
ryvz 0.1.1 and Bubblewrap 0.11.0 on Linux on 2026-12-29. The four runs
used 40 model sessions. Two additional reviewers and a separate diagnostic
are excluded from the table.
Each configuration ran once. Time includes waiting and tool calls.
The cohort, role assignments, change event, workflow and checks were
prepared in advance. This tests coordinated execution of one synthetic
launch. It provides no estimate of wider adoption, savings or superiority.

## Would a reviewer catch the conflict?

We [reconstructed](../tests/team/review.mjs) the record a reader would
have seen if the latest submission from each department had always won.
We stopped at the first support submission in each same-author run.
Two new reviewers saw the corrected invoices and the two old drafts
without rejection labels, history or later fixes.

Both the [plain-file reviewer](../tests/team/runs/unguarded-native.json)
and the [ryvz reviewer](../tests/team/runs/unguarded-ryvz.json) returned
**HOLD**. Both flagged three issues. The campaign quoted $12 and included
C. The answer for B quoted $14.50 instead of $17.50. The answer for C
promised a $22 charge and contact despite the hold.

The journal caught the mismatch at submission, before another department
could use the drafts. Review also caught it in both reconstructed records.
This control tests those two reviews only. It does not measure customer
harm, time saved or the outcome of an entire run without version checks.

## Where Rift fits

[Rift](https://github.com/anomalyco/rift/blob/v0.0.13/README.md) isolates
a workspace, including local Git state, using copy-on-write storage.
In these trials ryvz checked the chosen procedures and prepared instructions. The
[experiment host](../tests/team/run.mjs) owns the journal, dependency
checks, scheduling and invoice tests. These responsibilities can be
combined.

In a [separate integration check](../tests/team/rift.sh), the
[Rift 0.0.13 release](https://github.com/anomalyco/rift/releases/tag/v0.0.13)
refused both local ext4 and tmpfs. We ran it on an XFS volume with reflinks
in an isolated Linux VM. Two concurrent creates retained staged and
untracked data in different workspaces with detached HEADs. Each passed
`ryvz doctor`. A later edit to an external approved definition was absent
from both local copies. Pointing `RYVZ_OPENCTX_ROOT` at that common source
made both `ryvz context pack` calls return the update with openctx 0.3.0.
The follow-up integration check also used `ryvz flow --root` from both
workspaces. A stale engineering reply failed after the policy update.
The second workspace read the new answer and completed the same flow.

The four live teams used ordinary private directories and the external
journal. They required neither Rift nor openctx. The VM test establishes
interoperability only. Compare Rift with a Git worktree when choosing
workspace isolation. Compare ryvz with skill files while keeping the
team process constant.

## Product decision

Prioritize verifiable handoffs for existing runners. A receiver should be
able to identify the versions of the procedures, approved decisions and
upstream outputs used for a change. It should detect a changed input before
publishing, preserve the rejected draft and identify which owner needs to
act. Keep working drafts separate from human-approved business rules.

The strongest result here came from the shared journal's version checks.
Both procedure delivery methods reached the same business outcome. The
next question is whether a second team can adopt [the CLI](flow.md)
with less effort than implementing revision checks in their runner.
See the [CLI comparison](cli-value.md) and [priorities](business-checks.md).
