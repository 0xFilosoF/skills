#!/usr/bin/env bash
# Run after ./install.sh sources. No agent settings or user skills are installed.
set -euo pipefail
cd "$(dirname "$0")/.."
export PYTHONDONTWRITEBYTECODE=1

./install.sh check
python3 tests/check_manifest.py
python3 tests/release.py
cargo fmt --all -- --check
if [[ "${RYVZ_TEST_NIGHTLY_FMT:-0}" == 1 ]]; then
    cargo +nightly fmt --all -- --check
fi
cargo clippy --locked --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --document-private-items
cargo test --locked
if [[ $(uname -s) == Linux ]]; then
    cargo test --locked --features orchestrator --lib
fi
cargo build --locked
export RYVZ_BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/ryvz"
export PATH="${RYVZ_BIN%/*}:$PATH"
scripts/checked.sh
python3 tests/e2e.py
python3 tests/terminal.py
python3 tests/installer.py
python3 tests/publisher.py
node tests/pi.mjs
node tests/opencode.mjs
node --test tests/pdf/*.test.mjs tests/team/*.test.mjs tests/flow/*.test.mjs
if [[ "${RYVZ_TEST_ISOLATION:-0}" == 1 || -n "${RYVZ_TEST_OPENBOARD:-}" ]]; then
    cargo test --locked --lib linux_boundary -- --ignored
    python3 tests/isolated.py
    cargo build --locked --features orchestrator
    python3 tests/orchestrator.py
    python3 tests/delivery.py
    if [[ -n "${RYVZ_TEST_OPENBOARD:-}" ]]; then
        python3 tests/openboard.py
    fi
    cargo build --locked
fi
if [[ "${RYVZ_TEST_NPX:-0}" == 1 ]]; then
    python3 tests/npx.py
fi
