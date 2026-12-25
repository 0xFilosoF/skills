//! The current `[agents]` and `[skills]` tables and the source pins they actually use.

use {
    super::{Definitions, Names, commit_id, valid},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    std::collections::BTreeMap,
};

/// An imported skill must name both a registered source and its directory.
#[derive(Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Skill {
    Local {
        category: String,
    },
    Imported {
        category: String,
        source: String,
        path: String,
        #[serde(default)]
        overrides: Names,
    },
}

impl Skill {
    pub fn category(&self) -> &str {
        match self {
            Self::Local { category } | Self::Imported { category, .. } => category,
        }
    }

    pub fn import(&self) -> Option<(&str, &str)> {
        match self {
            Self::Imported { source, path, .. } => Some((source, path)),
            Self::Local { .. } => None,
        }
    }

    pub fn overrides(&self) -> impl Iterator<Item = &String> {
        match self {
            Self::Imported { overrides, .. } => Some(overrides),
            Self::Local { .. } => None,
        }
        .into_iter()
        .flatten()
    }
}

/// A publisher is never serialized into a team project.
#[derive(Debug)]
pub(crate) struct Publisher {
    pub agents: BTreeMap<String, String>,
    pub skills: BTreeMap<String, Skill>,
    pub definitions: Definitions,
}

impl Publisher {
    /// Decode the two publisher tables and check all cross-references.
    pub fn from_table(mut table: toml::Table) -> Result<Self> {
        ensure!(
            !table.contains_key("project"),
            "expected a publisher, found [project]"
        );
        ensure!(
            !table.contains_key("tools"),
            "use install.sh for optional tools"
        );
        let publisher = Self {
            agents: table
                .remove("agents")
                .context("missing [agents]")?
                .try_into()
                .context("invalid [agents]")?,
            skills: table
                .remove("skills")
                .context("missing [skills]")?
                .try_into()
                .context("invalid [skills]")?,
            definitions: Definitions::from_table(table)?,
        };
        publisher.validate()?;
        Ok(publisher)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.agents.is_empty() && self.agents.keys().all(|id| valid(id)),
            "missing or invalid agent ID"
        );
        ensure!(self.skills.contains_key("ryvz"), "missing ryvz entry");
        for (id, skill) in &self.skills {
            ensure!(
                valid(id) && valid(skill.category()),
                "invalid skill or category for {id}"
            );
            if let Some((source, path)) = skill.import() {
                ensure!(
                    valid(source) && safe_path(path),
                    "invalid source or path for {id}"
                );
                if skill.overrides().next().is_some() {
                    ensure!(
                        skill.overrides().any(|p| p == "SKILL.md")
                            && skill.overrides().all(|p| {
                                p.strip_suffix(".md")
                                    .is_some_and(|stem| safe_path(stem) && !stem.contains('.'))
                            }),
                        "invalid Markdown overrides for {id}"
                    );
                }
            }
        }
        let definitions = &self.definitions;
        for id in definitions
            .roles
            .values()
            .flat_map(|role| &role.skills)
            .chain(
                definitions
                    .bundles
                    .values()
                    .flat_map(|bundle| &bundle.skills),
            )
            .chain(definitions.requires.keys())
            .chain(definitions.requires.values().flatten())
        {
            ensure!(
                self.skills.contains_key(id),
                "unknown skill {id} in publisher"
            );
        }
        Ok(())
    }
}

/// A single checked-out repository and the notices included with its skills.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pin {
    pub repository: String,
    pub revision: String,
    pub notices: BTreeMap<String, String>,
}

pub(crate) type Pins = BTreeMap<String, Pin>;

/// Keep installer-only entries opaque. Unrelated tools must never be embedded
/// into ryvz or required by a local or remote skill selection.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublisherLock {
    publisher: u32,
    sources: BTreeMap<String, toml::Value>,
}

impl Publisher {
    pub fn pins(&self, raw: &str) -> Result<Pins> {
        let mut lock: PublisherLock = toml::from_str(raw).context("invalid publisher ryvz.lock")?;
        ensure!(lock.publisher == 1, "invalid publisher lock version");
        let mut pins = Pins::new();
        for (source, _) in self.skills.values().filter_map(Skill::import) {
            if pins.contains_key(source) {
                continue;
            }
            let value = lock
                .sources
                .remove(source)
                .with_context(|| format!("missing locked source {source}"))?;
            let pin: Pin = value
                .try_into()
                .with_context(|| format!("invalid source {source}"))?;
            pin.validate()?;
            pins.insert(source.to_owned(), pin);
        }
        Ok(pins)
    }
}

fn safe_path(value: &str) -> bool {
    value.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

impl Pin {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            safe_path(&self.repository)
                && self.repository.split('/').count() == 2
                && commit_id(&self.revision)
                && !self.notices.is_empty()
                && self.notices.iter().all(|(path, digest)| safe_path(path)
                    && digest.len() == 64
                    && digest.bytes().all(|b| b.is_ascii_hexdigit())),
            "invalid upstream pin for {}",
            self.repository
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use {super::*, crate::config::document};

    const INPUT: &str = r#"schema = 2
[agents]
codex = ".agents"
[skills]
ryvz = { category = "core" }
"#;

    #[test]
    fn publisher_tables_are_required_and_unambiguous() -> Result<()> {
        Publisher::from_table(document(INPUT)?)?;
        for entry in [
            "demo = { category = 'core', source = 'demo' }",
            "demo = { category = 'core', path = 'skills/demo' }",
            "demo = { category = 'core', source = 'demo', path = '../demo' }",
            "demo = { category = 'core', source = 'demo', path = 'skills/demo', overrides = ['SKILL.md', '../x.md'] }",
            "demo = { category = 'core', source = 'demo', path = 'skills/demo', overrides = ['other.md'] }",
            "demo = { category = 'core', source = 'demo', path = 'skills/demo', overrides = ['SKILL.md', 'LICENSE'] }",
            "[project]",
            "[catalog.skills]",
            "[clients]",
            "[unrecognized]",
            "[requires]\nryvz = ['missing']",
        ] {
            assert!(
                Publisher::from_table(document(&format!("{INPUT}{entry}"))?).is_err(),
                "{entry}"
            );
        }
        Ok(())
    }
}
