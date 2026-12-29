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
