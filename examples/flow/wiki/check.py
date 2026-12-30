"""Validate every internal draft. This project's generated sections are verbatim."""

import argparse
import json
from pathlib import Path
import subprocess
import sys


def require(condition, reason):
    if not condition:
        sys.exit(reason)


def openctx(*args, draft=None):
    result = subprocess.run(
        ["openctx", "--config", "workspace.toml", "--format", "json", *args],
        input=draft, capture_output=True, text=True, timeout=30,
    )
    # A missing tool, revoked grant or stale source requires host intervention.
    # Do not log source excerpts or consume the writer's repair budget.
    require(result.returncode == 0, "OpenCtx refused the source or draft. Check eligibility and citations.")
    return json.loads(result.stdout)


def check(files, permissions):
    snapshot = openctx("check", "--strict")["snapshot_id"]

    def wiki(command, *args, draft=None):
        return openctx("wiki", command, "--permissions", permissions, "--expect-snapshot", snapshot,
                       *args, draft=draft)

    pages = wiki("plan")["pages"]
    require(pages and all(page["blockers"] == [] for page in pages), "Blocked or empty wiki plan")
    expected = {f'{p["id"]}.{p["locale"]}.json': p for p in pages}
    require(len(expected) == len(pages) and files.keys() == expected.keys(), "Draft inventory mismatch")
    cases = {}
    for filename, page in expected.items():
        name, locale = page["id"], page["locale"]
        prefix = f"{name}-{locale}"
        current = wiki("draft", "--page", name, "--locale", locale)
        candidate = files[filename]
        validation = wiki("validate", "--draft", "-", draft=candidate)
        require(validation["valid"] is True and validation["page"] == current["page"]
                and validation["input_digest"] == current["input_digest"] == page["input_digest"],
                "Unexpected page or changed inputs")
        cases[prefix + "-citations"] = {"status": "pass"}
        # A writer can keep valid citations and still change a number or add private copy.
        exact = json.loads(candidate)["sections"] == current["sections"]
        cases[prefix + "-wording"] = ({"status": "pass"} if exact else
                                     {"status": "fail", "reason": "Restore the approved wording from your brief."})
    require(len(cases) == 2 * len(pages), "Ambiguous case names")
    return cases


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--permissions", default="permissions.toml")
    parser.add_argument("--drafts", type=Path, help="Recheck an exported directory outside Flow")
    options = parser.parse_args()
    if options.drafts:
        paths = list(options.drafts.iterdir())
        require(all(p.is_file() and not p.is_symlink() for p in paths), "Expected regular drafts")
        results = check({p.name: p.read_text(encoding="utf-8") for p in paths}, options.permissions)
        require(all(case["status"] == "pass" for case in results.values()), "Unapproved wording")
        print(json.dumps({"pages": len(paths), "requires_human_review": True}))
    else:
        packet = json.load(sys.stdin)
        require(packet["check"] == "guides", "Unexpected check")
        print(json.dumps({"cases": check(packet["artifacts"], options.permissions)}))
