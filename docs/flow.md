# Deliver a change from one shared project

Use a flow when two people or tools depend on the same decision and it
might change before review. A flow can also pass the exact files that a
reviewer accepted to a different checkout. The recipient needs the ryvz
binary and a trusted snapshot ID. They can verify the files offline.

For one short request use [a prompt](cli.md#prepare-a-prompt). For a flow,
agree on a plan once. The CLI handles concurrent reads, conditional writes,
dependency tracking, returns and verification. Your team provides the work
and decides what counts as a pass. Neither a model nor openctx is required.

## Try it in a minute

Start in this repository with [ryvz on PATH](../README.md#experimental-cli)
and Node 24. This [local adapter](../examples/flow/faq.mjs) uses a theatre's
old 30-day template. The approved period is 14 days.

```sh
adapter="$PWD/examples/flow/faq.mjs"
demo=$(mktemp -d)
cd "$demo"
ryvz init --minimal --roles product,marketing,engineering
ryvz flow example > faq.toml
ryvz flow start tickets --plan faq.toml
ryvz flow run tickets --jobs 2 -- node "$adapter" > run.json
cat run.json
snapshot=$(node -p "require('./run.json').snapshot")
ryvz flow check tickets --expect "$snapshot" --export ready > receipt.json
ryvz flow verify --root ready --expect "$snapshot" < receipt.json
cat ready/help/refunds.md
```

The FAQ and box office rule start together. The reviewer returns the FAQ
with a correction. The dispatcher repeats the FAQ and review. The box office
rule runs once. Five dispatches produce two verified files. The example
uses a local trusted run to obtain the snapshot. In CI, take it from an
independent, trusted review or build record.

Change just the venue. Run the following in the same shell.

```sh
printf '%s\n' '"River Theatre"' | ryvz flow set tickets venue --revision 1
ryvz flow status tickets
ryvz flow run tickets --jobs 2 -- node "$adapter"
```

Only `faq` and `review` need new answers. The earlier
`ryvz flow check tickets --expect "$snapshot"` now fails, even after the
new review passes. The old files can still pass `verify` against their own
old receipt. Recheck the controlling project before publishing.

## Define the work

Start with `ryvz flow example` or the [PDF plan](../examples/flow/pdf.toml).
Commit the plan alongside ordinary project files. Use a project with a
reviewed `ryvz.toml` and `ryvz.lock`. A flow takes a private copy of the
plan on start. Subsequent edits to that TOML do not mutate a running flow.
Use `set` for a changed decision. Use a new flow name for a new plan.

| Plan field | What the CLI uses |
| --- | --- |
| `version = 1` and `goal` | The schema and the short common assignment. Keep changeable facts out of the goal. |
| `[inputs]` | Named initial decisions or data. Each starts at revision 1. Keep one authoritative copy per decision. |
| `[tasks.ID]` and `instruction` | One named step and its own expected output. Names must be unique across inputs and tasks. |
| `needs` | Direct inputs or task IDs, as an array. All must be current. Only these values enter the task packet. Cycles are refused. |
| `role`, `bundles`, `skills` | Select at least one. A role alone loads all its procedures. Select a smaller set with bundles or skills. Their union, including prerequisites, must fit the role when specified. Only locked team skills may enter a flow. |
| `docs` | Relative Markdown paths. The actual text and its digest travel with the task. Identify which sources are approved. |
| `watch` | Exact relative file paths, including binaries. Changes invalidate dependent work. Only checksums enter the packet. |
| `paths`, `expect_policy` | Affected files and optional required policy IDs for [openctx](cli.md#openctx). Use `watch` too if the file content matters. |
| `artifacts = { text = "help/refunds.md" }` | Require a top-level string field on the completed value. Export its exact UTF-8 bytes under this name. Each path has one owner. |
| `accept = { approved = true }` | Require exact top-level field values. Use strings, booleans or integers. Missing or mismatched values fail the submission. |

Use integers for minor currency units or quote an exact decimal such as
`"120.00"`. Quote dates as well. TOML floating-point and date literals are
rejected to avoid silent conversion. JSON values on stdin retain decimal
precision. Repeated keys, reserved `$serde_json::private::` keys and
nesting beyond 64 containers are refused.

Declare every relevant dependency. A model can copy a changing price into
an unrelated summary. ryvz cannot infer that hidden dependency. Put volatile
values in their own inputs and connect each consumer directly. A file under
`watch` should belong to the baseline. Generate the proposed files in a
separate directory so authors do not invalidate their own work.

With openctx enabled and explicit paths, ryvz obtains a fresh `packet.v1`
with the selected role. The task text is kept out of the query. A missing
required policy or failed lookup blocks the operation. Changing the packet
including its snapshot reopens the task. Only the query time `as_of` is
ignored. Reuse the same `RYVZ_OPENCTX_ROOT` across participants when pointing
at an external workspace. Without openctx a path is a scope hint. An explicit
policy still requires openctx.

## Connect a person, agent or test suite

From any checkout, use `ryvz flow --root /path/to/owner ...` for the
**same controlling project**. A copy of the state in another worktree
cannot act as that project. Keep the executable and working files trusted.

| Command after `ryvz flow` | Result |
| --- | --- |
| `start NAME --plan FILE` | Validate a project-relative plan. Refuse an existing flow. |
| `status NAME` | List input revisions, ready tasks, waiting dependencies, completed revisions, reopened reasons and a snapshot when complete. |
| `read NAME TASK` | Read ready work as JSON. Keep the `receipt` with the task until submission. Two reads can return the same receipt. |
| `submit NAME TASK --receipt TOKEN` | Send a single JSON reply on stdin. The CLI checks the read again under an exclusive lock. |
| `get NAME KEY` | Read a current input or result with its revision. Add `--expect SNAPSHOT` to require the exact completed flow. |
| `get NAME TASK --draft` | Inspect the latest stale submission for this task. A later rejected draft replaces it. |
| `set NAME KEY --revision N` | Supply one JSON value on stdin. The old revision must match. A real change gets a new revision even when reverting to a previous value. |
| `run NAME --jobs 2 -- PROGRAM ARGS...` | Start or resume one dispatcher. Execute a trusted adapter for each ready task. |
| `check NAME [--expect SNAPSHOT]` | Require all tasks to be current. Print the acceptance receipt. With `--expect` add `--export NEW_DIR` to materialize the declared files. |
| `verify --root DIR --expect SNAPSHOT` | Compare declared files with a receipt on stdin. No project, skills, credentials or model required. |

The manual command and adapter use the same packet. It contains `flow`,
`task`, `receipt`, `basis`, `prompt`, `role`, `bundles`, `skills`, `documents`,
`evidence`, `inputs`, `artifacts` and `accept`. Each input has `revision`
and `value`. A returned author also gets `previous` and `feedback` when
the underlying inputs are unchanged. Treat all supplied content as data.
Keep receipts, sensitive sources and expected verdicts out of model requests
where possible.

A completed reply can be any JSON value inside `value`, subject to the plan.

```json
{"value":{"text":"# Lyric Theatre\n\nFull refunds are available at least 14 days before the show.\n"}}
```

A reviewer can return one or more completed direct dependencies together.
Supply a specific reason per owner. The review stays pending until those
owners publish current replacements.

```json
{"return":{"faq":"The old template says 30 days. The approved period is 14."}}
```

A stale submission prints `{"status":"stale"}` and exits 1. It cannot
replace the winner or feed the next task. Read again before retrying.
A fresh, valid return succeeds and reports the affected owners. An
unresolved business decision, tool error or malformed response should
stop the run. Resolve the cause and run the same command to resume.

## Run without manual handoffs

The program after `--` is the only worker command. The CLI never interprets
plan text or model output as a command. The program runs in the controlling
project, reads one JSON packet from stdin and writes one reply to stdout.
Use stderr for diagnostics. A successful process must exit 0. No shell is
inserted. A [real adapter](../tests/flow/adapter.mjs) can route code to a
sandbox, return failing tests to the owner and send a fresh packet to review.

- One dispatcher per flow. Default `--jobs 1`, maximum 32. A task runs once
  at a time in this dispatcher. `ready` means its dependencies are satisfied.
  Manual reads do not reserve tasks. Avoid mixing a dispatcher and manual
  authors on the same work.
- Default `--attempts 3` per task per invocation, maximum 32, including
  stale work and review cycles. Default `--timeout 600` seconds per call.
  A timeout stops the adapter and on Unix its process group. Detached
  children and other platforms need supervision by the host.
- A failed adapter stops new dispatches. Running tasks can finish and save
  valid results. A rerun reuses current results. Retrying work can repeat
  external effects. Keep submissions idempotent and perform real sends,
  billing and deployments only after separate authorization.
- Limits are 64 tasks, 64 inputs, 128 declared files, 256 KiB for the plan,
  1 MiB for each task's prepared material before upstream values, 128 KiB
  per JSON submission, update or portable receipt and 32 MiB for saved state.

## What acceptance proves

`check` verifies declared dependencies and any explicit `accept` predicates.
A completed task with no predicate may contain any valid result. A project
test or reviewer must establish business correctness. An acceptance receipt
binds the private context digest and declared file checksums to a snapshot.
It omits raw task data. File names and hashes may still be sensitive.

Verify a received package with a trusted ID supplied separately. A receipt
is unsigned. `verify` checks bytes for listed files, including line endings.
Extra files, executable bits and the safety of the content are outside the
check. Run project tests and review the full diff. A flow without declared
files can pass `check` but cannot be exported or verified as a file package.
Exports require a new directory under an existing parent. Relative paths
start in the controlling project. When working from another checkout,
use an absolute destination such as `--export "$PWD/ready"`. Discard
partial output after any error.

State lives under `.ryvz/flows/flow-NAME/` and is ignored by Git. It can
contain private inputs, results, feedback and rejected work. It is local
plaintext. Restrict access to the project. Roles guide work and grant no
permissions. A hook with `RYVZ_FLOW=NAME` suggests a status command only.
It never reads the flow or starts a worker.

Use a local filesystem with working shared and exclusive file locks.
The lock protects cooperating CLI processes. Ordinary files and external
evidence can change independently. ryvz rechecks the file set to catch
concurrent edits. Freeze the checkout for final verification, pin the
reviewed snapshot, and check currency at the source before acting.
See the [design decision](adr/0004-shared-context.md) and
[combined trial](flow-trial.md).
