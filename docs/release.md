# Release the CLI

During development, put changes in [Unreleased](../CHANGELOG.md#unreleased).
The initial changelog import and edits to that section create no release.
The project uses GitHub Releases. Registry publication is disabled in
[Cargo.toml](../Cargo.toml).

## Prepare a release

1. From a clean checkout, run `./install.sh sources`, `./install.sh check all`,
   `scripts/verify.sh` and `scripts/artifact.sh`. The last check builds from a
   source archive in a temporary directory, restores locked sources, installs
   into a temporary prefix, exercises `init`, `doctor` and `sync`, then
   submits a task and verifies its exported files. It also exports the checked
   FAQ from the binary, runs it with Node 24, rejects the obsolete 30-day answer, verifies the repair
   and reopens the check after a test change. Its local
   archive and checksum go to `target/dist/`.
   On a disposable Linux x86-64 or arm64 host, also run
   `RYVZ_TEST_ISOLATION=1 RYVZ_TEST_CONTEXT=1 scripts/verify.sh` to cover
   both build profiles. Verify `ryvz tools --json` in each installation.
2. Set the intended `package.version` in Cargo.toml and the version in the
   [Antigravity plugin](../hooks/antigravity/plugin.json). Update Cargo.lock,
   run `python3 scripts/sources.py render` to refresh the Claude plugin
   version and check `cargo run --locked -- --version`. Review the [notices](../THIRD_PARTY.md).
3. Keep `## [Unreleased]` at the top. Move the reviewed notes into one new
   section immediately below it. Use the actual version and calendar date.

   ```md
   ## [Unreleased]

   ## [0.1.0] - 2027-01-15

   ### Added

   - Choose roles and agents in the terminal during project setup.
   ```

4. Preview the intended tag and notes from your release branch against the
   last main commit. Run the full checks for the final commit.

   ```sh
   python3 scripts/release.py "$(git rev-parse origin/main)" target/notes.md
   cat target/notes.md
   ```

## What runs on GitHub

After a push to `main` passes the test matrix, verification and safety checks,
[CI](../.github/workflows/ci.yml) calls the [release workflow](../.github/workflows/release.yml).
It compares the changelog with the previous main tip. Exactly one new dated
section, newer than all previous releases and matching the CLI version, produces
a `vX.Y.Z` tag at the tested commit and a GitHub Release with that section's
Markdown. The release includes GitHub's source archives. Use `./install.sh sources`
after extracting an archive.

A pull request, a manual CI run, a new branch or a correction to existing notes
does not publish. If the job fails, inspect the tag target and job output.
A rerun accepts an existing tag only at the tested commit and skips an existing
release there. Leave published tags in place and ship fixes in a newer version.
