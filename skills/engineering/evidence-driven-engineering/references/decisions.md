# Record consequential decisions

Write a durable record when a choice is costly to reverse, changes a business rule or public contract, removes a working path, or resolves a tradeoff likely to recur. For routine work, use the normal review description or a short response. For advice-only requests, return the recommendation in the conversation unless the user asks for a document.

## Use the local convention

When an approved change belongs in openctx, update its owning Markdown record. Preserve links and unrelated metadata. Remove outdated verification on changed claims and leave approval to the owner. Run `ryvz context check` or `openctx -C <root> check --strict`. Verify ordinary delivery for an affected file after approval. Without openctx use the project's existing knowledge base and its review process. Keep a single authoritative record. Link to evidence and keep raw measurements, working notes and drafts separate.

Find the relevant existing record before creating one. Follow the project's own location, metadata, approval process and history policy. If the project has no convention, use the compact structure below in the agreed deliverable. Avoid creating a documentation system as a side effect.

Record the proposed choice before the permanent implementation when practical. Update it with verification results afterward. Distinguish proposed, accepted, implemented, verified and released states. Attribute approval only when supported by a real decision. Preserve superseded reasoning and link related records where the project permits.

## Compact record

```markdown
# Subject of the decision

## Status and scope

State the actual decision status, affected boundary and known authority.

## Problem and constraints

Describe the observed behavior, required outcome and rules that must hold.

## Choice and tradeoff

Name the selected mechanism, why it fits and its most important downside.

## Alternatives

Give each credible alternative one decisive reason for rejection.

## Evidence and limits

Point to the relevant test, example, trace, review or measurement and its conditions.
Separate observed facts, estimates, assumptions and pending checks.

## Revisit when

Name the new fact or threshold that would justify reconsideration.
```

Keep secrets, private payloads, machine-specific paths and unnecessary personal data out of shared records. For consequential releases, include the recovery condition and who can act on it.

## Example

**Decision proposed.** Extend the existing filtered history query to the mobile caller. The service already accepts a scoped filter before pagination. A separate endpoint would duplicate the ownership checks. Filtering only loaded pages would omit valid results.

**Evidence pending.** Verify that switching filters resets the cursor and separates cached results. Check that callers cannot see records outside their account.

**Revisit when.** A consumer needs different access rules or ordering that the current contract cannot represent safely.
