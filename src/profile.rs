//! Personal roles are keyed by the canonical checkout path and stored outside it.

use {
    crate::{
        cli::write_line,
        config::Role,
        hash, lock,
        source::{self, Tree},
    },
    anyhow::{Context, Result, bail, ensure},
    serde::{Deserialize, Serialize},
    std::{collections::BTreeMap, env, fs, io::Write, path::PathBuf},
};

fn home() -> Result<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .context("absolute HOME or USERPROFILE required")
}
fn profile_path() -> Result<PathBuf> {
    let root = match env::var_os("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => home()?.join(".config"),
    };
    if !root.is_absolute()
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        bail!("XDG_CONFIG_HOME must be absolute without '..'");
    }
    let path = env::current_dir()?.canonicalize()?;
    let key = hash::hash_bytes(path.to_str().context("non-UTF8 checkout path")?.as_bytes());
    Ok(root.join("ryvz/projects").join(&key[7..]).join("ryvz.toml"))
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    pub roles: BTreeMap<String, Role>,
}
impl Profile {
    pub fn load() -> Result<Self> {
        let file = profile_path()?;
        if !source::exists(&file)? {
            return Ok(Self::default());
        }
        Ok(toml::from_str(&source::text(&file)?)?)
    }
    pub fn save(&self) -> Result<()> {
        let path = profile_path()?;
        let parent = path.parent().context("missing profile directory")?;
        // An invalid override must not even create empty directories in a checkout.
        let project = env::current_dir()?.canonicalize()?;
        let existing = parent
            .ancestors()
            .find(|p| p.exists())
            .context("missing profile root")?;
        if parent.starts_with(&project) || existing.canonicalize()?.starts_with(&project) {
            bail!("personal config must live outside the project");
        }
        fs::create_dir_all(parent)?;
        if parent.canonicalize()?.starts_with(&project) {
            bail!("personal config path changed during save");
        }
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(toml::to_string_pretty(self)?.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&path)?;
        write_line(format_args!("Saved private roles in {}", path.display()))?;
        Ok(())
    }
}

/// Resolve a private reference in place. The caller checks team ownership.
pub(crate) fn skill(scope: &str, name: &str) -> Result<Tree> {
    let tree = match scope {
        "user" => {
            let root = match env::var_os("RYVZ_USER_SKILLS") {
                Some(dir) => PathBuf::from(dir),
                None => home()?.join(".agents/skills"),
            };
            ensure!(
                root.is_absolute() && source::exists(&root)?,
                "user skill directory missing"
            );
            source::read_tree(&root.join(name))?
        }
        "local" => lock::disk_tree(name)?.context("local skill missing")?,
        _ => bail!("use user:ID or local:ID"),
    };
    source::description(name, &tree)?;
    Ok(tree)
}
