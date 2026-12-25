"""Exercise the release gate in a temporary Git repository, entirely offline."""

import os
import subprocess as sp
import sys
import tempfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/release.py"
HEADER = "# ryvz changelog\n\n## [Unreleased]\n\n"
OLD = "## [0.0.2] - 2026-03-01\n\nOld changes.\n"
BODY = "### Added\n\n- Preserve `ryvz init` output and 日本語.\n"
NEW = "## [0.1.0] - 2026-04-01\n\n" + BODY + "\n"

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp).resolve()
    env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=tmp, GIT_CONFIG_NOSYSTEM="1")
    for key in ("GIT_CONFIG_GLOBAL", "GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE"):
        env.pop(key, None)
    changes = root / "CHANGELOG.md"
    notes = root / "notes.md"

    def git(*args):
        return sp.check_output(
            ["git", "-c", "user.name=Test", "-c", "user.email=t@example.org", *args],
            cwd=root,
            env=env,
            text=True,
        ).strip()

    def check(base, current, expected="", *, error=None):
        notes.unlink(missing_ok=True)
        changes.write_text(HEADER + current, encoding="utf-8")
        result = sp.run(
            [sys.executable, SCRIPT, base, notes],
            cwd=root,
            env=env,
            check=False,
            capture_output=True,
            text=True,
            timeout=10,
        )
        assert (result.returncode == 0) == (error is None), result
        assert result.stdout.strip() == expected, result
        if error:
            assert error in result.stderr, result
        if expected:
            assert notes.read_text(encoding="utf-8") == BODY
        else:
            assert not notes.exists()

    git("init", "-q")
    (root / "Cargo.toml").write_text('[package]\nname="ryvz"\nversion="0.1.0"\n')
    git("add", "Cargo.toml")
    git("commit", "-qm", "root")
    empty = git("rev-parse", "HEAD")
    check(empty, NEW)
    check("0" * len(empty), NEW)
    changes.write_text(HEADER + "Work in progress\n")
    git("add", "CHANGELOG.md")
    git("commit", "-qm", "work in progress")
    first = git("rev-parse", "HEAD")
    check(first, "More changes\n")
    check(first, NEW, "v0.1.0")
    changes.write_text(HEADER + OLD)
    git("commit", "-qam", "old release")
    prior = git("rev-parse", "HEAD")
    check(prior, "More work\n\n" + NEW + OLD, "v0.1.0")
    check(prior, OLD.replace("Old changes.", "Typo fix."))
    check(prior, NEW.replace("0.1.0", "0.2.0") + OLD, error="Cargo.toml")
    check(prior, NEW.replace("0.1.0", "0.0.1") + OLD, error="newer")
    check(prior, NEW + NEW + OLD, error="duplicate")
    check(prior, NEW + NEW.replace("0.1.0", "0.2.0") + OLD, error="exactly one")
    check(prior, NEW.replace(BODY, "") + OLD, error="empty")
    check(prior, NEW.replace("04-01", "02-31") + OLD, error="day")
    check(prior, NEW.replace("0.1.0", "0.1.x") + OLD, error="expected")
    assert not git("tag") and not git("remote")
    print("Changelog triggers, version checks and GitHub release notes passed.")
