# Reproduce the combined launch

The [report](../../docs/flow-trial.md) covers three live runs. The
[flow guide](../../docs/flow.md) explains the CLI. This directory combines
the [PDF starter](../../examples/pdf-team/README.md) with a mid-flight
amendment from the [team trial](../team/README.md). All records are synthetic.

## Offline

Start at the repository root with the [build prerequisites](../../CONTRIBUTING.md)
and Node 24. No account, external agent or openctx is needed.

```sh
cargo build --locked
export RYVZ_BIN="$PWD/target/debug/ryvz"
cargo test --locked --test flow
node --test tests/flow/*.test.mjs
dir=$(mktemp -d)
node tests/flow/launch.mjs --offline "$dir/replay"
cat "$dir/replay/result.json"
```

The replay uses the [recorded faulty candidate](../pdf/sample.patch) and
its [actual repair](../pdf/date-repair.patch). It runs real CLI processes
and executable acceptance tests. It uses scripted responses for other
tasks. It exercises dispatch, stale submissions, corrections and delivery.
It does not reproduce model choices or timing. Each fresh flow gets new
read receipts and an independent acceptance ID.

With the project's pinned openctx 0.3.0 on PATH, append `--context` to
the launch command with a new output directory. Set `RYVZ_TEST_CONTEXT=1`
when running the Node tests to also check modified and draft evidence.

## Require the named cases

Use the [v2 PDF plan](../../examples/flow/checked/pdf.toml) with the recorded
candidate and repair. The [project checker](pdf.mjs) accepts only the two
reviewed code digests before running their tests. No live model is invoked.

```sh
dir=$(mktemp -d)
node tests/flow/launch.mjs --offline "$dir/checked" --checked
node tests/flow/launch.mjs --offline "$dir/with-evidence" --checked --context
```

The second command requires OpenCtx 0.3. The [checked regressions](checked.test.mjs)
exercise Q1–Q9 in the [candidate proposal](../../docs/rc2-quality-orchestration.md).
The [PDF tests](flow.test.mjs) cover Q10, including 20 application tests
and 13 independently named cases. Run `scripts/checked.sh` for the smaller
six-call example and `scripts/artifact.sh` to check it after installation.

## Plan a blind comparison

[screen.mjs](screen.mjs) randomizes the A–G matrix and scores blind records.
It has no credentials, model client or launch command. The fixtures below
describe the input format. Use a separate frozen test package for each task.
Hash its brief, starting tree, amendment trigger, evaluation suite and fixed
scoring checklist together. Keep the hidden materials and study key away
from every worker and blind reviewer.

```json
{
  "models": [
    {"id":"pinned-strong-model","reasoning":"fixed","client":"client-build"},
    {"id":"pinned-small-model","reasoning":"fixed","client":"client-build"}
  ],
  "fixtures": {
    "pdf":"sha256:REPLACE_WITH_64_HEX_DIGITS",
    "amendment":"sha256:REPLACE_WITH_64_HEX_DIGITS",
    "stock":"sha256:REPLACE_WITH_64_HEX_DIGITS"
  }
}
```

The first model is the stronger one. A single model leaves cross-model
comparisons unanswered. The two-model key includes three repeats per task,
model and variant. Pair by task, model and repeat. Keep the seed private.

```sh
node tests/flow/screen.mjs plan protocol.json "$STUDY_SEED" > key.json
node tests/flow/screen.mjs score key.json reviews.json > comparison.json
```

Pre-register a live budget before running anything. Give the evaluator
a randomized ID, requirements and final deliverable. Store a JSON array
in `reviews.json` with one row per ID. An unstarted slot has only `id` and
`outcome: "unstarted"`. Every start, including a failure, needs a record.

```json
{
  "id":"REPLACE_WITH_BLIND_ID",
  "approved":true,
  "outcome":"pass",
  "critical":[],
  "points":{"requirements":30,"correctness":25,"design":15,"changes":15,"tests":10,"documentation":5},
  "seconds":48.5,
  "tokens":null
}
```

Use `pass` only for a complete deliverable that passes the independent
suite. Other outcomes are `fail`, `justified-hold`, `unnecessary-hold`
and `incomplete`. A critical flag overrides any score. Flags are
`wrong-charge`, `disallowed-contact`, `protected-quota`,
`superseded-decision` and `other-critical`. For the amendment include
`trigger` as `delivered` or `unreached` and an `observations` array
of `{"actor":"billing","revision":"C-17"}` records for both revisions.
Missing costs are null. Report started runs, false approvals, holds and
unpaired slots alongside paired wins, ties and losses. Synthetic
[scoring tests](screen.test.mjs) provide no evidence about live models.

## Inspect the actual last application

The [application patch](accepted.patch) and [file receipt](receipt.json)
are the results of live run 3. Keep the starter untouched. Review the
patch before running its code. Pin the ID from the trusted review record.

```sh
candidate=$(mktemp -d)
cp -R examples/pdf-team/. "$candidate/"
git -C "$candidate" init -q
git -C "$candidate" apply --check "$PWD/tests/flow/accepted.patch"
git -C "$candidate" apply "$PWD/tests/flow/accepted.patch"
snapshot=sha256:50b885e5ffad469eace3a93c7807b6c4e261943f7f9698cf66c679f368e00ae7
"$RYVZ_BIN" flow verify --root "$candidate" --expect "$snapshot" < tests/flow/receipt.json
(cd "$candidate" && node --test)
```

Expect four verified files and 20 application tests. The
[offline test](flow.test.mjs) also checks the patch digest, the 13
independent cases and a failing regression test on the unmodified starter.
Changing a single byte in a declared file must fail verification. Keeping
the receipt and ID together in this reviewed repository is useful for
replay. A recipient of an untrusted package needs a separate trusted ID.

## Live evaluation

A live run starts multiple independent Codex sessions, consumes account
usage and sends synthetic task data to the configured model. It is
excluded from CI. Use an authenticated Codex CLI, Node 24 and a Linux
host with working bubblewrap user namespaces. The reference runs used
Codex CLI 0.180.0. Check [the invocation](model.mjs) and override
`CODEX_BIN` or `MODEL` if needed. No real contacts or services are used.

```sh
dir=$(mktemp -d)
node tests/flow/launch.mjs --live "$dir/plain"
node tests/flow/launch.mjs --live "$dir/with-policy" --context
```

The [plan](../../examples/flow/pdf.toml) fixes the graph, owners and
checks. The [controller](launch.mjs) creates a disposable project,
submits one planned change via `flow set` after both dependent tasks
start, then checks the result. The [adapter](adapter.mjs) holds early
contact replies until the amendment is visible. This deliberately induces
a collision. ryvz is responsible for rejecting stale work and scheduling
the next attempts. No operator routes a repair.

Live authors return JSON, without write access to the project. The host
makes [isolated copies](../pdf/fixture.mjs) for public tests, independent
acceptance, and the original-code regression check. The reviewer must
identify source and test lines and quote six announcement conditions.
The adapter validates the references and reconciles the recipient list.
A missing product decision or unverified review stops the run. Fresh
generations may need a different repair, exceed the attempt limit or fail.

Each output directory contains private controller state under `project/`,
timings in `trace.jsonl`, a summary in `result.json` and, on success, the
candidate, patch and receipt. The [published timings](runs.tsv) retain
only per-attempt offsets from the start in milliseconds, consent versions,
outcomes, failure counts and reported model usage. A dash means not
applicable. The second and third runs strengthened the review protocol.
Only the last run used the final candidate's explicit acceptance fields
and CLI export. Never commit a private project or raw model transcript.
