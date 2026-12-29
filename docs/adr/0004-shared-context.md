# 0004. Keep accepted work tied to its inputs

## Problem

The [PDF project](../pdf-trial.md) needed independent checks and a way to
return failures. A [parallel team](../team-trial.md) also needed to detect
an amended decision after work had started. Both runners implemented their
own handoffs. A prompt alone could point at a document that later changed.

## Decision

Use an opt-in [local flow](../flow.md) with one controlling checkout. A
versioned plan declares direct dependencies, evidence and output files.
A locked role and selected bundles supply the team's instructions. The
host still interprets the request, supplies the plan and owns business
tests, credentials and any model calls.

1. [Validate the graph](../../src/flow/plan.rs) before creating state.
   Each operation builds a view in dependency order. A current result
   records its actual input revisions, prompt, instruction checksums,
   source hashes and optional evidence digest. A changed input reopens
   the affected branch. Unrelated work keeps its original revision.
2. [Lock the sidecar](../../src/flow/store.rs) for shared reads and
   exclusive writes. Keep the lock file stable across atomic replacements
   of the data file. Check the serialized state can be restored before
   replacing it. Bind the flow to its original directory. Separate
   worktrees use `--root` to reach it.
3. [Issue a read receipt](../../src/flow/state.rs) tied to the flow,
   task, dependencies, previous revision and feedback. Authors work
   without holding the lock. Rebuild the view and compare under the
   writer lock. The first current submission wins. Keep only the latest
   rejected draft per task, outside the accepted state.
4. A correction invalidates named direct owners together. Affected
   consumers wait. A new task packet includes the old answer and feedback
   only if the underlying inputs still match. If the owner also depends
   on a returned result, let it recompute from corrected inputs and repeat
   review. A failed acceptance predicate never completes the task.
5. [Dispatch](../../src/flow/runner.rs) only an explicit host program.
   A separate lock prevents competing dispatchers. Limit concurrency,
   calls per task and time per call. Workers use JSON over standard
   streams. The starter example, manual commands and live pilot all
   use the same protocol.
6. [Pin delivery](../../src/flow/receipt.rs) to a digest of all accepted
   work and declared file hashes. Export into a new directory. A receiver
   can verify the exact bytes without installing project procedures or
   sharing the private state. Recheck currency in the controlling project.

## Trade-offs

A long-lived reader lock during authoring would block changes and strand
a team behind a slow worker. Optimistic submission can waste work, including
paid model calls. Multiple manual readers can duplicate effort. The
dispatcher prevents a second scheduled copy of the same task during its
own run. It cannot provide exactly-once external side effects.

A single local file keeps setup small and makes recovery independent of
a service. Reads validate the project, including enabled evidence queries.
State writes are proportional to saved data. File hashes are streamed and
deduplicated per view. A second file scan catches concurrent edits during
collection. The filesystem and openctx do not participate in an atomic
transaction with ryvz. Use stable files for release checks.

The model assumes cooperating processes on one machine. No agent identity,
access control, distributed lease or signed attestation is implied. A
receipt detects a changed package only if the expected ID is independently
trusted. A test failure unknown to the project can still pass a reviewer.
Keep domain checks executable and validate the exported application.
