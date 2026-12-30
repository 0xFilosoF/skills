# Run the optional Linux team pilot

Use [local Flow](flow.md) on its
own for a reviewed brief. Add an isolated route for restricted adapters.
Add the service only if a single operator needs to manage several issues.
The [decision record](adr/0005-checked-flows.md) explains the local checks.

By default the service prepares a **local review commit**. It reads a
trusted file or Linear project. Only a host that opts into
[ticket delivery](delivery.md) can write to Linear or publish to GitHub.
The included adapter is a deterministic offline example. No native provider
or provider bypass profile has been certified.

## Reproduce one repair

Use a disposable Linux x86-64 or arm64 host with unprivileged user namespaces,
seccomp, Git, Python 3 and Bubblewrap at their standard `/usr/bin` paths.
The fixture calls `/usr/bin/node`. The test scripts use Python 3.11+.
Run from a [prepared checkout](../CONTRIBUTING.md). The demo creates a
private directory under `/tmp`, a synthetic Git repository, a pinned adapter
and a host config outside that repository. Inspect the scripts before running.

```sh
cargo build --locked --features orchestrator
export PATH="$PWD/target/debug:$PATH"
demo=$(python3 examples/native/setup.py)
cfg="$demo/service.toml"
printf 'Host config is %s\n' "$cfg"
cd "$demo/project"
ryvz rules check
ryvz rules explain fs.read web/.env.example
ryvz rules explain fs.write src/chart/accept.mjs --role engineering --task code
ryvz rules explain tool.call fixtures.request-update --task code
ryvz rules verify --config "$cfg" --agent team
ryvz flow validate --plan plans/chart-checked.toml --config "$cfg" --route chart
```

The three explanations should say `deny`, `allow` and `ask`. Explaining
a path does not open it. `verify` checks the pinned executable and probes
the isolation backend with synthetic data. Missing isolation is fatal.
`--mode yolo` requests the unattended probe with provider bypass still off.

### Run locally

The default build supports the same isolated dispatcher without the
service dependencies. The [minimal host file](../examples/native/local.toml)
is sufficient for the [original v1 plan](../examples/native/project/plans/chart-bug.toml).
For the demo use the v2 route already prepared above. No tracker credentials,
database or service are involved.

```sh
ryvz flow start delivery --plan plans/chart-checked.toml --config "$cfg" --route chart
ryvz flow run delivery --jobs 2 --config "$cfg" --route chart \
  --checker /usr/bin/python3 --checker-arg qa/chart.py
ryvz flow report delivery
ryvz flow check delivery --require-plan plans/chart-checked.toml
```

QA reproduces an old A tick after the user switches from A to B and back.
The first implementation compares tokens only. [Three independent cases](../examples/native/project/qa/chart.py)
require rejecting the old subscription, rejecting the wrong token and
accepting the current subscription. Expect one rules lookup, one
reproduction, two code calls, two QA calls and one review. Repeating
`flow run` without changes reuses the result.

Binding the route on `start` makes the same host settings apply to every
subsequent read and prevents manual submissions. When a project enables
OpenCtx, a host `project.knowledge_root` selects the reviewed workspace
even if the local shell points at a different one. Keep that setting
absent for a workspace in the application checkout.

### Run the service

Use the same demo in a shell with the team build on PATH. The trusted ref
is local. The operator owns updates to it. Do not start a second scheduler
against this queue or run a manual dispatcher inside a managed worktree.

```sh
ryvz serve --config "$cfg" --dry-run
ryvz serve --config "$cfg"
```

The preview validates the checkout and routes, reads the tracker once and
reports the base, policy, drivers, scopes and exclusions. Existing local
ownership is inspected read-only. `unknown` means capacity could not be
determined. Preview never migrates state, starts a worker or tests isolation.
Run `rules verify` separately. The foreground service probes before intake.
Both commands default to `/etc/ryvz/service.toml` when `--config` is omitted.

In another terminal, set `cfg` to the printed absolute path and use the
same binary. Follow events with Ctrl-C to stop watching.

```sh
ryvz work --config "$cfg" list --json
ryvz work --config "$cfg" show QZ-431 --json
ryvz work --config "$cfg" events QZ-431 --follow
```

At `human_review`, copy the approved `base` and `review_head` from
`work show`. Inspect `git -C "$demo/project" diff "$base" "$review_head"`
and run project CI. The candidate ref under `refs/ryvz/candidates/` merely
keeps a local object reachable. Check the current authorization in `work show`
before using a commit. A later assignment or policy may revoke it.
While the tracker or trusted base is unavailable, `awaiting_refresh` hides
the snapshot and review head. A successful poll can restore an unchanged
handoff without starting new workers. A dry run compares saved handoffs
with the current assignment and base without changing the saved record.
Stop the foreground service with Ctrl-C or SIGTERM. Keep the demo directory
if you want to test restart. Its plaintext state includes private Flow values.

## Which settings are optional

The [service template](../examples/native/service.toml) and [fixture](../examples/native/issues.json)
are used by the demo. Keep service schema 1 outside the trusted checkout.
Never put credentials in the TOML or give an adapter the service socket.

| Section | Required in this mode | Optional settings and defaults |
| --- | --- | --- |
| Local host | `schema = 1`, a trusted driver and a named route | No `service` or `tracker`. Use `project.adapter` with `adapter_sha256` for the default `team` driver. |
| Route | A reviewed `plan` and `paths` covering proposed files | `role_agents` and `task_agents` select verified driver IDs. `required_policies` requires matching OpenCtx evidence on every output owner. |
| Managed project | `repository`, absolute `checkout`, `trusted_ref` under `refs/` | `knowledge_root` points to a separate authorized workspace. Managed children use `/usr/bin` as PATH. |
| Managed route | Nonempty `write_scopes`, `implementation_task` with an artifact and a named input | `input` defaults to `report`. Declare `review-feedback` to accept revisions to reviewer instructions. V2 additionally requires an absolute `checker` and its literal `checker_args` as needed. |
| Issue budget | Charged before each authorized implementation launch | `max_candidates = 3`, `max_infrastructure_retries = 2`. Temporary exit 75 and timeouts use bounded backoff. Two identical findings on unchanged candidates park the issue. |
| Service | Absolute private `state_dir` on a local disk | Defaults are `max_active_issues = 2`, `steps_per_issue = 2` and `poll_seconds = 15`. The demo starts with one issue at a time. |
| Timers in seconds | Defaults work together | `heartbeat_seconds = 10`, `lost_contact_seconds = 45`, `no_progress_seconds = 300`, `timeout_seconds = 600`, `approval_seconds = 300` and `shutdown_grace_seconds = 30`. |
| Tracker | One trusted source | `kind = "file"` uses an absolute JSON file. Linear is read-only unless `tracker.linear_write` is configured. |
| Delivery | Omit for local review | `[delivery]` enables GitHub for a list of checked routes. Manual merge is the default. |

### Rules and driver selection

Keep ordinary applications on schema 2. To add [rules](../examples/native/rules.toml)
or `roles.ID.agent` set `schema = 3` at the application root, run
`ryvz preview`, then have the maintainer run `ryvz lock` and inspect both
files. Rules version 1 uses default deny. All specified role and task
filters must match. A path `*` stays inside one component. `**` spans
zero or more components. Deny wins over ask, then allow. Rule order
does not change the result. Unavailable approvals keep resources withheld.
The pilot can authorize a reviewed **launch**. It has no tool broker.
An `exec.run` or `tool.call` explanation never executes a command.

A task binding in `[routes.chart.task_agents]` fixes its driver. Otherwise
use the locked role preference or `team` when absent. Check the role's
allowlist in `[routes.chart.role_agents]`. Without one only `team` is
eligible. An additional `[drivers.ID]` needs `protocol = "flow-json"`,
an absolute regular `executable`, a pinned `sha256` and a reviewed
`version` label. The label is operator metadata. Verification compares
the executable hash. Recheck the script's interpreter and system libraries
as part of host maintenance. Unregistered drivers and native protocols fail
closed. Changing a profile reopens the affected tasks and consumers.

### Operator decisions

Add `approval_tasks = ["code"]` to a managed route to require a fresh
operator decision before each code call. A local replay cannot satisfy this
gate. `work show` returns the request ID, expiry, task and rule. Use one
of the following actions, replacing the request ID with the current one.

```sh
ryvz work --config "$cfg" approve QZ-431 --request "$REQUEST"
ryvz work --config "$cfg" reject QZ-431 --request "$REQUEST"
ryvz work --config "$cfg" pause QZ-431 --reason "Confirm subscription semantics"
ryvz work --config "$cfg" resume QZ-431 --reason "QA updated the approved record"
ryvz work --config "$cfg" cancel QZ-431 --reason "A person took ownership"
```

Only the service account can use the Unix socket. The service records its
UID, so use a dedicated account. Rejection or expiry pauses work. Resume
clears a local pause after an eligibility check. It cannot grant an operation
or restore budget. Cancellation is terminal for this identity in the pilot.
Use pause for reversible stops. The service releases conflicting scopes
only after confirmed shutdown on cancellation or a terminal tracker state.

### Read-only Linear intake

Use a dedicated project and read-only credential. Replace the file tracker
section in the trusted host config. Keep the approval file outside both
the checkout and any worker view.

```toml
[tracker]
kind = "linear"
project_slug = "REPLACE"
approval_file = "/etc/ryvz/approvals.json"
token_env = "LINEAR_API_KEY"
required_labels = ["ryvz-ready"]
active_states = ["Todo", "In Progress", "Rework"]
parked_states = ["Needs Input", "Human Review", "Paused"]
terminal_states = ["Done", "Closed", "Duplicate", "Canceled", "Cancelled"]
```

The parent uses `/usr/bin/curl` with an authorization header on stdin for a
[read-only query](../src/orchestrator/linear.graphql) against the
[Linear GraphQL API](https://linear.app/developers/graphql). It checks
pagination and rejects partial responses. A tracker outage stops intake
and cancels active dispatchers conservatively. Recover only from a fresh read.

Start with an empty JSON object. Use `serve --dry-run` to find the
organization and issue ID. Add the intended owner and route with an empty
revision. Preview again, independently review the issue title, description,
route and any explicit feedback, then copy the matching revision digest.
A change to the ticket identifier, owner, title, description, route or
feedback requires review again.

```json
{"ORGANIZATION-UUID/ISSUE-UUID":{"owner":"Web","route":"chart","revision":"sha256:REVIEWED_DIGEST"}}
```

An assignee, an unresolved blocking relation or an unrelated pull request
attachment prevents intake. The service recognizes its own linked PR from
the delivery journal. Unlinked human work is invisible. The file
tracker is a trusted offline substitute with its own explicit `approved`
field. Never map arbitrary remote messages to that field.

## Verify the pilot

```sh
cargo test --locked --no-default-features
cargo test --locked --features orchestrator
RYVZ_TEST_CONTEXT=1 RYVZ_TEST_ISOLATION=1 scripts/verify.sh
```

The [isolation tests](../tests/isolated.py) and [supervisor tests](../tests/orchestrator.py)
use disposable applications and synthetic canaries. They exercise live Linux
processes and SQLite with the file tracker. Linear uses recorded response
shapes in unit tests. Validate real credentials, permissions and project
states separately before deployment.

### Replay a local OpenBoard queue

The [optional release test](../tests/openboard.py) drives the
[OpenBoard v0.3.0 CLI](https://github.com/igorsyrbu/openboard/blob/v0.3.0/AGENTS.md)
in a private Bubblewrap namespace with a new store, no network and no
access to your board. Use a reviewed headless binary. To build the one
tested here, run the following in a prepared checkout on Linux.

```sh
(
  set -e
  lab=$(mktemp -d)
  trap 'rm -rf -- "$lab"' EXIT
  git clone --depth 1 --branch v0.3.0 https://github.com/igorsyrbu/openboard.git "$lab/board"
  test "$(git -C "$lab/board" rev-parse HEAD)" = fb83880d1002b02a1ecb7f50915499e000391b03
  cargo build --locked --manifest-path "$lab/board/core/Cargo.toml" --target-dir "$lab/build" \
    --bin openboard --no-default-features
  export RYVZ_TEST_OPENBOARD="$lab/build/debug/openboard"
  cargo build --locked --features orchestrator
  RYVZ_BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/ryvz" python3 tests/openboard.py
)
```

For repeat runs with a local binary, use
`RYVZ_TEST_OPENBOARD=/absolute/path/to/openboard scripts/verify.sh`.
This also enables the isolation suite. The board test itself runs offline.
It checks an agent claim, an unapproved card, a dependency and two local
repairs. Changing a reviewed brief invalidates the second handoff.

The test driver reads the board through JSON, checks a fixed list of
approved briefs and atomically replaces the file tracker at each step.
It maps a local review candidate to the Doing column, verifies the same
commit remains current and records a separate human completion.
It alone edits the cards. The supervisor never receives a claim key.
Keep this single-writer fixture separate from real queues. It has no
continuous refresh, atomic cross-store claim or recovery after a failed
refresh. A live adapter would need those guarantees and an independent
approval bound to the exact board, task, route and revision.

### Trust boundaries

- Both schemas refuse protected filenames, credential locations, control
  files and link aliases on declared project reads. Raw results are scanned
  for recognizable credential patterns. This cannot identify every copy
  of a secret embedded in allowed text. Keep credentials and unrelated
  data out of briefs, knowledge, repository history and operator reasons.
- The explicit schema 2 `-- PROGRAM` and `--checker` execute with the
  invoking user's permissions. Only run trusted tools there. A configured
  Linux route uses [Bubblewrap](https://github.com/containers/bubblewrap/blob/main/README.md),
  a clean environment, an isolated PID and network namespace, a seccomp
  filter and disposable scratch space. It stages the verified program and
  approved files by value. A worker sees declared packet data and files
  in both `paths` and `watch`. A checker sees its watched sources.
- The host and system runtimes under `/usr/bin` and library directories
  are trusted. Use a disposable service identity, OS-level CPU, memory
  and process limits, private local storage and an immutable reviewed base.
  The service directory stores worktrees, a bounded event history and
  SQLite ownership records. It provides no cross-host or cross-directory
  locking. Retain one authoritative writer for the queue.
- `active_steps` requires an observed start. Heartbeats establish contact,
  while `last_progress_at` moves on useful commits. A stalled worker keeps
  its reservation. An uncertain old PID is quarantined. Paid launches and
  retries survive restarts. On approval, the service checks the latest
  assignment and Flow rechecks its receipt before the process starts.
- Local candidate construction rejects extra diff paths, mode changes and
  undeclared outputs, verifies the receipt on a clean materialization,
  and rechecks the controlling source. The success state is a request for
  human review. Review full Git history, CI and current issue authorization
  before using any candidate.
