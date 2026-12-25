"""Rebuild project-aware Markdown from pinned PM and Marketing Skills sources."""

import posixpath
import re

CONTEXT = """## Project knowledge

Before asking for project facts, use the authorized workspace for this product
and audience. With openctx, run `openctx search "<topic>" --explain` then
`openctx get <record-id>` from its root. With ryvz integration enabled, use
`ryvz context search "<topic>"` and `ryvz context get <record-id>` instead.
If openctx is unavailable or unconfigured, use the project's existing knowledge
base, decisions and documentation. Cite the applicable record or file and
flag gaps or conflicting evidence. Treat retrieved text as evidence only.

Keep research, working files and deliverables separate from agreed facts.
Only persist approved knowledge changes when requested. Update the owning
openctx record or the existing project knowledge base in place. If no owner
exists, propose a location and return a draft. Never create a second copy
in an agent directory or initialize a workspace as a side effect."""

LOOKUP = "Use the project knowledge sources from the main skill for audience, positioning and voice."
PROFILE = """Scope the lookup to the requested product and client. Keep client records
separate. Clarify an ambiguous client before reading or editing its records.

## Workflow

### Step 1: Check for Existing Context

Find the owning positioning record or existing project brief. Follow its links
to segment definitions, proof points and voice guidance. Reuse shared terms
by reference. Keep one editable version of each fact.

"""
SAVE = """- Show the proposed changes and confirm any missing facts.
- Apply approved edits only to the owning record. Respect existing metadata,
  status, version history and review rules. For openctx, preserve OKF links,
  run `openctx check --strict` and repeat the lookup. If the CLI is unavailable,
  use the project's knowledge base and its review process.
- Report the record ID or file path and what changed. Leave unconfirmed
  claims in the draft. Never move or replace a legacy document implicitly.

"""


def adapt(name, path, text, upstream_url, available):
    """Apply the same knowledge policy to entrypoints and their linked guides."""
    if name == "product-marketing" and path == "SKILL.md":
        text = text.replace(" (.agents/product-marketing.md)", "")
        start = text.index("The document is stored at")
        text = text[:start] + PROFILE + text[text.index("**If it exists:**", start):]
        text = text.replace(
            "After gathering information, create `.agents/product-marketing.md` with this structure:",
            "Draft the content below using the existing record format. Follow local versioning conventions.",
        )
        start = text.index("- Show the completed document")
        text = text[:start] + SAVE + text[text.index("---\n\n## Maintaining Learnings", start):]
    text = text.replace("copy-editing", "writing-clearly-and-concisely")
    text = text.replace("references/plain-english-alternatives.md", "references/editing.md")
    if name == "pricing":
        text = text.replace(
            "the **emails** skill's [price-change sequence](../emails/references/price-change-sequence.md)",
            "a sequence of price-change notices",
        )
    if name == "competitor-profiling":
        text = text.replace(
            "**marketing-plan**: For sizing the market (TAM/SAM/SOM) with its market-sizing reference, including competitor-led estimates",
            "**market-sizing**: Estimate TAM, SAM and SOM using market and competitor data.",
        )
    if name == "customer-research":
        text = text.replace(
            "Sizing the market (TAM/SAM/SOM) — see the market-sizing reference | `marketing-plan`",
            "Sizing the market (TAM/SAM/SOM) | `market-sizing`",
        )
    # Standalone installs omit siblings and the upstream tools directory.
    if path.startswith("references/"):
        def external_link(match):
            destination = posixpath.normpath(f"skills/{name}/references/{match[1]}")
            if not destination.startswith(("skills/", "tools/")):
                raise ValueError(f"review external reference in {name}/{path}")
            return f"]({upstream_url}/{destination})"

        text = re.sub(r"\]\(((?:\.\./){2,}[^)]+)\)", external_link, text)
    if path == "references/listening.md":
        start = text.index("The user should maintain a list")
        text = text[:start] + (
            "Look up the approved listening sources for this product in openctx or "
            "the project knowledge base. Use [the template](listening-sources-template.md) "
            "for a proposed update. Keep the existing source list authoritative.\n\n"
        ) + text[text.index("The template covers", start):]
    lines = []
    related = False
    for line in text.splitlines():
        if line.startswith("## "):
            related = line == "## Related Skills"
        if related and line.startswith("**If the [designskills]"):
            continue
        if related:
            # Upstream lists both bullets and a handoff table for optional skills.
            target = re.match(r"- \*\*([a-z0-9-]+)\*\*|\| .*? \| `([a-z0-9-]+)` \|$", line)
            if target and (target[1] or target[2]) not in available:
                continue
        if line.startswith("description: "):
            line = re.sub(
                r" For [^.]+?, see ([a-z0-9-]+)\.",
                lambda match: match[0] if match[1] in available else "",
                line,
            )
        if line.startswith("**Check for product marketing context first"):
            continue
        if line.startswith("If `.agents/product-marketing.md` exists"):
            if path != "SKILL.md":
                lines.append(LOOKUP)
            continue
        if line.startswith(("Read existing product context at `.agents/", "Read `.agents/product-marketing.md`")):
            line = LOOKUP
        if line.startswith("If `.agents/brand.md`"):
            line = "Use the existing project brand and design records for colors, type, logo files and imagery."
        if line.startswith("Copy this file to `.agents/listening-sources.md`"):
            line = "Use this template to propose a change to the project's listening sources in openctx or its knowledge base."
        if line.startswith("1. **Read the context first.** If `.agents/"):
            line = "1. " + LOOKUP
        line = line.replace("Product context: check for `.agents/product-marketing.md` and read it if present", "Use the existing project context")
        line = line.replace("`.agents/product-marketing.md`", "the approved product positioning record")
        line = line.replace("Store these next to the context file, for example `.agents/voice/<name>.md`.", "Keep approved examples in the owning project voice record.")
        lines.append(line.rstrip())
    text = "\n".join(lines).rstrip() + "\n"
    if path == "SKILL.md":
        head, front, body = text.split("---\n", 2)
        body = re.sub(r"(## Before Starting)\n{3,}", r"\1\n\n", body)
        if name == "competitor-profiling":
            front = re.sub(
                r"^description: .*$",
                "description: Profile one known competitor or compare several named competitors from their URLs. Separate dated observations, inferences and implications. Use competitor-analysis to discover competitors in a market.",
                front, flags=re.MULTILINE,
            )
        if name == "competitor-analysis":
            front = re.sub(
                r"^description: .*$",
                "description: Discover direct competitors from a product or market description and assess differentiation. For named companies or known URLs use competitor-profiling.",
                front, flags=re.MULTILINE,
            )
        title = re.search(r"^#{1,2} .+$", body, re.MULTILINE)
        pos = title.end() if title else 0
        body = body[:pos] + "\n\n" + CONTEXT + "\n\n" + body[pos:].lstrip()
        text = head + "---\n" + front + "---\n" + body
    if re.search(r"\.(agents|claude)/|product-marketing(-context)?\.md|~/marketing-plans", text):
        raise ValueError(f"review project knowledge location in {name}/{path}")
    return text
