//! Read-only compatibility for earlier publisher layouts. Never used to write
//! project manifests, generate the embedded index, or maintain submodules.

use {
    super::{Tree, exists, read_tree, text},
    crate::{
        config::{Definitions, Pins, Publisher, Skill, valid},
        lock,
    },
    anyhow::{Context, Result, ensure},
    serde::Deserialize,
    std::{collections::BTreeMap, path::Path},
};

/// Normalize the v0.6 nesting before strict decoding. Tool selection belongs
/// to the installer, even when an older publisher declares it here.
pub(super) fn normalize(table: &mut toml::Table) -> Result<()> {
    if let Some(value) = table.remove("catalog") {
        ensure!(
            !table.contains_key("skills"),
            "ambiguous legacy publisher layout"
        );
        let mut nested: toml::Table = value.try_into()?;
        let skills = nested.remove("skills").context("missing legacy skills")?;
        ensure!(
            nested.is_empty(),
            "unknown field in legacy skill definitions"
        );
        table.insert("skills".into(), skills);
        table.remove("tools");
    } else if table.contains_key("skills") {
        return Ok(());
    }
    if let Some(agents) = table.remove("clients") {
        ensure!(!table.contains_key("agents"), "ambiguous agent definitions");
        table.insert("agents".into(), agents);
    }
    Ok(())
}

#[derive(Deserialize)]
struct LegacyIndex {
    categories: BTreeMap<String, Vec<String>>,
    external: BTreeMap<String, (String, String)>,
    sources: Pins,
}

/// A v0.5 registry can supply categories and imports. Earlier publishers
/// placed the package directly under `skills/<id>` without an index.
pub(super) fn read(dir: &Path, mut table: toml::Table) -> Result<(Publisher, Pins)> {
    ensure!(
        !exists(&dir.join(lock::LOCK))?,
        "missing [skills] in publisher ryvz.toml"
    );
    let agents: BTreeMap<String, String> = table
        .remove("agents")
        .context("missing [agents]")?
        .try_into()?;
    ensure!(
        !agents.is_empty() && agents.keys().all(|id| valid(id)),
        "missing or invalid agent ID"
    );
    let mut publisher = Publisher {
        agents,
        skills: BTreeMap::new(),
        definitions: Definitions::from_table(table)?,
    };
    let path = dir.join("upstream.json");
    if !exists(&path)? {
        ensure!(
            dir.join("skills").is_dir(),
            "missing [skills] in publisher ryvz.toml"
        );
        return Ok((publisher, Pins::new()));
    }
    let raw: serde_json::Value = serde_json::from_str(&text(&path)?)?;
    if raw.get("categories").is_none() {
        return Ok((publisher, Pins::new()));
    }
    let mut index: LegacyIndex = serde_json::from_value(raw)?;
    for (category, ids) in index.categories {
        for id in ids {
            let category = category.clone();
            let skill = if let Some((source, path)) = index.external.remove(&id) {
                ensure!(
                    index.sources.contains_key(&source),
                    "missing locked source {source}"
                );
                Skill::Imported {
                    category,
                    source,
                    path,
                    overrides: Default::default(),
                }
            } else {
                Skill::Local { category }
            };
            ensure!(
                publisher.skills.insert(id, skill).is_none(),
                "duplicate skill in upstream.json"
            );
        }
    }
    ensure!(
        index.external.is_empty(),
        "unregistered import in upstream.json"
    );
    for pin in index.sources.values() {
        pin.validate()?;
    }
    publisher.validate()?;
    Ok((publisher, index.sources))
}

pub(super) fn flat(dir: &Path, id: &str) -> Result<Tree> {
    let skills = dir.join("skills");
    ensure!(exists(&skills)?, "missing skills directory");
    read_tree(&skills.join(id))
}
