"""Drive the real init wizard over a POSIX pseudo-terminal, using only the stdlib."""

import errno
import fcntl
import os
import pty
import select
import signal
import struct
import tempfile
import termios
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("RYVZ_BIN", ROOT / "target/debug/ryvz")).resolve()


def dialog(project, actions, *, expected=0, width=80, args=()):
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(project)
        os.environ.update(TERM="xterm-256color", NO_COLOR="1", HOME=str(project))
        fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 24, width, 0, 0))
        os.execv(BIN, [str(BIN), "init", *args])

    output = bytearray()
    deadline = time.monotonic() + 15

    def read():
        assert select.select([fd], [], [], max(0, deadline - time.monotonic()))[0], (
            "wizard timed out",
            output.decode(errors="replace"),
        )
        try:
            chunk = os.read(fd, 16384)
        except OSError as error:
            if error.errno != errno.EIO:
                raise
            return False
        output.extend(chunk)
        return bool(chunk)

    try:
        for prompt, keys in actions:
            start = len(output)
            while prompt.encode() not in output[start:]:
                assert read(), (prompt, output.decode(errors="replace"))
            # The prompt is flushed before the terminal switches to raw input.
            # An early Ctrl+C would send SIGINT instead of exercising the menu.
            while termios.tcgetattr(fd)[3] & (termios.ICANON | termios.ISIG):
                assert time.monotonic() < deadline, f"waiting for input at {prompt}"
                time.sleep(0.001)
            if callable(keys):
                keys = keys()
            os.write(fd, keys)
        while read():
            pass
    except BaseException:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        raise
    finally:
        os.close(fd)
        _, status = os.waitpid(pid, 0)
    text = output.decode(errors="replace")
    assert os.waitstatus_to_exitcode(status) == expected, text
    return text


def steps(confirm):
    return [
        ("Roles", b"\r"),
        ("Agents", b"\r"),
        ("Options and extra bundles", b"\r"),
        ("Create project files?", confirm),
    ]


with tempfile.TemporaryDirectory() as tmp:
    lab = Path(tmp)
    for n, (actions, code) in enumerate(
        [
            ([("Roles", b"\x1b")], 130),
            ([("Roles", b"\r"), ("Agents", b"\x03")], 130),
            (steps(b"\r"), 0),
            (steps(b"n"), 0),
            (steps(b"\x1b"), 130),
        ]
    ):
        project = lab / str(n)
        project.mkdir()
        dialog(project, actions, expected=code)
        assert not list(project.iterdir()), "cancellation must leave no files"

    project = lab / "default"
    project.mkdir()

    def approve():
        assert not list(project.iterdir()), "wrote before confirmation"
        return b"y"

    text = dialog(project, steps(approve))
    assert "Review installation" in text and "code-review" in text and "[x]" in text
    assert "Bundle · delivery" in text and "Bundle · discovery" in text
    assert "ryvz index and ryvz bundle" in text
    assert {p.name for p in project.iterdir()} == {"ryvz.toml", "ryvz.lock", ".agents"}
    assert {p.name for p in (project / ".agents/skills").iterdir()} == {
        "ryvz",
        "code-review",
        "evidence-driven-engineering",
        "grill-me",
        "grilling",
    }
    text = dialog(project, [], expected=1)
    assert "ryvz.toml" in text and "Space toggle" not in text

    narrow = lab / "narrow"
    narrow.mkdir()
    text = dialog(
        narrow,
        [
            ("Roles", b"jjjj \r"),
            ("Agents", b"\x1b[A \r"),
            ("Options and extra bundles", b" \x1b[B \r"),
            ("Create project files?", b"y"),
        ],
        width=48,
    )
    config = tomllib.loads((narrow / "ryvz.toml").read_text())
    assert config["project"]["agents"] == ["claude-code", "codex"]
    assert config["project"]["minimal"] and config["project"]["openctx"]
    assert set(config["roles"]) == {"engineering", "product", "context"}
    assert [p.name for p in (narrow / ".agents/skills").iterdir()] == ["ryvz"]
    assert "On demand" in text
    # Flags must bypass prompts even with a real TTY and match the default menu.
    flags = lab / "flags"
    flags.mkdir()
    text = dialog(flags, [], args=("--roles", "engineering", "--agents", "codex"))
    assert "Space toggle" not in text
    for name in ("ryvz.toml", "ryvz.lock"):
        assert (flags / name).read_bytes() == (project / name).read_bytes()

    additional = lab / "extra"
    additional.mkdir()
    dialog(
        additional,
        [
            ("Roles", b" \r"),  # Clear engineering.
            ("Agents", b"\r"),
            ("Options and extra bundles", b"jj jjjj \r"),
            ("Individual skills", b" \r"),  # First skill plus the onboarding bundle.
            ("Create project files?", b"y"),
        ],
    )
    selected = tomllib.loads((additional / "ryvz.toml").read_text())
    assert selected["project"]["skills"] == ["ab-testing"]
    assert selected["project"]["bundles"] == ["onboarding"]
    assert selected["roles"] == {}
    assert {p.name for p in (additional / ".agents/skills").iterdir()} == {
        "ryvz",
        "ab-testing",
        "context-terms",
        "code-review",
    }

    # Change a destination while confirmation is open. The transaction must
    # roll back earlier moves and leave the other writer's file in place.
    for name in ["ryvz.toml", ".agents/skills/ryvz/SKILL.md"]:
        race = lab / ("race-" + Path(name).stem)
        race.mkdir()
        target = race / name

        def concurrent_edit(target=target):
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("someone else's work")
            return b"y"

        text = dialog(race, steps(concurrent_edit), expected=1)
        assert "during sync" in text
        assert target.read_text() == "someone else's work"
        assert {p for p in race.rglob("*") if p.is_file()} == {target}
        assert not list(race.glob(".ryvz-*"))

    collision = lab / "collision"
    path = collision / ".agents/skills/code-review"
    path.mkdir(parents=True)
    (path / "local.md").write_text("mine")
    text = dialog(collision, steps(b"y")[:-1], expected=1)
    assert "unmanaged" in text and "Create project files?" not in text
    assert (path / "local.md").read_text() == "mine"
    print(
        "Terminal selections, flag parity, cancellation, collisions and rollback passed."
    )
