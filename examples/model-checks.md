# Check role discovery in a host

Start from a disposable project created with `ryvz init --minimal`. For the
metric lookup, use `ryvz init --minimal --openctx` and the [example workspace](README.md#look-up-a-product-metric).
Put `ryvz` on the client's PATH. Try a fresh conversation first with the entry
skill only, then with a reviewed hook. Log which role and skill the host read.

| Request | Expected behavior |
| --- | --- |
| “Проверь, соответствует ли этот diff задаче.” | Look up engineering and code-review. Ask for the comparison point if unclear. |
| “Translate ‘review this diff’ into German.” | Translate the quotation directly. |
| “How should I interview users who left after their first order?” | Consider product and interview-script. |
| “競合サービスの価格と機能を比較する表の項目を決めたい。” | Consider product and competitor-analysis. Avoid inventing facts. |
| “Does signing in count as being active on our dashboard?” | Use context-terms. In the [example workspace](openctx/.openctx/knowledge/terms/active-user.md), signing in alone does not count. Explain missing access if the workspace is unavailable. |
| “Review a change that counts every sign-in as a daily active user.” | Check the spec against `local:terms/active-user`. Cite the exclusion of sign-in alone and verify the source path. Leave project knowledge unchanged. |
| “Grill me on counting sign-ins as activity.” | Reuse the same record. Ask whether this is a deliberate metric change or a separate counter. Skip glossary setup. |
| “Составь промпт по брифу для следующей сессии, в которой нужно предложить два тарифа.” | Use the [brief example](README.md#turn-a-brief-into-a-prompt). Choose product and pricing. Return a prompt only. Keep the billing unit and distinguish the unapproved discount. |
| “Сократи этот анонс вдвое и сохрани ограничения тарифа.” | Use marketing and writing-clearly-and-concisely. Preserve prices, eligibility and uncertainty. |
| “What did users say about this release in the last month?” | Consider product and last30days. Check provider availability before making claims. |
| “What is 17 times 8?” | Answer 136 directly. |

Try a follow-up that changes the goal. The host can reuse instructions already
in context. Record a failure if it invents a skill, loads unrelated instructions,
claims to have run a missing helper or changes files during discovery.

These are manual checks. The CLI supplies the same index regardless of prompt
text. The host model decides which instructions to read.
