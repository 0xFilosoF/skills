# Contributing to ryvz

Start with the [quick start](README.md#quick-start), [CLI reference](docs/cli.md)
and [guide to skills and agents](docs/skills.md). Use English for project-owned text. Keep
source notices and quoted UTF-8 data intact. Use synthetic projects in examples,
reports and tests. Follow our [code of conduct](CODE_OF_CONDUCT.md).

## Set up a checkout

Use Bash, Git with symlink support, Python 3.11+, Rust 1.94 via rustup and Node.js 24.
The pinned toolchain includes rustfmt and Clippy. The installer uses the Python
standard library. Run the following from the repository root.

```sh
./install.sh sources
scripts/verify.sh
```

The script checks the submodules, generated indexes, Rust formatting, lints,
documentation, unit tests, project flows, terminal prompts, installer and agent
adapters. Terminal and installer tests run on Unix. The CI matrix also compiles
and tests the Rust code on macOS, Windows and the minimum Rust version.

For a quick loop, use `cargo test --locked` or build with `cargo build --locked`
and run `python3 tests/terminal.py`. Use an empty temporary project for manual
`ryvz init` tests. Avoid running installers against your normal settings.

Optional checks cover external interfaces.

```sh
shellcheck install.sh scripts/*.sh
ruff check scripts tests
ruff format --check scripts tests
actionlint
cargo audit
cargo deny check
gitleaks dir --redact .
```

Run the secret scan in a clean source checkout before populating submodules.
Set `RYVZ_TEST_CONTEXT` to an absolute path to the openctx `examples/delivery`
workspace with `openctx` on PATH to exercise live context queries. To test the
native skills client, cache `skills@1.12.2` with
`npm_config_ignore_scripts=true DISABLE_TELEMETRY=1 npx --yes skills@1.12.2 --version`
and run `RYVZ_TEST_NPX=1 scripts/verify.sh`. Its Git mirror runs on loopback.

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
