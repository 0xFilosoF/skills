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
# A reviewed update arrives only after both agents start.
echo "Revision 2. Exclude training accounts." >> "$tmp/shared/.openctx/knowledge/terms/active-user.md"
for workspace in "$first" "$second"; do
  (
    cd "$workspace"
    [[ -z "$(git branch --show-current)" ]]
    [[ "$(git show :staged)" == pending && "$(cat note)" == unpublished ]]
    echo changed > note
    ryvz doctor
    args=(context pack --path src/metrics/daily.mjs --expect-policy daily-metric --format md)
    before=$(ryvz "${args[@]}")
    [[ "$before" == *'signed-in user'* && "$before" != *'Exclude training accounts'* ]]
    after=$(RYVZ_OPENCTX_ROOT="$tmp/shared" ryvz "${args[@]}")
    [[ "$after" == *'Exclude training accounts'* ]]
    echo "local v1, shared v2, verified procedures"
  )
done
[[ "$(cat note)" == unpublished ]]
echo 'Rift kept both workspaces isolated. Both queried the revised policy from the same external root.'
