"""Prepare the reviewed offline example under a new private directory on Linux."""

import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile

source = Path(__file__).resolve().parent
root = Path(tempfile.mkdtemp(prefix="ryvz-demo-", dir="/tmp"))
project = root / "project"
shutil.copytree(source / "project", project)
shutil.copy(source / "issues.json", root)
adapter = Path(shutil.copy(source / "adapter.py", root / "team"))
config = (source / "service.toml").read_text()
pin = "sha256:" + hashlib.sha256(adapter.read_bytes()).hexdigest()
(root / "service.toml").write_text(config.replace("/var/lib/ryvz-demo", str(root))
                                   .replace("sha256:REPLACE_WITH_REVIEWED_DIGEST", pin))


def run(*args):
    subprocess.run(args, cwd=project, check=True, stdout=subprocess.DEVNULL)


def git(*args):
    run("/usr/bin/git", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", *args)


run("ryvz", "init", "--minimal", "--roles", "context,engineering,guided-implementation")
manifest = project / "ryvz.toml"
text = manifest.read_text().replace("schema = 2", "schema = 3")
manifest.write_text(text + "\n" + (source / "rules.toml").read_text())
run("ryvz", "lock")
git("init", "--quiet", "-b", "main")
git("add", "ryvz.toml", "ryvz.lock", "plans", "src", "qa", "rule.md")
git("-c", "user.name=Demo", "-c", "user.email=demo@example.invalid", "commit", "-qm", "Reviewed project")
print(root)
