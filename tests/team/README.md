# Replay the shared-context trial

The [results](../../docs/team-trial.md) compare one team using plain
procedures with one using ryvz. Each run has its own journal. Its eight
roles read and write through a local client. The fixture never contacts
customers or a billing provider.

## Offline verification

Use Node.js 24 and a checkout with the [pinned sources](../../CONTRIBUTING.md).
From the repository root, run the following commands.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
node --test tests/team/team.test.mjs
node tests/team/report.mjs
```

The test reconstructs the journal, checks all read receipts, rejects old
answers, checks both sets of invoice amounts and compares procedure
digests. The report uses the [four synthetic journals](runs/). They
contain submitted work and counters. They omit raw client transcripts,
command output, authentication and private project files.

To execute the four submitted implementations and their tests, use a
disposable Linux machine with unprivileged user namespaces and Bubblewrap.

```sh
node tests/team/report.mjs --replay
```

This optional command runs generated JavaScript with no network, an
empty environment and read-only mounts for code and system libraries.
The [host](invoice.mjs) checks the function at four different prices
and verifies the two recorded invoices per run. CI only reads the results
and exercises the controller with scripted workers.

## How to read the comparison

- `native` provides the assigned SKILL.md. `ryvz` uses minimal installation,
  a fixed role and a focused prompt. The model, tools, job and approval
  checks are the same within each pair. The participants have prescribed
  responsibilities. No model is asked to invent a staffing plan.
- In the first pair, four additional sessions handle revisions. In the
  `stay-` pair each participant retains its own conversation. Seats start
  when their inputs arrive. Each sees a projection of the same ledger.
  The first read also delivers the procedure and records the byte digest.
- The [case](case.mjs) separates the private inputs. The [client](client.mjs)
  sends a read, wait or submission request from a private workspace. The
  [host](run.mjs) assigns identity from that workspace and processes
  requests in one event loop. There is one [board](board.mjs) per run.
  A worker cannot specify another author's key in a submission.
- The host pins the first marketing and support reads to C-17. It releases
  both responses only after the second read has triggered C-18. Each
  receipt keeps the versions the writer saw. Newer versions invalidate
  dependent work transitively. The first submissions are preserved as
  stale proposals. This deliberately induces two collisions to measure
  recovery. It says nothing about spontaneous conflict rates.
- `rebillMs` runs from the amendment to corrected invoices.
  `possibleMismatchMs` measures the time from the later of a stale support
  submission and corrected billing to the corrected support answer. This
  is a hypothetical exposure interval if each write became visible
  immediately. No customer saw a wrong balance.
- `delivered` counts host-provided procedures in the second pair.
  `skillCommands` counts sessions whose successful command text mentioned
  the assigned file or read command. The first pair used command discovery
  only. Neither metric measures comprehension.
- The [13 checks](report.mjs) cover the participants, metering, the analyst's
  boundary case, both rosters and quotes, stale replies, actual amounts,
  campaign audience and length, support totals, release and concurrency.
  The reviewer judges the prose. The test only scores structured fields
  and selected properties. A GO is an observed decision about a fixture.

The journal is in process. There is no crash recovery, distributed locking,
tenant isolation or production permission model. The projected views are
for relevance. They are not an authorization boundary.

## Optional live runs

**These commands consume model usage.** Use an authenticated OpenAI
Codex CLI on a disposable Linux host with the prerequisites above. Only
use reviewed synthetic inputs. Each session gets its own temporary Git
directory with workspace writes enabled. The leaf clients cannot delegate
again. The caller launches them concurrently, records the events and
removes their directories.

Set `CODEX_BIN` to the OpenAI client if it is outside PATH. Set `MODEL`
to change the model and record that change. Output directories must be new.

```sh
set -e
out=$(mktemp -d)
node tests/team/run.mjs --live ryvz "$out/ryvz"
node tests/team/run.mjs --live native "$out/native"
node tests/team/run.mjs --live native "$out/stay-native" --keep
node tests/team/run.mjs --live ryvz "$out/stay-ryvz" --keep
for name in ryvz native stay-native stay-ryvz; do
  node tests/team/report.mjs "$out/$name" --replay
done
```

One run uses 12 sessions or eight with `--keep`. Timing and model decisions
can change. Preserve failed attempts. Inspect the event stream and
`result.json` before sharing any content. The original first pair used the
[initial controller](https://github.com/0xFilosoF/skills/tree/de0310a60898f7e4189926cdfa14d08a05cf9847/tests/team).

## Review the conflicting drafts

The [review control](review.mjs) stops each published `stay-` journal at
the first support submission. For each department it shows the latest
attempt, including the rejected drafts. It strips status labels, history
and later fixes. The offline test checks these inputs and the two recorded
reviews. To request a new review, run one or both commands below. Each
uses one additional model session and requires a new output file.

```sh
out=$(mktemp -d)
node tests/team/review.mjs --live native "$out/native.json"
node tests/team/review.mjs --live ryvz "$out/ryvz.json"
```

## Optional Rift check

Install the [Rift 0.0.13 CLI](https://github.com/anomalyco/rift/releases/tag/v0.0.13),
openctx 0.3.0 and ryvz on PATH. Set `TEAM_TMP` to an existing scratch
directory with copy-on-write support. Use a disposable XFS volume with
reflinks to reproduce the tested setup.

```sh
TEAM_TMP=/path/to/scratch tests/team/rift.sh
```

The script initializes a temporary project and a private registry, creates
two concurrent snapshots with hooks disabled, changes the external
definition and checks both local and shared lookups. It never registers
the caller's checkout. It makes no client calls.
