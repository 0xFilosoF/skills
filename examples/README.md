# Try ryvz

Start each example in the root of the skills repository after
[installing ryvz](../README.md#experimental-cli). Each block uses a temporary
directory and leaves your shell in the original checkout.

## Follow a task through review

Try [a theatre FAQ](../docs/flow.md#try-it-in-a-minute) from this checkout.
The [starter plan](flow/faq.toml) and [local adapter](flow/faq.mjs) exercise
parallel writing, a review correction and file verification without a
service. Change the venue and see which owner has to work again.

The [PDF project](pdf-team/README.md) starts with one short request, approved
product rules and a conflicting draft. [Replay the original change and repair](../tests/pdf/README.md#offline-checks)
in a disposable directory and compare the result with the [delivery report](../docs/pdf-trial.md).
In that first trial the test runner managed every transition. Run the
[combined trial](../tests/flow/README.md) to use the [PDF plan](flow/pdf.toml)
with the CLI dispatcher and a change to the contact list during delivery.

For a required test gate use the [checked FAQ](flow/checked/faq.toml).
Run `scripts/checked.sh` to see the changed answer, one targeted correction
and rejection of an old approval after a test edit. The
[checked PDF replay](../tests/flow/README.md#require-the-named-cases)
exercises the same contract with independent code and copy checks.

With OpenCtx, [check two internal guides](flow/wiki/README.md) against
audience grants and required wording. Recheck exported drafts before
editorial review without connecting to a wiki.

For Linux isolation, the [chart guide](../docs/native-orchestration.md)
includes a disposable project, an offline issue, a local dispatcher and an
optional supervised run. Start with `python3 examples/native/setup.py`.

## Turn a brief into a prompt

The [pricing brief](pricing-brief.md) fixes the billing unit but leaves
two features undecided. Try a role-based handoff without openctx.

```sh
(
  set -e
  project=$(mktemp -d)
  mkdir "$project/docs"
  cp examples/pricing-brief.md "$project/docs/brief.md"
  cd "$project"
  ryvz init --minimal --roles product,marketing,engineering
  ryvz index
  ryvz prompt --task "Propose two paid tiers and a way to test the split." \
    --doc docs/brief.md
  ryvz prompt --role product --skills pricing --doc docs/brief.md \
    --task "Compare grouping the features together and apart. Recommend one split and a test. Keep the billing unit and Free unchanged."
)
```

The first prompt lets the receiving agent choose a role. The second points
at `ryvz read pricing`. Both reference the brief in the same project.
Review the output before handing it to another session.

For automatic selection, open the project in an agent with the entry skill.
Ask “Use docs/brief.md to write a prompt for the next session to propose
tiers. Choose the role and instructions yourself. Return only the prompt.”
Check that it preserves monthly billing per workspace, leaves Free alone
and treats the discount as unapproved. No prices have been validated.

## Review a pull request

Use the `review` bundle for code review and design questions. This example
uses the default agent, Codex. It works offline with the built-in skills.

```sh
(
  set -e
  cd "$(mktemp -d)"
  ryvz plan --bundles review
  ryvz init --bundles review
  ryvz bundle review
  ryvz why code-review
  ryvz doctor
)
```

The plan adds `ryvz`, `code-review` and `grilling`. The owner of `code-review`
is `bundle:review`. In your agent, try “Review the diff against main and
flag missing test cases.”

## Research a new product

Use two small groups to interview customers and compare competitors. Start
with `competitor-analysis` if you have a market description. Use
`competitor-profiling` for one or more known URLs.

```sh
(
  set -e
  cd "$(mktemp -d)"
  ryvz plan --bundles discovery,market-research
  ryvz init --bundles discovery,market-research
  ryvz why competitor-profiling
  ryvz doctor
)
```

## Prepare a development workflow

The workspace helper needs a full install. Inspect its prerequisites without
starting a subagent or creating a worktree.

```sh
(
  set -e
  cd "$(mktemp -d)"
  ryvz init --skills subagent-driven-development
  ryvz why using-git-worktrees
  ryvz why finishing-a-development-branch
  ryvz doctor
)
```

## Share a skill between bundles

[bundles.toml](bundles.toml) is a complete project manifest. It selects two
named groups without defining roles. Start from it to customize the members.

```sh
(
  set -e
  project=$(mktemp -d)
  cp examples/bundles.toml "$project/ryvz.toml"
  cd "$project"
  ryvz preview
  ryvz lock
  ryvz bundles
  ryvz why code-review
)
```

The lock lists `bundle:review` and `bundle:onboarding` as owners of the same
skill. To drop onboarding, set `bundles = ["review"]` under `[project]` and
run `ryvz preview`. Only `context-terms` is removed when you run `ryvz lock`.
The unused definition can stay in the manifest.

## Set up a team

The `engineering` role brings in `review`. This team also selects `onboarding`
and enables openctx. The resulting manifest matches [team.toml](team.toml).
The prompt requires openctx 0.3.0 and includes the example rule for
the counter. Review it before passing it on.

```sh
(
  set -e
  export RYVZ_OPENCTX_ROOT="$PWD/examples/openctx"
  cd "$(mktemp -d)"
  ryvz init --roles engineering --bundles onboarding \
    --agents codex,claude-code,opencode,pi --openctx
  ryvz prompt --role engineering --skills code-review \
    --task "Review daily active users. Check sign-in alone and repeat edits." \
    --path src/metrics/daily.mjs --expect-policy daily-metric
  ryvz role engineering
  ryvz why code-review
  ryvz doctor
)
```

Keep `ryvz.toml` and `ryvz.lock` together in the application repository.
[personal.toml](personal.toml) shows a developer's private role referencing
a team bundle and their own `user:rust-style` skill. See
[personal roles](../docs/cli.md#personal-roles) for the CLI commands.

## Look up a product metric

Run `ryvz tools` to check for openctx. If needed, build it with
`./install.sh openctx` from the skills repository. The included
[workspace](openctx/.openctx/config.toml) has a synthetic human review and a
`daily-metric` policy covering files under `src/metrics/`.

```sh
(
  set -e
  export RYVZ_OPENCTX_ROOT="$PWD/examples/openctx"
  cd "$(mktemp -d)"
  ryvz init --roles engineering --openctx
  ryvz onboard
  ryvz context search "active user"
  ryvz context get local:terms/active-user
  ryvz context pack --path src/metrics/daily.mjs --expect-policy daily-metric --explain
)
```

According to the [example definition](openctx/.openctx/knowledge/terms/active-user.md),
signing in alone does not count. A user who edits three documents on the
same UTC day counts once. The sample path selects evidence without creating
an application file. Change it to `src/moved/daily.mjs` and keep
`--expect-policy daily-metric`. The lookup must fail with no output on stdout.
Try these [host checks](model-checks.md) with an agent.
