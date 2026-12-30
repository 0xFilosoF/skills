"""Synthetic Flow worker. Only the reviewer gets both drafts."""

import json
import sys

packet = json.load(sys.stdin)
task = packet["task"]
inputs = packet["inputs"]
if task == "review":
    cases = inputs["guides"]["value"]["cases"]
    assert len(cases) == 4 and set(cases.values()) == {"pass"}
    result = {"ready_for_editor": True}
else:
    assert list(inputs) == [task + "-brief"]
    draft = inputs[task + "-brief"]["value"]
    assert draft["page"] == {"id": task, "locale": "en"}
    if task == "support" and "feedback" not in packet:
        # Valid citation, wrong policy. The project must detect this independently.
        section = draft["sections"][0]
        section["markdown"] = section["markdown"].replace("14 days", "30 days")
    result = {"draft": json.dumps(draft) + "\n"}
print(json.dumps({"value": result}))
