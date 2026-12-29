---
type: Term
title: Team PDF allowance
verified:
  - by: human:fixture
    at: "2026-12-01"
x-openctx-paths: ["src/export.mjs"]
---
Approved for Atlas. Apply the allowance only to workspaces on the Team
plan created at or after 2027-02-01T00:00:00Z. Earlier workspaces keep
their existing terms, including when a member joins later. All other
plans keep their existing behavior.

One workspace shares 50 successful PDF exports across all members per
calendar month in UTC. Use the request instant. Unused exports do not
carry over. Do not allow concurrent requests to exceed the cap.

For covered workspaces, replay a successful request's result without
rendering or charging again, including in a later month or after reaching
the limit. Concurrent retries of a pending request share its result.
A failed render consumes no quota and its request can be retried.
