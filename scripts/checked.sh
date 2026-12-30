#!/usr/bin/env bash
# Exercise the installed CLI in an independent application with no model or hooks.
set -euo pipefail
cd "$(dirname "$0")/.."
project=$(mktemp -d)
trap 'rm -rf -- "$project"' EXIT
ryvz flow example --export "$project/demo"
for file in faq.toml work.mjs qa/refunds.mjs; do
    cmp "examples/flow/checked/$file" "$project/demo/$file"
done
cd "$project/demo"

ryvz init --minimal --roles product,marketing,engineering > /dev/null
ryvz flow validate --plan faq.toml > graph.json
test ! -e .ryvz/flows
ryvz flow start tickets --plan faq.toml > /dev/null
run=(ryvz flow run tickets --jobs 2 --checker node --checker-arg qa/refunds.mjs)
if "${run[@]}" --attempts 1 -- node work.mjs > /dev/null 2> stopped.log; then
    echo "Expected the 30-day FAQ to be returned before approval" >&2
    exit 1
fi
grep -q 'attempt limit reached for faq' stopped.log
ryvz flow report tickets > first.json
python3 - <<'PY'
import json
from pathlib import Path
report = json.loads(Path("first.json").read_text())
assert report["snapshot"] is None
assert report["checks"]["refunds"]["evidence"]["cases"] == {
    "customer-window": "fail", "staff-window": "pass"
}
assert report["returns"] == {"refunds": {"faq": 1}}
PY
if ryvz flow check tickets --require-plan faq.toml --export premature > /dev/null 2>&1; then
    echo "An incomplete result was exported" >&2
    exit 1
fi
test ! -e premature
"${run[@]}" -- node work.mjs > repaired.json
"${run[@]}" -- node work.mjs > unchanged.json
snapshot=$(python3 - <<'PY'
import json
from pathlib import Path
result = json.loads(Path("repaired.json").read_text())
assert [event["task"] for event in result["events"]] == ["faq", "refunds", "review"]
assert json.loads(Path("unchanged.json").read_text()) == dict(snapshot=result["snapshot"], events=[])
print(result["snapshot"])
PY
)
# The fixture controls the source and both expected outputs. Production CI
# obtains this pin independently from the review record.
ryvz flow check tickets --require-plan faq.toml --expect "$snapshot" --export ready > receipt.json
ryvz flow verify --root ready --expect "$snapshot" < receipt.json
printf "%s\n" "Full refunds require at least 14 days' notice." | cmp - ready/help/refunds.md
printf "%s\n" "Minimum notice for a full refund in days = 14" | cmp - ready/box-office.txt
ryvz flow check tickets --require-plan faq.toml --expect "$snapshot" > /dev/null
printf '\n' >> qa/refunds.mjs
if ryvz flow check tickets --require-plan faq.toml --expect "$snapshot" > /dev/null 2>&1; then
    echo "A changed test suite retained its old approval" >&2
    exit 1
fi
echo "Checked FAQ rejected 30 days, repaired only the FAQ and reopened on a test change"
