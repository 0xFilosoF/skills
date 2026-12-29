# What would a team lose by removing ryvz?

A developer, an agent and a CI job can use the same command to verify a
team procedure before starting work. A single user with reviewed files in
Git may already have everything they need.

The [delivery trial](pdf-trial.md) gives both setups the same automation,
including review and repairs. Both let an eligibility error through. A
reviewer in the plain request variant found a counterexample. Once the
team wrote a test for it, both setups could reuse it. A useful CLI should
help another team discover and verify that requirement with less custom setup.

The portable part worth testing is a way to deliver the exact procedure,
the version of the applicable decision and a check the receiving project
can run. The team owns what happens on the 51st export. Agents can use
ordinary skills to understand when that check applies. The workflow runner
must decide whether a failed check prevents approval.

## Where a command helps

| Boundary | What works today | Remaining cost or risk |
| --- | --- | --- |
| Company procedure | Two fresh projects restored the same refund procedure from one local publisher. Both produced identical guidance. | We had to describe a publisher, include the ryvz entry and provide a publisher lock. A plain skill folder alone failed `init --from`. Private `local:` references remain mutable. |
| Different clients | Five simulated host events exposed the same index for a non-coding task. A script could request the same prompt without a hook. | The live trial used one client. An index does not prove that the client reads a skill or follows a decision. |
| Edited procedure | A focused `ryvz prompt` refused a change to the packaged script even when the instructions stayed intact. Editing only `SKILL.md` also blocked the prompt. `onboard` preserved that edit. | A client reading files directly can skip the check. The team must also distribute a compatible build for on-demand skills. |
| Revised decision | Changing the refund period from 14 to 7 days left the ordinary `--doc` prompt byte-identical. `git hash-object --no-filters terms.md` detected the change. | The prompt keeps a path. Check the source revision at the receiving end. With optional openctx, a required path policy can block unreviewed evidence. |
| Delivery | The external runner writes a candidate, runs tests, routes findings and requires approval of the tested snapshot. | The CLI has no workflow state or knowledge of PDF limits, customer promises or merge criteria. Keep those checks with the project. |

## Can an ordinary skill automate the same check?

Yes. In the [refund experiment](../tests/pdf/portability.test.mjs) a team
provided a `SKILL.md` and a small Node script to check the number of days
quoted in a reply. We installed the same files through ryvz and Vercel
Skills. In both cases the caller could run the same command from the project
root, with no role or model involved.

```sh
node .agents/skills/refund-check/scripts/check.mjs 14
```

The script accepted 14 under the original terms. After the receiver changed
the terms to 7, the same prompt was still available. The script rejected 14
and accepted 7. A team has to supply that business rule and arrange for the
caller to run it. Packaging a skill alone does neither.

In `skills@1.13.1`, `use` printed a prompt without installation. A frozen
install restored both modified files from the unchanged local source.
A team should decide whether to restore edits or stop for review. See the
[offline commands](../tests/pdf/README.md#offline-checks) to reproduce both paths.

## What about project evidence?

With openctx 0.3.0 we also changed the approved PDF allowance from 50 to
100 while retaining its review metadata. The next packet exposed the new
value and a different snapshot. Marking the decision as a draft then
blocked the prompt. Consumers still need to compare snapshots. Metadata
alone cannot tell them whether a person actually reviewed a text edit.

The distinction also applies to [ryvz tools](../src/cli/tools.rs). It reports
whether openctx and RTK are on PATH. The [context adapter](../src/context.rs)
can run an explicit openctx query. The [prompt builder](../src/prompt.rs)
prepares text. A host such as Codex CLI still handles execution.

## Existing alternatives

- The [Agent Skills format](https://agentskills.io/specification) already
  supports [scripts and commands](https://agentskills.io/skill-creation/using-scripts).
  An agent can follow ordinary instructions and call a project CLI directly.
  The [reference CLI](https://github.com/agentskills/agentskills/blob/main/skills-ref/README.md)
  can turn skill directories into a discovery list for a system prompt.
- [Vercel Skills](https://github.com/vercel-labs/skills/blob/main/docs/commands.md)
  covers installation, locks and one-skill prompts. [Mars](https://github.com/haowjy/mars-agents)
  resolves dependencies and creates host-specific files.
  [SKM](https://github.com/skills-yaml/skm) distributes a shared selection.
- [OpenSpec](https://github.com/Fission-AI/OpenSpec) and
  [Spec Kit](https://github.com/github/spec-kit) organize work around specifications.
  [GitHub Agentic Workflows](https://github.com/github/gh-aw) compiles Markdown
  into Actions. [Symphony](https://github.com/openai/symphony) coordinates
  tracker work and evidence. These runners are potential consumers of a CLI.
- [Stripe's account of Minions](https://stripe.dev/blog/minions-stripes-one-shot-end-to-end-coding-agents-part-2)
  illustrates why companies automate predictable steps around agents. It
  does not measure demand for another tool.

In a convenience sample checked on 2026-12-29, eight of twelve repositories
had a December commit. None was marked archived. The links show the commits
we found and their month and day in 2026. A maintenance commit says little
about adoption, willingness to pay or responsiveness to contributors.

| Area | Sampled commits |
| --- | --- |
| Instructions and packages | [vercel-labs/skills (12-29)](https://github.com/vercel-labs/skills/commit/d39719a60cc463f507bec94c362b15b2bdd08a4e), [numman-ali/openskills (01-18)](https://github.com/numman-ali/openskills/commit/57d933a4f0d5c8659bd8b285f50fb9554360f0b3), [haowjy/mars-agents (12-29)](https://github.com/haowjy/mars-agents/commit/3b6a3b953024e1e7c1a705a49d387d9fbb10bbac), [skills-yaml/skm (12-02)](https://github.com/skills-yaml/skm/commit/3a2e359e71e83f342e21cdcded73fecfb22eda5d), [rohitg00/skillkit (06-02)](https://github.com/rohitg00/skillkit/commit/d2e5c346f73325c326820efd3188dcf2b6eb704f) |
| Selection and evaluation | [mhingston/skillrouter (10-01)](https://github.com/mhingston/skillrouter/commit/a90423bb211cfbe390f530fccbc69c18e6a60407), [google/skill-reach (12-20)](https://github.com/google/skill-reach/commit/aa9bd3cc847827bc29963320ce227c9ee7c23d72) |
| Team workflows | [danh121097/squad-skills (12-02)](https://github.com/danh121097/squad-skills/commit/668aa268c52315abc0f5c007ec4997b1daa1530b), [JsonLee12138/agent-team (03-22)](https://github.com/JsonLee12138/agent-team/commit/4418944aaff7696bfb2cec18db747ade50817966), [bmad-code-org/BMAD-METHOD (12-23)](https://github.com/bmad-code-org/BMAD-METHOD/commit/2047f07bc848a1f92fa28790237092cf3d260427), [github/spec-kit (12-22)](https://github.com/github/spec-kit/commit/571736d35db0f0611f2faf90bc0703f2eb632670), [Fission-AI/OpenSpec (12-29)](https://github.com/Fission-AI/OpenSpec/commit/7c853de78c51fc31a2728296f38eae754b9798d5) |

The [parallel team trial](team-trial.md) tests one of these boundaries with
eight participants. It includes a real Rift workspace check and four
independent shared journals.

## Decision for the next pilot

Start with a team that already maintains its own instructions and uses more
than one client or repository. Let them bring an ordinary skill, a business
decision and their existing tests. The smallest useful prototype would
prepare a machine-readable list of selected procedures, prerequisites,
document revisions and required checks. A receiving script should be able
to verify that list, name a changed input and stop before a model call.
Keep Markdown as the human-readable output and openctx optional.

Compare this with a Git commit, native skill locks and the same check script.
Count real stale handoffs prevented, false stops, setup and maintenance time,
review minutes and cost per accepted change. Require a second team to reuse
the command without copying the first team's workflow logic. If the simpler
setup catches the same errors with less work, keep the skills usable alone
and defer a larger CLI.

Only propose a shared field after the same missing information affects
multiple implementations. Follow the [contribution guidance](https://github.com/agentskills/agentskills/blob/main/CONTRIBUTING.md)
and existing discussions on [tool dependencies](https://github.com/agentskills/agentskills/issues/485)
and [workflow state](https://github.com/agentskills/agentskills/discussions/411).
Both proposals are outside the current format.
