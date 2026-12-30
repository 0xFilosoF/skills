# Contributing to skills

Start with the [quick start](README.md#quick-start) and the [guide to skills
and agents](docs/skills.md). For changes to the experimental ryvz CLI, see
the [CLI reference](docs/cli.md). Use English for project-owned text. Keep
source notices and quoted UTF-8 data intact. Use synthetic projects in
examples, reports and tests. Follow our [code of conduct](CODE_OF_CONDUCT.md).

## Set up a checkout

For a skill change, use Bash, Git with symlink support and Python 3.11+.
The installer and tests use the Python standard library. Run these checks
from the repository root.

```sh
./install.sh sources
./install.sh check
python3 tests/check_manifest.py
```

For the full suite, add Rust via rustup and Node.js 24. Local development
uses Rust 1.94 with rustfmt and Clippy. GitHub Actions uses stable Rust.

```sh
scripts/verify.sh
```

The script checks the submodules, generated indexes, Rust formatting, lints,
documentation, unit tests, project flows, terminal prompts, installer and agent
adapters. Terminal and installer tests run on Unix. CI tests Rust on Linux,
macOS and Windows.

For a candidate, also check the nightly rustfmt settings with
`cargo +nightly fmt --all -- --check` or `RYVZ_TEST_NIGHTLY_FMT=1 scripts/verify.sh`.
Keep the pinned and stable checks passing after applying `cargo +nightly fmt`.

The [PDF delivery tests](tests/pdf/README.md) replay a reviewed sample
offline. The [parallel team trial](tests/team/README.md) replays four
synthetic journals. The [combined delivery trial](tests/flow/README.md)
exercises the actual flow CLI, including an amended decision, targeted
repair and independent file verification. Live evaluations consume model
usage and stay out of CI.

For a quick loop, use `cargo test --locked` or build with `cargo build --locked`
and run `python3 tests/terminal.py`. Use an empty temporary project for manual
`ryvz init` tests. Avoid running installers against your normal settings.

Optional checks cover external interfaces.

```sh
shellcheck install.sh scripts/*.sh
actionlint
cargo audit
cargo deny check
gitleaks dir --redact .
```

Run the secret scan in a clean source checkout before populating submodules.
With openctx 0.3.0 on PATH, run `RYVZ_TEST_CONTEXT=1 scripts/verify.sh`
to check the bundled metrics example, evidence delivery, refusals and
[internal documentation](examples/flow/wiki/README.md).
CI builds the pinned tool for these checks. Set
`RYVZ_TEST_CONTEXT` to an absolute path to openctx's `examples/delivery`
workspace to also exercise that external example. To test the
native skills client, cache `skills@1.12.2` with
`npm_config_ignore_scripts=true DISABLE_TELEMETRY=1 npx --yes skills@1.12.2 --version`
and run `RYVZ_TEST_NPX=1 scripts/verify.sh`. Its Git mirror runs on loopback.

The [checked plan tests](tests/flow/README.md#require-the-named-cases)
are offline. On Linux the verification script also runs the SQLite ownership
and tracker tests. On a disposable host with working Bubblewrap, Python,
system Node and unprivileged user namespaces, set `RYVZ_TEST_ISOLATION=1`
to run the [native pilot tests](docs/native-orchestration.md#verify-the-pilot).
This includes a real foreground supervisor against a local file tracker.
To exercise the same service with an ephemeral [OpenBoard queue](docs/native-orchestration.md#replay-a-local-openboard-queue),
set `RYVZ_TEST_OPENBOARD` to an absolute path to the v0.3.0 CLI.
Use a separate `CARGO_TARGET_DIR` if another test suite is using the binary.

## Send a change

- Keep the [two manifest formats](docs/adr/0002-manifests.md) separate. Check
  that an existing application still passes `ryvz doctor` after parser changes.
- Explain the user-visible problem and link an issue if available. Keep each
  pull request focused. Use a Conventional Commits title.
- Add a failing case for a fix. For a terminal change cover both keyboard and
  script behavior, including cancellation and an unchanged project on failure.
- Keep a module in one `name.rs` file unless it has child modules. Document the
  contract and update the CLI guide, examples and [changelog](CHANGELOG.md).
- Explain new dependencies and changes to the lock format or trust boundaries.
  Record consequential choices in [docs/adr](docs/adr/). Check the pinned
  compiler and current stable Rust.
- Keep [skill updates](docs/skills.md) reviewable as a set. Include gitlinks,
  notice fingerprints, generated indexes and tests. Describe the inspected range
  for an upstream update. Changes to license terms need a separate review.
- Keep credentials, private projects and sensitive reports out of issues and
  build logs. Use the [security reporting process](SECURITY.md).
