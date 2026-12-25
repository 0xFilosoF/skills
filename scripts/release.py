"""Write GitHub release notes for one new version. No network or tag writes."""

import datetime
import re
import subprocess
import sys
import tomllib
from pathlib import Path

VERSION = r"(?:0|[1-9][0-9]*)"
HEADING = re.compile(rf"\[({VERSION}\.{VERSION}\.{VERSION})\] - (\d{{4}}-\d\d-\d\d)")


def entries(document):
    sections = re.split(r"^## (.+)$", document, flags=re.MULTILINE)
    if sections[1:2] != ["[Unreleased]"]:
        raise ValueError("start CHANGELOG.md with ## [Unreleased]")
    releases = {}
    for header, body in zip(sections[3::2], sections[4::2], strict=True):
        match = HEADING.fullmatch(header)
        if not match:
            raise ValueError(f"expected ## [X.Y.Z] - YYYY-MM-DD, got {header!r}")
        version, date = match.groups()
        datetime.date.fromisoformat(date)
        if version in releases or not body.strip():
            raise ValueError(f"empty or duplicate release {version}")
        releases[version] = body.strip() + "\n"
    return releases


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def prepare(base, notes):
    current = entries(Path("CHANGELOG.md").read_text(encoding="utf-8"))
    if not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", base):
        raise ValueError("expected the full previous commit ID")
    if not current or not int(base, 16):
        return
    if not git("ls-tree", "--name-only", base, "--", "CHANGELOG.md"):
        return  # Importing changelog history must not issue releases.
    prior = entries(git("show", f"{base}:CHANGELOG.md"))
    added = current.keys() - prior.keys()
    if not added:
        return
    version = next(iter(current))
    if added != {version}:
        raise ValueError("add exactly one new release immediately below Unreleased")
    numbers = tuple(map(int, version.split(".")))
    if any(tuple(map(int, old.split("."))) >= numbers for old in prior):
        raise ValueError("new release must be newer than previous versions")
    package = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]
    if version != package["version"]:
        raise ValueError(f"{version} does not match Cargo.toml")
    notes.write_text(current[version], encoding="utf-8")
    print(f"v{version}")


if __name__ == "__main__":
    try:
        prepare(sys.argv[1], Path(sys.argv[2]))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"release: {error}")
