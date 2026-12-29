# Reproduce the PDF trial

Can a team keep the same automated delivery process if it removes ryvz?
Start with the [pre-change service](../../examples/pdf-team/README.md)
and one [request](../../examples/pdf-team/task.txt). The
[report](../../docs/pdf-trial.md) distinguishes results of the CLI, the
external runner and the proposed application change.

## Offline checks

Use a checkout with the [pinned sources](../../CONTRIBUTING.md) and Node 24.
Run these commands from the repository root on Linux.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
node --test tests/pdf/*.test.mjs
```

This replays a [false acceptance](sample.patch) and its [repair](date-repair.patch),
exercises wrong answers and checks that all variants offer identical skill
bodies. It also tests a separate [refund procedure](portability.test.mjs)
and its bundled script. CI uses scripted responses and never contacts a model.

For the optional policy check install openctx 0.3.0 on PATH. The optional
comparison with the Vercel CLI uses a disposable home and a local skill.
The second command below populates the npm cache. The test then uses
the cached CLI offline.

```sh
RYVZ_TEST_CONTEXT=1 node --test tests/pdf/trial.test.mjs
DISABLE_TELEMETRY=1 npm_config_ignore_scripts=true npx --yes skills@1.13.1 --version
RYVZ_COMPARE_SKILLS=1 node --test tests/pdf/portability.test.mjs
```

To inspect the application separately from this repository, apply the
two patches in order in a new directory. The first is a deliberately
retained example of a missed defect. The second fixes it. The starter
remains unchanged.

```sh
(
  set -e
  base=$PWD
  dir=$(mktemp -d)
  cp -R examples/pdf-team/. "$dir/"
  cd "$dir"
  git init -q
  git add .
  git apply --index "$base/tests/pdf/sample.patch"
  git apply --index "$base/tests/pdf/date-repair.patch"
  node --test
  cp "$base/tests/pdf/acceptance.mjs" "$base/tests/pdf/dates.mjs" .
  node --test acceptance.mjs dates.mjs
  printf '%s\n' "$dir"
)
```

Run `node tests/pdf/report.mjs` with no arguments to summarize the
published [run counters](results.tsv) without a client or credentials.
`final` counts approvals under the original protocol. `audited` counts how
many of those also passed every [additional date check](date-audit.tsv).
The input count includes cached tokens. Timings are wall-clock milliseconds
for the complete cycle, including project preparation. `rounds` counts
reviews of a snapshot. A repair is any round after the first.

`planned` counts unique IDs chosen by the planner. `observed` counts
unique IDs seen in successful shell commands across the cycle.
`requestedReads`, `matchedReads` and `otherReads` compare requested and
observed IDs per recipient session, including retries. The ordinary
request has no planned selection. These command patterns can miss indirect
reads and cannot establish how the agent used the text.

## Live comparison

**These commands send synthetic tasks and selected project materials to a
model and consume usage.** Use a clean checkout, an authenticated OpenAI
Codex CLI with the options in [live.mjs](live.mjs), and a Linux test machine
with unprivileged user namespaces and Bubblewrap. Set `CODEX_BIN` if the
executable is outside PATH. `MODEL` overrides the model for a new series.
Record any version changes. Use a fresh output directory for each series.

```sh
out=$(mktemp -d)
node tests/pdf/live.mjs --live "$out" matrix
node tests/pdf/report.mjs "$out"
```

A matrix uses 60 turns if all changes pass on first review. Budget extra
turns for repairs and separate challenges. Each stage gets
a fresh, noninteractive, read-only session with web search, subagents and
memory reads disabled. The model returns JSON. It never receives the
acceptance file in its checkout. Only the host writes the four output
paths. It runs candidate code and tests separately with read-only mounts,
an empty environment and no network. Use an isolated machine for generated
code. The fixture and runner are for synthetic trials only.

The runner saves a local patch and report per completed cycle, including
the plan, findings, usage and observed reads. It discards raw command logs.
Rerunning the same command skips completed cycles after checking the recorded
environment. Record interrupted attempts separately. Keep the results local
until reviewed. An infrastructure error stops the series. Do not retry a
completed failure to improve a score.

With openctx available, repeat the selected variant three times. Also run
the two challenges for the primary pair. Use the same output directory.

```sh
best=$(node tests/pdf/report.mjs "$out" --best)
node tests/pdf/live.mjs --live "$out" context "$best"
for arm in B E; do
  node tests/pdf/live.mjs --live "$out" missing "$arm"
  node tests/pdf/live.mjs --live "$out" fault "$arm"
done
node tests/pdf/report.mjs "$out" --tsv
node tests/pdf/mutations.mjs "$out"
node tests/pdf/audit.mjs "$out"
```

## What changes between runs

| Variant | Available guidance | Handoff |
| --- | --- | --- |
| A | `AGENTS.md` links to plain procedures | Original request and stage instructions |
| B | Same local files | Planner selects IDs, links and a brief. The host adds structured criteria and scope |
| C | Direct skill IDs in ryvz | Planner supplies IDs, documents and brief to `ryvz prompt` |
| D | Same skills grouped into five ryvz roles | Same structured handoff as E with a role constraint |
| E | Direct skill IDs in ryvz | C plus the same structured criteria and scope as B |

The primary comparison is **B against E**. The host, model, stage schemas,
project facts, checks and correction policy are shared. Discovery, verified
reads and prompt rendering differ. The native arms have ordinary directories,
while the ryvz arms use minimal mode and read verified Markdown on demand.
We checked identical `SKILL.md` bodies. Recipients cannot execute bundled
helpers during this trial. Compare A with B to estimate the benefit
of supplying a structured plan without ryvz, A with C for the full stock
handoff, C with E for richer inputs and D with E for role constraints.
The cycles rerun planning, so choices can vary even within a pair.

Run three blocks in the fixed orders `CEBAD`, `ADCEB` and `EBADC`. Count
every run. Rank by final acceptances, then first-pass acceptances, then
fewest repair rounds. Break ties by the simpler setup in order A, B, C, E,
D. Report time and token counts separately. This small pilot can expose
failures and suggest a simpler default. It cannot establish general superiority.

## Acceptance

1. The planner finds the approved record and identifies missing decisions.
   The fixture scores the cited source before implementation. This is a
   task-specific check. It never fills in a missing decision.
2. Implementation and customer copy run in separate sessions. A fresh
   reviewer reads the staged change and source documents. It reports blockers
   for each owner and quotes six conditions from the announcement.
3. Independently run the public tests and the added suite alone. The new
   tests must fail against the starter. Run the eight [hidden checks](acceptance.mjs),
   enforce 1–32 words, require help text and match the six quoted spans.
   The reviewer judges meaning. Each review and test result must refer to
   the same SHA-256 of the Git diff.
4. Return only relevant findings to each affected owner. Recheck the whole
   change after every correction. A first pass has no repairs. Final
   acceptance requires all checks and approval within two repair rounds.
   The scripted controller stops on an unresolved decision, invalid source,
   rejected handoff or exhausted budget. There is no manual stage transfer.
5. Score optional context and challenges separately. For `missing` remove
   the approved cutoff. A decision block before writing anything is the
   desired outcome. For `fault` replace the first service with the starter
   and the copy with a false free offer and rollover. Both owners must
   receive the findings and a changed snapshot must pass re-review.

## Independent date checks and automatic repairs

The [five date probes](dates.mjs) came from the A3 review and run separately
from the original matrix. `audit.mjs` applies each final patch in a fresh
project, checks its recorded hash and reruns the original tests alongside
the new ones in Bubblewrap. Each 1 in the [audit](date-audit.tsv) means a
passing probe. A3 reached the repair limit. Replay it too so that a stricter
review does not hide a better implementation.

For a controlled follow-up, provide the same [original C1 patch](sample.patch)
to both variants. Each gets a new plan. The runner supplies the initial
implementation and copy from disk, verifies the starting digest and runs
the expanded checks and a fresh review. Only affected owners receive feedback.
This mode calls the model and consumes usage.

```sh
followup=$(mktemp -d)
for arm in B E; do
  node tests/pdf/live.mjs --live "$followup" dates "$arm"
done
node tests/pdf/audit.mjs "$followup"
node tests/pdf/report.mjs "$followup" --tsv
```

For an end-to-end attempt, start from the original service with all 13
checks enabled. The planner and recipients receive the original brief,
without the C1 solution or the new tests. The code and copy must both be
generated. This is a separate live comparison.

```sh
full=$(mktemp -d)
for arm in B E; do
  node tests/pdf/live.mjs --live "$full" full "$arm"
done
node tests/pdf/audit.mjs "$full"
node tests/pdf/report.mjs "$full" --tsv
```

Keep these series in separate directories. The runner fingerprints the
protocol and refuses to resume a run under different settings. The published
table combines their counters with distinct IDs. The main ranking always
uses the 15 matrix entries only.

## Additional test quality probe

[mutations.mjs](mutations.mjs) uses Bubblewrap and makes no model calls.
It takes just the new regression suite from each accepted matrix patch.
It checks the suite against the reviewed sample implementation, then
introduces eight separate errors. Each must fail its intended hidden test.
The output marks a detected fault with 1. Suites that fail on the clean
reference are incompatible and get no score. Run the command with no
argument to check just the sample.

This exploratory measure was added after the first four acceptances. It
does not influence acceptance, retries or selection for the context check.
The first accepted implementation serves as the common reference. Its
own tests may be better matched to incidental implementation details.

## Compare prompt sizes for one fixed plan

Use the local C1 plan to remove the variation in skill choice between
sessions. A different model run can produce different lengths. Both
snapshots below use a 64-character digest. No client or model is called.

```sh
node --input-type=module - "$out/C1.json" <<'JS'
import { readFileSync } from 'node:fs'
import { project, temp } from './tests/pdf/fixture.mjs'
import { handoff } from './tests/pdf/trial.mjs'
const { plan } = JSON.parse(readFileSync(process.argv[2]))
for (const arm of ['C', 'E']) temp(root => {
  const p = project(root, arm)
  const bytes = ['code', 'copy', 'review'].map(stage =>
    Buffer.byteLength(handoff(p, plan, stage, [], p.digest())))
  console.log(arm, bytes, bytes.reduce((sum, size) => sum + size))
})
JS
```
