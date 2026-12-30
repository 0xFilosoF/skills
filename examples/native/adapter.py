#!/usr/bin/python3 -I
"""Deterministic Flow JSON fixture for a disposable Linux host. No API calls."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

packet = json.load(sys.stdin)
inputs = {name: item["value"] for name, item in packet["inputs"].items()}
task = packet["task"]
baseline = Path("src/chart/accept.mjs")


def evaluate(source):
    # This fixture interprets only the two exact modules below.
    initial = "export const accept = (event, active) => event.token === active.token"
    assert source.strip() in (initial, initial + " && event.generation === active.generation")
    checks = """
    const active = { token: 'A', generation: 3 }
    console.log(JSON.stringify([
      accept({ token:'A', generation:1 }, active),
      accept({ token:'B', generation:3 }, active),
      accept({ token:'A', generation:3 }, active)
    ]))
    """
    return json.loads(subprocess.check_output(
        ["/usr/bin/node", "--input-type=module"], input=(source + "\n" + checks).encode(), timeout=5
    ))


def digest():
    return hashlib.sha256(inputs["code"]["source"].encode()).hexdigest()


def answer():
    if task == "rules":
        return {"value": {"rule": packet["documents"]["rule.md"]}}
    if task == "repro":
        return {"value": {"reproduced": evaluate(baseline.read_text())[0]}}
    if task == "code":
        text = baseline.read_text().strip()
        if "feedback" in packet:
            assert packet["feedback"]["from"] == "qa"
            text += " && event.generation === active.generation"
        return {"value": {"source": text + "\n"}}
    if task == "qa":
        if evaluate(inputs["code"]["source"]) != [False, False, True]:
            return {"return": {"code": "The old A tick passed. Check the generation too."}}
        return {"value": {"passed": True, "cases": 3, "digest": digest()}}
    if task == "review":
        qa = inputs["qa"]
        if "artifacts" in qa:
            match = qa["artifacts"][str(baseline)] == "sha256:" + digest()
        else:
            match = qa["digest"] == digest()
        return {"value": {"ready": match}}
    raise ValueError("Unknown task")


print(json.dumps(answer()))
