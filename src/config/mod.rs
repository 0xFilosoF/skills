//! Shared parts of a publisher and a team manifest. Each reader removes its own
//! top-level tables before the remaining role definitions are decoded strictly.

mod publisher;

pub(crate) use publisher::{Pin, Pins, Publisher, Skill};
use {
    anyhow::{Context, Result, bail, ensure},
    serde::{Deserialize, Serialize},
    std::collections::{BTreeMap, BTreeSet},
};

pub(crate) const SCHEMA: u32 = 2;
pub(crate) type Names = BTreeSet<String>;

/// Accept Git object IDs in either supported object format.
pub(crate) fn commit_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Keep IDs safe as a single directory name on every supported platform.
pub(crate) fn valid(id: &str) -> bool {
    id.len() <= 64
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Parse once and identify the document version before choosing a reader.
pub(crate) fn document(raw: &str) -> Result<toml::Table> {
    let mut table = toml::from_str::<toml::Table>(raw).map_err(|error| {
        let start = error.span().map_or(0, |span| span.start);
        let line = 1 + raw
            .as_bytes()
            .iter()
            .take(start)
            .filter(|&&b| b == b'\n')
            .count();
        anyhow::anyhow!("ryvz.toml line {line}: {}", error.message())
    })?;
    let schema = table.get("schema").and_then(toml::Value::as_integer);
    let application = table.contains_key("project");
    ensure!(
        schema == Some(i64::from(SCHEMA)) || (application && schema == Some(3)),
        "expected schema = {SCHEMA} in ryvz.toml or schema = 3 for an application"
    );
    if schema != Some(3) {
        let has_agent = table
            .get("roles")
            .and_then(toml::Value::as_table)
            .is_some_and(|roles| roles.values().any(|role| role.get("agent").is_some()));
        ensure!(
            !has_agent && !table.contains_key("rules"),
            "rules and role agents require application schema 3"
        );
    }
    if !application {
        table.remove("schema");
    }
    Ok(table)
}

/// A task description and the procedures that may help with it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Role {
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Names::is_empty")]
    pub bundles: Names,
    #[serde(default)]
    pub skills: Names,
}

/// A named group that can be shared by roles and the project.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bundle {
    pub skills: Names,
}

/// The three tables common to a publisher and its selected project snapshot.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Definitions {
    pub roles: BTreeMap<String, Role>,
    pub bundles: BTreeMap<String, Bundle>,
    pub requires: BTreeMap<String, Names>,
}

impl Definitions {
    pub fn from_table(table: toml::Table) -> Result<Self> {
        let definitions: Self = table
            .try_into()
            .context("invalid role, bundle or dependency definitions")?;
        definitions.validate()?;
        Ok(definitions)
    }

    /// Reject dangling bundles and dependency cycles before presenting a menu.
    pub fn validate(&self) -> Result<()> {
        for (id, bundle) in &self.bundles {
            ensure!(
                valid(id)
                    && !bundle.skills.is_empty()
                    && bundle.skills.iter().all(|name| valid(name)),
                "invalid bundle {id}"
            );
        }
        for (id, role) in &self.roles {
            ensure!(
                valid(id)
                    && role.agent.as_deref().is_none_or(valid)
                    && !role.description.trim().is_empty()
                    && !role
                        .description
                        .chars()
                        .any(|ch| ch.is_control() && !ch.is_whitespace())
                    && role.skills.iter().all(|name| valid(name))
                    && !self.members(role)?.is_empty(),
                "invalid role {id}"
            );
        }
        self.expand(&self.requires.keys().cloned().collect())?;
        Ok(())
    }

    pub fn bundle(&self, id: &str) -> Result<&Bundle> {
        self.bundles
            .get(id)
            .with_context(|| format!("unknown bundle {id}"))
    }

    pub fn members(&self, role: &Role) -> Result<Names> {
        let mut ids = role.skills.clone();
        for id in &role.bundles {
            ids.extend(self.bundle(id)?.skills.iter().cloned());
        }
        Ok(ids)
    }

    /// Traverse on the heap so a long chain in a remote publisher cannot
    /// exhaust the process stack. A second visit on the active path is a cycle.
    pub fn expand(&self, names: &Names) -> Result<Names> {
        let mut pending = names.iter().map(|id| (id, false)).collect::<Vec<_>>();
        let mut active = BTreeSet::new();
        let mut out = Names::new();
        while let Some((id, finishing)) = pending.pop() {
            if finishing {
                active.remove(id);
                out.insert(id.clone());
            } else if !out.contains(id) {
                ensure!(valid(id), "invalid skill ID {id}");
                if !active.insert(id) {
                    bail!("cycle at {id}");
                }
                pending.push((id, true));
                if let Some(deps) = self.requires.get(id) {
                    pending.extend(deps.iter().map(|d| (d, false)));
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_chains_and_cycles() -> Result<()> {
        let mut definitions = Definitions::default();
        for i in 0..10_000 {
            definitions
                .requires
                .insert(format!("s{i}"), Names::from([format!("s{}", i + 1)]));
        }
        let roots = Names::from(["s0".to_owned()]);
        assert_eq!(definitions.expand(&roots)?.len(), 10_001);
        definitions.requires.insert("s10000".into(), roots.clone());
        assert!(
            definitions
                .expand(&roots)
                .unwrap_err()
                .to_string()
                .contains("cycle")
        );
        Ok(())
    }
}
