# Check internal guides before editorial review

Support may quote the notice period. Box office staff may quote the
settlement instruction. Both come from [one reviewed rule](knowledge/rules/refunds.md).
The [page map](docs/wiki.toml) and [host grants](permissions.toml) select
different lines. Each author receives one brief. The checker and reviewer
receive both drafts.

This [Flow v2 plan](plan.toml) uses real OpenCtx 0.3.0 and deterministic
local authors. It prepares private `wiki-draft.v1` files for review.
No model, database, Wiki.js instance or publisher is required.

## Run the fixture

Use Bash, Python 3.11+, ryvz and the pinned openctx on PATH. Start in
the skills repository. The test data is synthetic and safe to discard.

```sh
(
  set -euo pipefail
  project=$(mktemp -d)
  trap 'rm -rf -- "$project"' EXIT
  cp -R examples/flow/wiki/. "$project/"
  cd "$project"
  ryvz init --minimal --roles product,marketing,engineering
  ryvz flow validate --plan plan.toml
  ryvz flow start guides --plan plan.toml
  for page in support settlement; do
    openctx --config workspace.toml wiki draft --page "$page" --locale en \
      --permissions permissions.toml --format json |
      ryvz flow set guides "$page-brief" --revision 1
  done
  ryvz flow run guides --jobs 2 --checker python3 --checker-arg check.py \
    -- python3 work.py > run.json
  ryvz flow report guides
  snapshot=$(python3 -c 'import json; print(json.load(open("run.json"))["snapshot"])')
  ryvz flow check guides --require-plan plan.toml --expect "$snapshot" --export ready > receipt.json
  ryvz flow verify --root ready --expect "$snapshot" < receipt.json
  python3 check.py --drafts ready
)
```

The support author changes 14 days to 30 while retaining a valid citation.
OpenCtx checks source eligibility and citation coverage. The project
[checker](check.py) also compares generated sections with the approved
wording. Only `support` runs twice. The second check examines both drafts.
Expect `{"pages": 2, "requires_human_review": true}`. The local review
fixture never authorizes publication.

## Adapt the check

- Run `python3 check.py --drafts DIR --permissions /trusted/grants.toml`
  from the project root on each change and again before publication.
  Supply one `ID.LOCALE.json` draft per mapped page. Empty, blocked,
  missing, extra, stale or uncited drafts stop the job. A single audience
  losing access stops this entire package. Partition unrelated collections
  into separate jobs.
- Keep the checker, grants, reviewed snapshot ID and toolchain under host
  control. In the example the host owns a disposable directory and trusts
  both commands. For private material, separate author workspaces and send
  each writer only their allowed brief. A schema 2 command can read its
  working directory. Packet selection alone cannot enforce confidentiality.
- Declare each source and test in `watch` and each case in the plan.
  For new pages add the matching author and `ID-LOCALE-citations` and
  `ID-LOCALE-wording` cases. Rebuild briefs after source or grant changes.
  Run the standalone check even after an unchanged replay to cover expiry
  and sources added outside the watch list. A receipt proves byte identity,
  independent of current permissions.
- Use this exact comparison for mandatory copy. For free prose and
  translations, define business tests and check meaning with a human.
  The example does not validate arbitrary Markdown or crawl the site.

Follow the [OpenCtx editorial workflow](https://github.com/0xFilosoF/openctx/blob/3ca8e45ffcffbf2f5c628bc817c0884616650ec8/docs/wiki.md)
for `wiki reconcile`, preserving editor notes, handling `restrict` and
checking both stored source and rendered HTML. Apply site and group
permissions separately, including anonymous access. Test with allowed and
denied readers. Keep drafts, claims and grants out of published content.
A [pull-only Wiki.js mirror](https://github.com/0xFilosoF/openctx/blob/3ca8e45ffcffbf2f5c628bc817c0884616650ec8/docs/wikijs.md)
belongs on separate, read-only pages.
