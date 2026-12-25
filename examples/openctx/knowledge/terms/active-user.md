---
type: Term
title: Active user
x-openctx-roles: ["reviewer", "product"]
x-openctx-paths: ["src/metrics/**"]
---
Count a signed-in user once per UTC day when they create, edit or share a
document. Signing in alone does not count. Editing three documents on the
same day still counts as one active user.
