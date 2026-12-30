#!/usr/bin/env bash
# Smoke-test the source archive without the publisher's Git index or working tree.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
name="ryvz-$version"
out="$PWD/target/dist"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
if [[ -n $(git status --porcelain) ]]; then
    echo "Run the archive check in a clean checkout of the reviewed commit." >&2
    exit 1
fi
git archive --format=tar.gz --prefix="$name/" HEAD > "$stage/$name.tar.gz"
tar -xzf "$stage/$name.tar.gz" -C "$stage"
cd "$stage/$name"
test ! -e MVP && test ! -e .git && test -f THIRD_PARTY.md
./install.sh sources
./install.sh check
export RYVZ_PREFIX="$stage/prefix"
./install.sh ryvz
export PATH="$RYVZ_PREFIX/bin:$PATH"
test "$(ryvz --version)" = "ryvz $version"
scripts/checked.sh
mkdir "$stage/project"
cd "$stage/project"
ryvz init --roles engineering --agents codex
ryvz bundle review > /dev/null
ryvz tools
ryvz doctor
ryvz sync
ryvz prompt --role engineering --bundles review --task "Review a change" > /dev/null
ryvz flow example --v1 > example.toml
cat > plan.toml <<'PLAN'
version = 1
goal = "Check a release"
[tasks.review]
instruction = "Record the outcome"
role = "engineering"
bundles = ["review"]
artifacts = { result = "review.txt" }
accept = { passed = true }
PLAN
ryvz flow start build --plan plan.toml > /dev/null
ticket=$(ryvz flow read build review | python3 -c 'import json,sys; print(json.load(sys.stdin)["receipt"])')
ryvz flow submit build review --receipt "$ticket" <<< '{"value":{"result":"OK","passed":true}}'
snapshot=$(ryvz flow check build | python3 -c 'import json,sys; print(json.load(sys.stdin)["snapshot"])')
ryvz flow check build --expect "$snapshot" --export ready > receipt.json
ryvz flow verify --root ready --expect "$snapshot" < receipt.json
test "$(cat ready/review.txt)" = "OK"
test -f .agents/skills/code-review/LICENSE
test -f .agents/skills/ryvz/SKILL.md
mkdir -p "$out"
mv "$stage/$name.tar.gz" "$out/"
cd "$out"
shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256"
shasum -a 256 --check "$name.tar.gz.sha256"
