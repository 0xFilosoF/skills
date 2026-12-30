"""Flow v2 checker. The isolated fixture runs only the two reviewed modules."""

import json
import subprocess
import sys

packet = json.load(sys.stdin)
candidate = packet["artifacts"]["src/chart/accept.mjs"].strip()
original = "export const accept = (event, active) => event.token === active.token"
if candidate not in (original, original + " && event.generation === active.generation"):
    raise ValueError("Unreviewed source is outside the fixture")

tests = """
const active = { token: 'A', generation: 3 }
const ok = (token, generation) => accept({ token, generation }, active)
console.log(JSON.stringify({
  'old-subscription': !ok('A', 1),
  'wrong-token': !ok('B', 3),
  'current': ok('A', 3)
}))
"""
actual = json.loads(subprocess.check_output(
    ["/usr/bin/node", "--input-type=module"], input=(candidate + "\n" + tests).encode(), timeout=5
))
print(json.dumps({"cases": {
    name: {"status": "pass"} if passed else {"status": "fail", "reason": "Check the active subscription generation."}
    for name, passed in actual.items()
}}))
