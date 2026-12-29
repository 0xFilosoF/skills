#!/usr/bin/env bash
# Run only on a scratch filesystem that supports Rift. Never register the caller's checkout.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd -P)
tmp=$(mktemp -d "${TEAM_TMP:-/tmp}/ryvz-rift-XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home" XDG_DATA_HOME="$tmp/data" XDG_CONFIG_HOME="$tmp/config"
export XDG_CACHE_HOME="$tmp/cache" XDG_STATE_HOME="$tmp/state"
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
unset RYVZ_OPENCTX_ROOT GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE
mkdir -p "$HOME" "$tmp/source" "$tmp/shared"
cd "$tmp/source"
cp -R "$here/examples/openctx/.openctx" .
cp -R .openctx "$tmp/shared/"
git init -q
ryvz init --minimal --roles engineering,marketing --openctx
git add .
git -c user.email=team@example.invalid -c user.name=Team commit -qm base
echo pending > staged
git add staged
echo unpublished > note
cat > metrics.toml <<'PLAN'
version = 1
goal = "Explain who counts as active"
[tasks.engineering]
role = "engineering"
bundles = ["review"]
paths = ["src/metrics/daily.mjs"]
expect_policy = ["daily-metric"]
instruction = "Describe the approved rule."
[tasks.marketing]
role = "marketing"
skills = ["writing-clearly-and-concisely"]
needs = ["engineering"]
instruction = "Review the help copy against that rule."
accept = { approved = true }
PLAN
team_flow() {
  RYVZ_OPENCTX_ROOT="$tmp/shared" ryvz flow --root "$tmp/source" "$@"
}
receipt() {
  team_flow read metrics "$1" | sed -n 's/.*"receipt":"\([^"]*\)".*/\1/p'
}
team_flow start metrics --plan metrics.toml > /dev/null
rift init --here
rift create --no-hooks --name engineering > "$tmp/engineering" &
engineer=$!
rift create --no-hooks --name marketing > "$tmp/marketing" &
marketer=$!
wait "$engineer"
wait "$marketer"
first=$(cat "$tmp/engineering")
second=$(cat "$tmp/marketing")
[[ "$first" != "$second" && "$first" == "$tmp/"* && "$second" == "$tmp/"* ]]
old=$(cd "$first" && receipt engineering)
[[ -n "$old" ]]
# A reviewed update arrives only after both agents start.
echo "Revision 2. Exclude training accounts." >> "$tmp/shared/.openctx/knowledge/terms/active-user.md"
for workspace in "$first" "$second"; do
  (
    cd "$workspace"
    [[ -z "$(git branch --show-current)" ]]
    [[ "$(git show :staged)" == pending && "$(cat note)" == unpublished ]]
    echo changed > note
    ryvz doctor
    if ryvz flow status metrics > /dev/null 2>&1; then
      echo 'An isolated checkout must not accept a copied flow' >&2
      exit 1
    fi
    args=(context pack --path src/metrics/daily.mjs --expect-policy daily-metric --format md)
    before=$(ryvz "${args[@]}")
    [[ "$before" == *'signed-in user'* && "$before" != *'Exclude training accounts'* ]]
    after=$(RYVZ_OPENCTX_ROOT="$tmp/shared" ryvz "${args[@]}")
    [[ "$after" == *'Exclude training accounts'* ]]
    echo "local v1, shared v2, verified procedures"
  )
done
(
  cd "$first"
  if team_flow submit metrics engineering --receipt "$old" <<< '{"value":"Any signed-in user"}' > "$tmp/rejected" 2>/dev/null; then
    echo 'Stale engineering advice was accepted' >&2
    exit 1
  fi
  grep -q '"status":"stale"' "$tmp/rejected"
  team_flow submit metrics engineering --receipt "$(receipt engineering)" <<< '{"value":"Exclude training accounts"}'
)
(
  cd "$second"
  packet=$(team_flow read metrics marketing)
  [[ "$packet" == *'Exclude training accounts'* && "$packet" != *'Any signed-in user'* ]]
  team_flow submit metrics marketing --receipt "$(receipt marketing)" <<< '{"value":{"approved":true}}'
)
team_flow check metrics
[[ "$(cat note)" == unpublished ]]
echo 'Rift kept both workspaces isolated. Both queried the revised policy from the same external root.'
