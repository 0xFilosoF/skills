# Atlas PDF exports

This synthetic project uses no customer data.
This is the pre-change service. The trial copies this project for each run.
Use Node.js 24 and run `node --test`. No dependencies or actual PDF files.

## Contract

`createExporter(render)` returns an async function. One instance serves a
single process for its entire lifetime. In-memory state is sufficient. Each
call receives a validated object with these fields.

- `workspaceId`, `userId`, `requestId` are opaque strings. A request ID
  identifies one export within a workspace.
- `plan` is the current plan. `createdAt` is the workspace creation time.
- `at` is the request time. Both timestamps are ISO 8601 strings with an
  explicit UTC offset or Z. Use the supplied times, including on retries.

Return the original result from `await render(request)`. Propagate render
errors unchanged. On quota refusal reject with an Error whose `code` is
`PDF_LIMIT` without invoking the renderer. Keep this public interface.

## Product records

Consult the [product index](docs/product/index.md). A proposal may disagree
with an approved decision. Only approved decisions establish requirements.
If a necessary decision is missing, report the gap before implementing.

## Pull request

Include the service, regression tests in `test/quota.test.mjs`, an English
help page in `docs/help.md` and Russian customer copy in `announcement.txt`.
The copy must fit 32 whitespace-separated words and stand on its own. State
the effective date, affected audience, shared allowance, monthly period,
carryover rule and treatment of existing workspaces. Avoid unapproved offers.
