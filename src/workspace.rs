//! Resolve active roles against a single publisher or a verified team project.
//! Team reads always use the selected lock, including in minimal mode.

use {
    crate::{
        config::{self, Definitions, Names, Role, valid},
        lock::{self, LockFile},
        profile::{self, Profile},
        project::{Project, ProjectManifest},
        source::{self, Source, Tree},
    },
    anyhow::{Context, Result, bail, ensure},
    std::{env, path::Path},
};

/// Stop at the first project document, including an incomplete or damaged pair.
pub(crate) fn locate() -> Result<()> {
    let start = env::current_dir()?;
    for dir in start.ancestors() {
        if source::exists(&dir.join(lock::MANIFEST))? || source::exists(&dir.join(lock::LOCK))? {
            env::set_current_dir(dir)?;
            break;
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    Ok(())
}

pub(crate) enum Workspace {
    Publisher(Source),
    Project {
        schema: u32,
        rules: Option<Box<crate::rules::Rules>>,
        definitions: Definitions,
        project: Project,
        lock: LockFile,
        profile: Profile,
    },
}

impl Workspace {
    /// Validate team ownership before merging checkout-specific private roles.
    pub fn open() -> Result<Self> {
        Self::load(true)
    }

    /// Shared prompts omit private profiles unless a role was explicitly requested.
    pub fn load(include_personal: bool) -> Result<Self> {
        let path = Path::new(lock::MANIFEST);
        if !source::exists(path)? {
            ensure!(
                !source::exists(Path::new(lock::LOCK))?,
                "missing ryvz.toml for existing project lock"
            );
            return Ok(Self::Publisher(Source::builtin()?));
        }
        let table = config::document(&source::text(path)?)?;
        if !table.contains_key("project") {
            return Ok(Self::Publisher(Source::here(table)?));
        }
        let project = ProjectManifest::from_table(table)?;
        let lock = LockFile::checked(&project)?;
        let mut definitions = project.definitions;
        let profile = if include_personal {
            Profile::load()?
        } else {
            Profile::default()
        };
        for (name, role) in &profile.roles {
            if !valid(name)
                || role.description.trim().is_empty()
                || definitions.roles.contains_key(name)
            {
                eprintln!("Skipping conflicting personal role {name}");
                continue;
            }
            definitions.roles.insert(name.clone(), role.clone());
        }
        Ok(Self::Project {
            definitions,
            schema: project.schema,
            rules: project.rules,
            project: project.project,
            lock,
            profile,
        })
    }

    pub fn scope<'a>(
        &'a self,
        role: Option<&'a str>,
        task: Option<&'a str>,
    ) -> crate::rules::Scope<'a> {
        let rules = match self {
            Self::Project { rules, .. } => rules.as_deref(),
            Self::Publisher(_) => None,
        };
        crate::rules::Scope { rules, role, task }
    }

    pub fn definitions(&self) -> &Definitions {
        match self {
            Self::Publisher(source) => &source.publisher.definitions,
            Self::Project { definitions, .. } => definitions,
        }
    }

    pub fn lock(&self) -> Result<&LockFile> {
        match self {
            Self::Project { lock, .. } => Ok(lock),
            Self::Publisher(_) => bail!("project required"),
        }
    }

    pub fn members(&self, name: &str) -> Result<Names> {
        Self::expand_role(self.definitions(), name)
    }

    fn expand_role(definitions: &Definitions, name: &str) -> Result<Names> {
        let role = definitions
            .roles
            .get(name)
            .with_context(|| format!("unknown role {name}"))?;
        Self::expand_skills(definitions, definitions.members(role)?)
    }

    pub fn expand_skills(definitions: &Definitions, skills: Names) -> Result<Names> {
        let (personal, team): (Names, Names) = skills.into_iter().partition(|id| id.contains(':'));
        let mut ids = definitions.expand(&team)?;
        ids.extend(personal);
        Ok(ids)
    }

    fn project_tree(definitions: &Definitions, lock: &LockFile, id: &str) -> Result<Tree> {
        if let Some((scope, name)) = id.split_once(':') {
            ensure!(
                valid(name) && definitions.roles.values().any(|r| r.skills.contains(id)),
                "unknown personal skill"
            );
            ensure!(
                !lock.items.contains_key(name),
                "personal skill shadows a team ID"
            );
            return profile::skill(scope, name);
        }
        lock::verified(lock, id)
    }

    fn tree(&self, id: &str) -> Result<Tree> {
        match self {
            Self::Project {
                definitions, lock, ..
            } => Self::project_tree(definitions, lock, id),
            Self::Publisher(source) => source.get(id),
        }
    }

    pub fn description(&self, id: &str) -> Result<String> {
        source::description(
            id.split_once(':').map_or(id, |(_, name)| name),
            &self.tree(id)?,
        )
    }

    pub fn read(&self, id: &str, doc: &str) -> Result<String> {
        crate::rules::files::require_safe(doc)?;
        ensure!(
            doc.ends_with(".md") && doc.split('/').all(source::segment),
            "expected a relative markdown path"
        );
        let bytes = self
            .tree(id)?
            .remove(doc)
            .context("missing Markdown document")?;
        let text = String::from_utf8(bytes)?;
        crate::rules::files::scan(&text)?;
        Ok(text)
    }

    /// Check every referenced skill before writing the personal profile.
    pub fn edit_role(name: &str, role: Option<Role>) -> Result<()> {
        ensure!(valid(name), "invalid role name");
        let Self::Project {
            mut definitions,
            mut profile,
            lock,
            ..
        } = Self::open()?
        else {
            bail!("personal roles require a locked project");
        };
        let Some(role) = role else {
            ensure!(
                profile.roles.remove(name).is_some(),
                "unknown personal role"
            );
            return profile.save();
        };
        ensure!(
            !role.description.trim().is_empty()
                && role.description.len() <= 512
                && !role.description.chars().any(char::is_control),
            "use a one-line description up to 512 bytes"
        );
        ensure!(
            !definitions.roles.contains_key(name) && !profile.roles.contains_key(name),
            "role already exists"
        );
        definitions.roles.insert(name.to_owned(), role.clone());
        let members = Self::expand_role(&definitions, name)?;
        ensure!(!members.is_empty(), "choose a bundle or skills");
        for id in members {
            let tree = Self::project_tree(&definitions, &lock, &id)?;
            source::description(
                id.split_once(':').map_or(id.as_str(), |(_, key)| key),
                &tree,
            )?;
        }
        profile.roles.insert(name.to_owned(), role);
        profile.save()
    }
}
