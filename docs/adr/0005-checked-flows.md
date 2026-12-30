# 0005. Bind acceptance to checked work and keep supervision optional

**Proposed for 0.2.0-rc.2** on the [RC1 baseline](https://github.com/0xFilosoF/skills/commit/8b587516622e2a25535f02f68cd455cfd095928d).
This change is under Unreleased. Cutting a candidate, changing package and
plugin versions together and publishing a tag require a separate release decision.

## Why change the contract

On v1 a manual reviewer can approve 30 days in a customer FAQ and 14 days
at the box office. Both the source check and portable receipt can succeed.
The [recorded counterexample](../../tests/flow/flow.test.mjs) illustrates
what that receipt guarantees. The new [checked example](../flow.md#require-independent-checks)
requires evidence for both windows before review is eligible.

The [quality proposal](../rc2-quality-orchestration.md) targets local acceptance.
The native orchestration draft 0.4 sets a longer goal of unattended issue
delivery. Use the same graph in both modes. Keep these decisions independent.

| Choice | Default | Opt in when |
| --- | --- | --- |
| Flow | Existing v1 plan and adapter protocol | Version 2 requires named checks, repair limits and final review. |
| Application | Schema 2 with baseline file exclusions | Schema 3 locks project rules or role preferences. The publisher stays at schema 2. |
| Execution | Trusted explicit command in schema 2 | A host profile selects a verified, isolated Flow JSON adapter. It is required for automatic dispatch in schema 3. |
| Coordination | One local dispatcher | Build the Linux `orchestrator` feature and explicitly start `serve` to manage multiple issues. |
| Evidence | Reviewed Markdown and watched sources | Enable OpenCtx only where required. An explicit policy requirement always has to resolve. |
| Delivery | Checked files and an unsigned receipt | The service can also prepare a local Git commit for human review. CI and merge remain external. |

## Decisions

1. **Keep a single acceptance engine.** [Flow](../../src/flow/) validates the
   graph, reads material, schedules ready nodes, detects stale replies and
   commits current results. A check has no role and cannot write an artifact.
   Every case names a direct author. The reviewer depends on every check and
   deliverable owner. Flow groups findings and writes evidence, counters,
   feedback and results together under the same lock.
2. **Use separate clocks and budgets.** A named input revision resolves a
   decision hold. A dependency change can refresh an author's repair allowance.
   `--attempts` caps a single command. A managed issue also has a durable
   implementation budget. Restarting, rebasing and revising the brief preserve
   spent launches. Only confirmed temporary failures use backoff.
3. **Keep executable authority on the host.** The checker binding includes a
   resolved executable digest and literal arguments. Watch the test sources
   separately. Configured routes additionally bind driver identity, version,
   mode, isolation backend and policy. A role names only a driver ID. Plans
   and replies contain no executable instructions for the CLI to interpret.
4. **Separate proof of currency from proof of delivery.** The v2 context
   includes the original plan digest and current case evidence. Retain the
   v1 receipt envelope so receivers can still verify old packages. Pin the
   reviewed ID independently and rerun the source check before acting.
5. **Leave the supervisor out of local projects.** One optional Tokio task
   owns queue transitions and the operator socket. SQLite via SQLx records
   scopes, generations, decisions and debits. Tracing writes operational
   diagnostics to stderr. A child process runs the existing synchronous
   dispatcher in each controlling worktree. Parent grants can delay or stop
   a launch. The parent cannot accept a result on behalf of Flow.

## Costs and trust boundaries

- Existing [local trust assumptions](0004-shared-context.md) still apply to
  the explicit worker and checker. Local hashes do not authenticate a person,
  pin the full toolchain or prevent a privileged writer changing state.
  A checker can be wrong. Check both false approvals and unnecessary holds.
- Baseline exclusions, link and sensitive-output checks apply to both
  application versions. These may reject a previously usable path. Move
  permitted examples to reviewed placeholder files such as
  `config/env.example.toml`. Do not copy a live credential to a new name.
- Linux isolation uses Bubblewrap plus a seccomp filter assembled by the
  safe `seccompiler` interface. `libc` provides syscall constants. The
  separate feature adds Tokio, SQLx with bundled SQLite and tracing. The
  [license policy](../../deny.toml) scopes the additional Zlib allowance to
  the reviewed transitive dependency. There is no new runtime in the default
  build. The host still needs trustworthy system tools and OS resource limits.
- No active v1 state is converted. Use a new name for each version, and
  preserve the original build and lock for rollback. Old binaries must reject
  v2 state. Neither the publisher lock nor the portable receipt changes format.

## Candidate gates and follow-up

Run [Q1–Q10 and the blind comparison harness](../../tests/flow/README.md),
the [archive smoke test](../../scripts/artifact.sh) and the [optional Linux
suite](../native-orchestration.md#verify-the-pilot). A passing deterministic
replay measures the implementation. A claim about model quality requires
new independently scored runs, a live budget and the frozen test materials.

The first candidate includes only the capabilities in the [pilot guide](../native-orchestration.md).
The stable target still needs provider-specific handshakes and independent
permission tests, a scoped tool broker, remote reconciliation, one Linear
status comment, one tested draft PR and human branch protection. Fault-test
lost acknowledgements and cancellation before enabling writes. Validate one
low-risk project first. Compare 20–30 similar bugs for engineering minutes,
review delay, rewrites, cost and seven-day reopen rates. Keep automatic
merging, multiple hosts and a web dashboard outside this proposal.
