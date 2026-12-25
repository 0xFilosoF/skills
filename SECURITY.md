# Security

## Private reports

Send a minimal synthetic example through [GitHub private vulnerability
reporting](https://github.com/0xFilosoF/skills/security/advisories/new).
If the channel is unavailable, contact the [maintainer](MAINTAINERS.md)
privately or open a public issue requesting a private channel without disclosing
details. Include the build, platform, expected behavior, observed impact and
steps to reproduce. Omit real tokens, private instructions and client settings.

Until the first release, fixes target `main`. Maintainers should reproduce
reports privately, coordinate a disclosure window and prepare a regression test
alongside the fix.

## Trust boundaries

- Review an unfamiliar publisher, project manifest and lock together before use.
  A matching digest verifies consistency with the recorded bytes. The author of
  a manifest can choose both the source and the expected digest.
- The ryvz binary embeds upstream Markdown and helper files. Read them
  before granting an agent permission to execute commands. Keep credentials
  outside skill directories. Personal roles reference local, unpinned files.
- Use a trusted Git, Cargo, PATH and configuration. Remote selection and source
  maintenance contact GitHub. Building a CLI can execute build scripts. External
  tools and the standalone research launcher run with the caller's permissions.
- Apply changes in a checkout with a single writer. Preflight checks and rollback
  protect against many conflicts. They cannot isolate concurrent processes or
  recover every interrupted write. Keep backups before changing managed files.
- Inspect hook templates before enabling them. Role descriptions and hook
  output are visible to the host. A role is a selection aid and grants no
  additional access.
