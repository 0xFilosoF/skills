# Run a checked process from a board

A card is the team's interface. The host chooses a reviewed route. Flow
hands work to the roles in that plan, checks their outputs and sends
corrections to their owners. GitHub holds code review and CI. The board
shows progress and the next action. One service account operates one
queue on a [Linux host](native-orchestration.md).

## Start with a reviewed ticket

Use the [demo host](native-orchestration.md#reproduce-one-repair) to try a
file queue. Leave off both write integrations. From the host with the
demo stopped, set `cfg` and `demo` as in the guide. The demo already
contains QZ-431, so use a separate queue for this run.

```sh
sed "s|$demo/issues.json|$demo/submitted.json|" "$cfg" > "$demo/submission.toml"
cfg="$demo/submission.toml"
printf '%s\n' 'Reject a stale A tick in a new subscription.' > "$demo/brief.txt"
ryvz work --config "$cfg" submit QZ-501 --route chart --owner Web --file "$demo/brief.txt"
ryvz serve --config "$cfg" --dry-run
ryvz serve --config "$cfg"
```

In a second terminal with the same `cfg`, run the following.

```sh
ryvz work --config "$cfg" show QZ-501 --json
ryvz work --config "$cfg" events QZ-501
```

`submit` is an operator authorization for the exact brief, owner and
route. It runs directly on the trusted host. Keep brief files private.
Use a stable ID on retries, even after losing the response. A conflicting
request or a revoked file approval fails. Other `work` commands use the
running service's private socket. A local handoff ends at `human_review`.

## Enable GitHub for selected routes

Use a dedicated application checkout. Set `project.repository` to the
actual `owner/repository` and keep the trusted local ref at the reviewed
target commit. Choose a checked v2 plan whose implementation task consumes
the `review-feedback` input. Use a host-installed
[GitHub CLI](https://cli.github.com/manual/gh_api) and give the service a
repository-scoped `GH_TOKEN` for Git over HTTPS, PRs and read access to
checks and branch rules. Keep the executable, configuration, Git config,
approval files and state directory under operator control. Use a trusted
checkout without redirects, push URL rewrites or custom credential helpers.

Add this table **only on the publishing host**. Replace the reviewer login
and executable path. Preview the routes before starting the service.

```toml
[delivery]
routes = ["chart"]
base = "main"
github_cli = "/usr/bin/gh"
merge = "manual"
reviewers = ["developer"]
max_review_rounds = 2
```

| Merge setting | What happens after successful checks |
| --- | --- |
| `manual` or omitted | Mark the draft ready. A person merges or closes it on GitHub. |
| `review` | Require an approval of this exact SHA from a named reviewer with push access, a positive GitHub review decision and required reviews on the base. Then request a squash merge. |
| `auto` | Allow a squash merge without an additional human gate. GitHub's review requirements still apply. |

The two service merge modes require a clean, mergeable PR, a successful
check rollup on the branch head and a strict branch protection rule with
required checks and administrator enforcement. An account with an admin
merge override cannot use these modes. A ruleset without a visible classic
branch rule, a merge queue, another auto-merge request or a moving base can
block delivery. Start with manual mode. The service submits the exact
`expectedHeadOid` with [the merge request](https://github.com/octokit/graphql-schema/blob/master/schema.graphql).
It never schedules a future merge for an unknown revision. An existing
`human_merge = true` route requires manual mode. `token_env` can name
a dedicated credential variable. Workers get neither the token nor the
operator socket.

The host rebuilds the checked commit from the export and compares it
with the outbox before publishing. A branch under `ryvz/` is specific to
the ticket identity. Creation requires an absent ref. Each revision has
the previous published commit as its first parent and uses an exact
[Git lease](https://git-scm.com/docs/git-push) for that ref. A lost
acknowledgement triggers discovery by repo, branch, publisher, PR marker,
number and SHA. A foreign head, another linked PR or a changed assignment
requires investigation. No foreign work is overwritten.

`work show` returns `delivery.phase`, `delivery.pull_request`,
`delivery.head` and `delivery.review_rounds`. Keep the following decisions
separate.

- `work approve` and `work reject` control one local step. They never
  approve a commit.
- To request a repair, a listed reviewer with push access submits **Request
  changes** on the current GitHub head with a short, nonempty summary.
  Inline comments alone cannot authorize a launch. The service returns
  the PR to draft, supplies the summary as data and reruns the affected
  tasks, checks and review. A new approved round adds up to
  `max_candidates` launches. Spent attempts survive restarts. At the
  configured limit or an unchanged tree the operator must intervene.
- Closing without merge stops the delivery. A confirmed merge completes
  the ticket. Pause and cancellation stop further work. They cannot recall
  a request already sent or remove a published branch. Review open PRs
  separately before changing the host configuration or advancing its base.

## Use Linear as the interface

Start with the [read-only tracker](native-orchestration.md#read-only-linear-intake).
To create tickets and sync status, grant the host only the required writes
and add the following settings. Use actual lowercase UUIDs from that team.
The active state names must include the configured initial, in-progress
and rework states. Keep an existing approval file containing `{}` for a
fresh queue.

```toml
[tracker.linear_write]
team_id = "TEAM_UUID"
project_id = "PROJECT_UUID"
label_ids = ["READY_LABEL_UUID"]
todo_state_id = "TODO_UUID"
in_progress_state_id = "DOING_UUID"  # optional
review_state_id = "REVIEW_UUID"
rework_state_id = "REWORK_UUID"
done_state_id = "DONE_UUID"
```

Supply a new UUID once for `work submit` and retain it for retries.
The first line becomes the title. The host reads back the project, team
and exact text before saving the approval. Independently created cards
still need a reviewed assignment. A label alone cannot authorize execution.
The service polls the board. It updates **one** status comment with the
route, live roles and steps when observed, or a required operator action.
After publication it includes a PR link, SHA, phase and next action.
Review, rework and successful completion move the card. Closing a PR
without merging leaves the final Linear disposition to the operator.
Keep one writer for these transitions. Reconcile conflicting external
automations before enabling writes.

## Connect another board

A trusted adapter can use the [file snapshot](../examples/native/issues.json)
and `work list --json`. Map a persistent board ID and card ID to `tenant`
and `uuid`. Use the reviewed brief and a separate authorization. Carry over
claims, blockers and PR URLs in `pull_requests`. Update the board from
`state`, `active_steps`, `blocked_by`, `next` and `delivery`. Keep
display updates separate from the approved brief. Reserve Done for a verified
terminal outcome. Do not copy launch IDs, secrets or worker output to a card.

The [OpenBoard replay](../tests/openboard.py) demonstrates this mapping.
Coordinate file writers using the sibling `.<filename>.ryvz-lock` and
atomic replacement. GitHub delivery updates the file's state and PR links.
A real adapter must reconcile those changes before replacing the snapshot.
A snapshot has no cross-system transaction or built-in freshness deadline.

## Verify and recover

Run `RYVZ_TEST_ISOLATION=1 scripts/verify.sh` on the prepared host.
[Delivery tests](../tests/delivery.py) use real Git pushes to a disposable
bare remote, isolated workers, SQLite and simulated GraphQL responses.
They cover manual handoff and both service merge modes. In the developer
review replay, a single card goes from In Progress to Human Review,
Rework, Human Review and Done. After a restart, approval of the old
commit leaves the PR open. Losing the response to the final merge still
results in one merged PR and one status comment. Test live permissions
and branch rules separately in a low-risk repository.

Stop the service and back up the private state before upgrading. The first
writable start migrates the queue from schema 1 to 2. A dry run leaves it
alone. The journal includes private reviewer feedback. Protect it like
the controlling worktrees. Keep one state directory per queue and restore
the matching backup and build together for rollback. Never start a second
writer against a pending delivery.
