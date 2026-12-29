//! Resolve and check the whole operation before asking for approval or writing files.

mod diff;
mod transaction;

use {
    crate::{
        cli::write_line,
        config::Names,
        hash,
        lock::{self, LOCK, LockFile, LockedItem, MANIFEST},
        project::{Project, ProjectManifest},
        source::{self, Source, Tree},
    },
    anyhow::{Context, Result, bail},
    diff::DiffEntry::*,
    std::{collections::BTreeMap, path::Path},
};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Relock,
    Preview,
    Frozen,
    Doctor,
}

struct Change {
    id: String,
    before: Option<String>,
    after: Option<Tree>,
}

/// The terminal menu and the flag-based CLI apply exactly the bytes they preview.
pub struct Plan {
    pub project: Project,
    pub wanted: LockFile,
    changes: Vec<Change>,
    manifest: Option<String>,
    new_lock: Option<String>,
    previous_manifest: Option<String>,
    previous_lock: Option<String>,
}

fn snapshot(path: &str) -> Result<Option<String>> {
    let path = Path::new(path);
    if source::exists(path)? {
        Ok(Some(source::text(path)?))
    } else {
        Ok(None)
    }
}

/// Fail before opening a dialog or fetching skill sources in an existing project.
pub fn check_new() -> Result<()> {
    for name in [MANIFEST, LOCK] {
        if source::exists(Path::new(name))? {
            bail!("found {name}. Use ryvz preview to review an existing project");
        }
    }
    check_idle()?;
    lock::check_root()
}

pub(crate) fn check_idle() -> Result<()> {
    if source::exists(Path::new(transaction::GUARD))? {
        bail!("found .ryvz-applying. Check for an interrupted sync before retrying");
    }
    Ok(())
}

fn resolve(cfg: &ProjectManifest, src: &Source) -> Result<(LockFile, BTreeMap<String, Tree>)> {
    let p = &cfg.project;
    let mut items = BTreeMap::new();
    let mut trees = BTreeMap::new();
    for (id, owners) in cfg.claims()? {
        let tree = src.get(&id)?;
        let digest = hash::tree(&tree);
        let install = !p.minimal || id == "ryvz";
        if install {
            trees.insert(id.clone(), tree);
        }
        let item = LockedItem {
            upstream: src.origin(&id),
            source_checksum: digest.clone(),
            installed_checksum: install.then_some(digest),
            owners,
        };
        items.insert(id, item);
    }
    let lock = LockFile {
        version: 1,
        source: p.source.clone(),
        manifest_checksum: lock::fingerprint(cfg)?,
        items,
    };
    Ok((lock, trees))
}

impl Plan {
    pub fn new_project(cfg: ProjectManifest, src: &Source) -> Result<Self> {
        check_new()?;
        let (wanted, trees) = resolve(&cfg, src)?;
        let mut plan = Plan {
            project: cfg.project.clone(),
            new_lock: Some(toml::to_string_pretty(&wanted)?),
            wanted,
            changes: Vec::new(),
            manifest: Some(toml::to_string_pretty(&cfg)?),
            previous_manifest: None,
            previous_lock: None,
        };
        plan.check(None, trees, false, false)?;
        Ok(plan)
    }

    fn check(
        &mut self,
        old: Option<&LockFile>,
        mut trees: BTreeMap<String, Tree>,
        comparing: bool,
        doctor: bool,
    ) -> Result<()> {
        let mut ids = Names::new();
        for l in old.into_iter().chain([&self.wanted]) {
            ids.extend(l.items.keys().cloned());
        }
        let mut src = None;
        let mut blocked = Vec::new();
        for id in ids {
            let prior = old.and_then(|l| l.disk(&id));
            let next = self.wanted.disk(&id);
            if next.is_none() && self.wanted.items.contains_key(&id) {
                lock::verified(&self.wanted, &id)?;
            }
            if prior.is_none() && next.is_none() {
                continue;
            }
            let disk = lock::disk_tree(&id)?.as_ref().map(hash::tree);
            if (prior.is_some() || comparing)
                && next.is_some()
                && disk.as_ref() == next.and_then(|n| n.installed_checksum.as_ref())
            {
                continue;
            }
            let decision = diff::compute(prior, next, disk.as_deref());
            match decision {
                Unchanged => continue,
                Orphan { edited: false } if disk.is_none() => continue,
                Orphan { edited: true } | Conflict | LocalModified | Unmanaged => {
                    let reason = if decision == Unmanaged {
                        "unmanaged"
                    } else {
                        "locally edited"
                    };
                    blocked.push(format!(
                        "{}/{id} is {reason}. Preserve or move it first.",
                        lock::STORE
                    ));
                    continue;
                }
                _ if doctor => {
                    blocked.push(format!("missing {id}. Run ryvz sync"));
                    continue;
                }
                _ => {}
            }
            let after = if let Some(item) = next {
                if let Some(tree) = trees.remove(&id) {
                    Some(tree)
                } else {
                    // A frozen, complete project never opens a remote source.
                    if src.is_none() {
                        src = Some(Source::locked(&self.project.source)?);
                    }
                    let tree = src.as_ref().context("source missing")?.get(&id)?;
                    if hash::tree(&tree) != item.source_checksum {
                        bail!(
                            "source drift for {id}. Restore the pinned skill source or run ryvz preview"
                        );
                    }
                    Some(tree)
                }
            } else {
                None
            };
            self.changes.push(Change {
                id,
                before: disk,
                after,
            });
        }
        if !blocked.is_empty() {
            bail!("{}\nNo changes applied.", blocked.join("\n"));
        }
        Ok(())
    }

    pub fn describe(&self, previous: Option<&LockFile>) -> Result<()> {
        if let Some(doc) = &self.manifest {
            write_line(format_args!("{doc}\nWrite {MANIFEST}"))?;
        }
        for change in &self.changes {
            let action = match (&change.before, &change.after) {
                (_, None) => "Remove",
                (None, _) => "Add",
                _ => "Update",
            };
            write_line(format_args!("{action} {}", change.id))?;
        }
        // On-demand packages have no filesystem change to show. Their bytes and
        // owners still change what a teammate can discover after a lock update.
        for (id, item) in &self.wanted.items {
            if item.installed_checksum.is_some() {
                continue;
            }
            let action = match previous.and_then(|lock| lock.items.get(id)) {
                Some(old) if old == item => continue,
                Some(old) if old.installed_checksum.is_none() => "Update",
                _ => "Add",
            };
            write_line(format_args!("{action} {id} (on demand)"))?;
        }
        if let Some(previous) = previous {
            for (id, item) in &previous.items {
                if item.installed_checksum.is_none() && !self.wanted.items.contains_key(id) {
                    write_line(format_args!("Remove {id} (on demand)"))?;
                }
            }
        }
        if self.new_lock.is_some() {
            write_line(format_args!("Write {LOCK}"))?;
        }
        Ok(())
    }

    pub fn apply(self) -> Result<Project> {
        if self.new_lock.is_some() || !self.changes.is_empty() {
            transaction::apply(
                &self.changes,
                self.manifest.as_deref(),
                self.new_lock.as_deref(),
                self.previous_manifest,
                self.previous_lock,
            )?;
        }
        let count = self
            .wanted
            .items
            .values()
            .filter(|v| v.installed_checksum.is_some())
            .count();
        write_line(format_args!(
            "Skills: {count} installed, {} on demand, {} file trees changed.",
            self.wanted.items.len() - count,
            self.changes.len()
        ))?;
        if self.project.agents.contains("claude-code") {
            eprintln!("Claude Code: review 'ryvz adapter claude-code' for optional project links.");
        }
        Ok(self.project)
    }
}

/// Reconcile an existing project. Only a maintainer's `lock` may replace its lock.
pub fn run(mode: Mode, previous: Option<String>) -> Result<Project> {
    let previous_manifest = source::text(Path::new(MANIFEST))?;
    let cfg = ProjectManifest::parse(&previous_manifest)?;
    let project = cfg.project.clone();
    lock::check_root()?;
    let previous_lock = snapshot(LOCK)?;
    let current = previous_lock.as_deref().map(LockFile::parse).transpose()?;
    let baseline = previous.as_deref().map(LockFile::from_commit).transpose()?;
    let regenerate = matches!(mode, Mode::Relock | Mode::Preview) && baseline.is_none();
    let (wanted, trees, new_lock) = if regenerate {
        let (wanted, trees) = resolve(&cfg, &Source::locked(&project.source)?)?;
        let doc = toml::to_string_pretty(&wanted)?;
        let update = (Some(&doc) != previous_lock.as_ref()).then_some(doc);
        (wanted, trees, update)
    } else {
        let lock = current
            .clone()
            .context("missing ryvz.lock")?
            .validate(&cfg)?;
        (lock, BTreeMap::new(), None)
    };
    let mut plan = Plan {
        project,
        wanted,
        changes: Vec::new(),
        manifest: None,
        new_lock,
        previous_manifest: Some(previous_manifest),
        previous_lock,
    };
    let previous = baseline.as_ref().or(current.as_ref());
    plan.check(previous, trees, baseline.is_some(), mode == Mode::Doctor)?;
    plan.describe(previous)?;
    if mode == Mode::Preview {
        write_line("Preview only. No files written.")?;
        return Ok(plan.project);
    }
    plan.apply()
}
