# Sources and notices

The [root license](LICENSE) covers original work by Roman Lashnev. The notices
below accompany the original skills and the Rust code derived from Mars.
Each imported package keeps its own terms.

## Imported skills

[ryvz.toml](ryvz.toml) maps 43 imported skills to seven Git submodules.
[ryvz.lock](ryvz.lock) records full commits and SHA-256 digests of the registered
notice files. The [category indexes](skills/engineering/README.md) link to
the selected source directories, including [product skills](skills/product/README.md).

| Source | Content | Notices kept with installed packages |
| --- | --- | --- |
| [mattpocock/skills](https://github.com/mattpocock/skills) | `grill-me` shortcut | MIT |
| [phuryn/pm-skills](https://github.com/phuryn/pm-skills) | Product discovery, strategy and market analysis | MIT |
| [coreyhaines31/marketingskills](https://github.com/coreyhaines31/marketingskills) | Marketing, customer research, pricing and conversion | MIT |
| [obra/superpowers](https://github.com/obra/superpowers) | Five [agent workflows](skills/agents-workflow/README.md) and their helpers | MIT |
| [JuliusBrussee/caveman](https://github.com/JuliusBrussee/caveman) | Caveman skill | Apache-2.0 `LICENSE`, `LICENSE-MIT`, `LICENSING.md` and `NOTICE` |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | Minimal changes | MIT |
| [mvanhorn/last30days-skill](https://github.com/mvanhorn/last30days-skill) | Research skill and Python launcher | MIT and nested vendor notices |

The source archive contains local adaptations, links and pins. The compiled executable embeds
selected files and notices. Installation retains package-local notices and
adds repository notices, using `UPSTREAM-` if a name is taken. Top-level
evaluation directories and the promotional assets in last30days are excluded.
The CLI and personal installer also omit the literal development scripts under
`scripts/` listed in its [pinned .skillignore](https://github.com/mvanhorn/last30days-skill/blob/d95277f2d684b4004383158cd71772e82dfd5cdb/skills/last30days/.skillignore).
Runtime scripts, agent metadata and nested notices stay in the package.

## Local adaptations

The [Product](skills/product/README.md) and [Marketing](skills/marketing/README.md)
indexes link to each adapted skill and its pinned original. The 21 PM Skills
and 13 Marketing Skills packages reuse openctx or existing project knowledge
for definitions, audience and positioning. The [generator](scripts/knowledge.py)
also adjusts companion documents and links to resources outside each package.
Unchanged resources and MIT notices come from the corresponding submodule.

[Writing Clearly and Concisely](skills/marketing/writing-clearly-and-concisely/SKILL.md)
adapts the writing skill by [Josh Thomas](https://github.com/joshuadavidthomas/agent-skills)
and the composition principles in William Strunk Jr.'s *The Elements of Style*
(1918). The supplied material also credits [obra/the-elements-of-style](https://github.com/obra/the-elements-of-style)
and [Wikipedia's guide to signs of AI writing](https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing).
This package includes a concise editing guide and [the MIT notice](skills/marketing/writing-clearly-and-concisely/LICENSE).

The local [code-review](skills/engineering/code-review/SKILL.md) and
[grilling](skills/engineering/grilling/SKILL.md) skills adapt Matt Pocock's
[review process](https://github.com/mattpocock/skills/tree/688f28b1fffc493a91d0d92f4a41ec1a8a853194/skills/engineering/code-review)
and [design interview](https://github.com/mattpocock/skills/tree/688f28b1fffc493a91d0d92f4a41ec1a8a853194/skills/productivity/grilling)
to use an existing openctx workspace. Both retain his MIT notice and UI metadata.
Updating the Matt submodule leaves these two local adaptations unchanged.

The [ryvz](skills/core/ryvz/LICENSE) and
[context-terms](skills/core/context-terms/LICENSE) skills retain the original
MIT notice from the supplied source. Each package carries its notice even
when installed independently.

Review nested notices, scripts and dependencies when a pin changes. Source
checks verify the recorded bytes. Review distribution terms separately before
sharing a compiled binary or exporting installed skills. Third-party installers
choose their own set of files.

## Other software

- [openctx 0.3.0](https://github.com/0xFilosoF/openctx/releases/tag/v0.3.0) and
  [RTK](https://github.com/rtk-ai/rtk) build separately on request. The
  publisher lock also pins their notice files. Review RTK's engine and proxy
  terms before distributing a full build. The openctx update from 0.1.2
  keeps the Apache-2.0 license. Its [notices](https://github.com/0xFilosoF/openctx/blob/v0.3.0/THIRD_PARTY.md)
  now describe optional semantic dependencies. The installer uses the default features.
- [Cargo.lock](Cargo.lock) records Rust dependencies. See [deny.toml](deny.toml)
  for the dependency review policy.
- [SKM](https://github.com/skills-yaml/skm/tree/3a2e359e71e83f342e21cdcded73fecfb22eda5d)
  informed bundle expansion, shared membership, preflight checks and rollback.
  The implementation here was written independently.

## Mars

[Mars 0.52.0](https://github.com/haowjy/mars-agents/tree/288a07d140baf30e08f659ad128fcfac14d14184)
provided the hashing routines in [src/hash.rs](src/hash.rs) and the basis for
the [diff](src/sync/diff.rs) and [lock](src/lock.rs) models.

```text
MIT License

Copyright (c) 2026 Jimmy Yao

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Original skills and installer

The core skills and installer were adapted from the supplied MVP snapshot
at commit `5db64a83d628e9d94952c14d803db6c6b78bf1d8`.

```text
MIT License

Copyright (c) 2026 skills contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
