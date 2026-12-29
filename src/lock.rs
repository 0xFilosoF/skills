//! Project lock validation, prior revisions, and verified reads.
//! Derived from the Mars lock model. See THIRD_PARTY.md.

use {
    crate::{
        config::{Names, commit_id, valid},
        hash,
        project::ProjectManifest,
        source,
    },
    anyhow::{Context, Result, bail},
    serde::{Deserialize, Serialize},
    std::{collections::BTreeMap, path::Path},
};

pub const MANIFEST: &str = "ryvz.toml";
pub const LOCK: &str = "ryvz.lock";
pub const STORE: &str = ".agents/skills";
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LockFile {
    pub version: u32,
    pub source: String,
    pub manifest_checksum: String,
    pub items: BTreeMap<String, LockedItem>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LockedItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    pub source_checksum: String,
    pub installed_checksum: Option<String>,
    pub owners: Names,
}
pub(crate) fn checksum(d: &str) -> bool {
    d.strip_prefix("sha256:")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub fn fingerprint(cfg: &ProjectManifest) -> Result<String> {
    Ok(hash::hash_bytes(toml::to_string(cfg)?.as_bytes()))
}
impl LockFile {
    pub fn load() -> Result<Self> {
        Self::parse(&source::text(Path::new(LOCK))?)
    }
    pub fn parse(raw: &str) -> Result<Self> {
        let lock: Self = toml::from_str(raw).context("invalid project ryvz.lock")?;
        if lock.version != 1
            || !checksum(&lock.manifest_checksum)
            || !lock.items.contains_key("ryvz")
        {
            bail!("invalid ryvz.lock");
        }
        for (id, item) in &lock.items {
            if !valid(id)
                || !checksum(&item.source_checksum)
                || item.owners.is_empty()
                || item
                    .installed_checksum
                    .as_ref()
                    .is_some_and(|v| v != &item.source_checksum)
            {
                bail!("invalid lock item {id}");
            }
        }
        Ok(lock)
    }
    pub fn checked(cfg: &ProjectManifest) -> Result<Self> {
        Self::load()?.validate(cfg)
    }
    pub fn from_commit(commit: &str) -> Result<Self> {
        if !commit_id(commit) {
            bail!("expected a full prior project commit ID");
        }
        let blob = |name: &str| -> Result<String> {
            let get = std::process::Command::new("git")
                .args(["cat-file", "blob", &format!("{commit}:./{name}")])
                .output()?;
            if !get.status.success() || get.stdout.len() > 4194304 {
                bail!("cannot read previous {name}");
            }
            Ok(String::from_utf8(get.stdout)?)
        };
        Self::parse(&blob(LOCK)?)?.validate(&ProjectManifest::parse(&blob(MANIFEST)?)?)
    }
    pub fn validate(self, cfg: &ProjectManifest) -> Result<Self> {
        let p = &cfg.project;
        let owners = cfg.claims()?;
        if self.source != p.source
            || self.manifest_checksum != fingerprint(cfg)?
            || self.items.len() != owners.len()
            || self.items.iter().any(|(id, i)| {
                owners.get(id) != Some(&i.owners)
                    || i.installed_checksum.is_some() != (id == "ryvz" || !p.minimal)
            })
        {
            bail!(
                "ryvz.lock and ryvz.toml disagree. Review with ryvz preview and run ryvz lock as maintainer",
            );
        }
        Ok(self)
    }
    pub fn disk(&self, id: &str) -> Option<&LockedItem> {
        self.items
            .get(id)
            .filter(|i| i.installed_checksum.is_some())
    }
}
pub fn check_root() -> Result<()> {
    for path in [".agents", STORE] {
        let dir = Path::new(path);
        if source::exists(dir)? && !dir.is_dir() {
            bail!("expected a directory at {path}");
        }
    }
    Ok(())
}
pub fn disk_tree(id: &str) -> Result<Option<source::Tree>> {
    check_root()?;
    if !valid(id) {
        bail!("invalid skill name");
    }
    let p = Path::new(STORE).join(id);
    if !source::exists(&p)? {
        return Ok(None);
    }
    Ok(Some(source::read_tree(&p)?))
}
pub fn verified(lock: &LockFile, id: &str) -> Result<source::Tree> {
    let item = lock
        .items
        .get(id)
        .with_context(|| format!("skill {id} is outside this project selection"))?;
    let files = if item.installed_checksum.is_some() {
        disk_tree(id)?.with_context(|| format!("missing {id}. Run ryvz sync"))?
    } else {
        source::embedded(id)?
    };
    if hash::tree(&files) != item.source_checksum {
        if item.installed_checksum.is_none() {
            bail!(
                "on-demand skill {id} differs from ryvz.lock. Use the team's ryvz build. Maintainers can inspect changes with ryvz preview"
            );
        }
        bail!("drift in {id}. Review the installed files and skill source");
    }
    Ok(files)
}
