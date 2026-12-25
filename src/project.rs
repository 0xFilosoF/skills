//! Team configuration and ownership. Only this manifest can produce a project lock.

use {
    crate::config::{self, Definitions, Names, Publisher, SCHEMA, valid},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    std::collections::BTreeMap,
};

/// Choices made at init and persisted under `[project]`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Project {
    pub source: String,
    pub agents: Names,
    #[serde(default)]
    pub bundles: Names,
    #[serde(default)]
    pub skills: Names,
    #[serde(default)]
    pub openctx: bool,
    #[serde(default)]
    pub minimal: bool,
}

/// A team keeps the selected definitions, never the publisher's source mappings.
#[derive(Debug, Serialize)]
pub(crate) struct ProjectManifest {
    schema: u32,
    pub project: Project,
    #[serde(flatten)]
    pub definitions: Definitions,
}

impl ProjectManifest {
    pub fn parse(raw: &str) -> Result<Self> {
        Self::from_table(config::document(raw)?)
    }

    pub fn from_table(mut table: toml::Table) -> Result<Self> {
        let project = table
            .remove("project")
            .context("run in an application with a [project] table in ryvz.toml")?
            .try_into()
            .context("invalid [project] in ryvz.toml")?;
        Self::new(project, Definitions::from_table(table)?)
    }

    fn new(project: Project, definitions: Definitions) -> Result<Self> {
        ensure!(!project.source.trim().is_empty(), "missing project source");
        ensure!(
            !project.agents.is_empty() && project.agents.iter().all(|id| valid(id)),
            "project requires agent IDs"
        );
        ensure!(
            !project.minimal || project.source == "builtin",
            "minimal mode requires the builtin source"
        );
        let manifest = Self {
            schema: SCHEMA,
            project,
            definitions,
        };
        manifest.claims()?;
        Ok(manifest)
    }

    /// Take a snapshot of just the selected roles and their referenced bundles.
    pub fn select(publisher: &Publisher, roles: Names, project: Project) -> Result<Self> {
        for agent in &project.agents {
            ensure!(
                publisher.agents.contains_key(agent),
                "unknown agent {agent}"
            );
        }
        let source = &publisher.definitions;
        let mut definitions = Definitions {
            requires: source.requires.clone(),
            ..Definitions::default()
        };
        let mut bundles = project.bundles.clone();
        for name in roles {
            let role = source
                .roles
                .get(&name)
                .with_context(|| format!("unknown role {name}"))?;
            bundles.extend(role.bundles.iter().cloned());
            definitions.roles.insert(name, role.clone());
        }
        for name in bundles {
            let bundle = source.bundle(&name)?;
            definitions.bundles.insert(name, bundle.clone());
        }
        Self::new(project, definitions)
    }

    /// Retain each reason for installing a skill, even for shared dependencies.
    pub fn claims(&self) -> Result<BTreeMap<String, Names>> {
        let mut result = BTreeMap::<String, Names>::new();
        let mut claim = |owner: String, ids: &Names| -> Result<()> {
            for id in self.definitions.expand(ids)? {
                result.entry(id).or_default().insert(owner.clone());
            }
            Ok(())
        };
        claim("entry".into(), &Names::from(["ryvz".into()]))?;
        if self.project.openctx {
            claim("openctx".into(), &Names::from(["context-terms".into()]))?;
        }
        claim("project".into(), &self.project.skills)?;
        for id in &self.project.bundles {
            claim(format!("bundle:{id}"), &self.definitions.bundle(id)?.skills)?;
        }
        for (id, role) in &self.definitions.roles {
            claim(format!("role:{id}"), &self.definitions.members(role)?)?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependencies_preserve_all_owners() -> Result<()> {
        let config = ProjectManifest::parse(
            r#"schema = 2
[project]
source = "builtin"
agents = ["codex"]
skills = ["root"]
bundles = ["shared"]
[requires]
root = ["left", "right"]
left = ["leaf"]
right = ["leaf"]
[bundles.shared]
skills = ["right"]
[roles.review]
description = "Inspect the change."
skills = ["left"]
"#,
        )?;
        let owners = config.claims()?;
        assert_eq!(
            owners["leaf"],
            Names::from([
                "project".into(),
                "role:review".into(),
                "bundle:shared".into()
            ])
        );
        assert_eq!(owners["root"], Names::from(["project".into()]));
        assert_eq!(owners["ryvz"], Names::from(["entry".into()]));
        Ok(())
    }

    #[test]
    fn project_rejects_all_publisher_tables() -> Result<()> {
        let raw = include_str!("../examples/team.toml");
        let project = ProjectManifest::parse(raw)?;
        assert_eq!(toml::to_string_pretty(&project)?, raw);
        for extra in [
            "skills",
            "agents",
            "clients",
            "catalog.skills",
            "tools",
            "unknown",
        ] {
            assert!(
                ProjectManifest::parse(&format!("{raw}\n[{extra}]\n")).is_err(),
                "{extra}"
            );
        }
        assert!(ProjectManifest::parse(include_str!("../ryvz.toml")).is_err());
        Ok(())
    }
}
