//! Resolve one publisher and reuse its manifest and checkouts for the entire operation.

mod legacy;
mod package;

pub(crate) use package::{Tree, description, exists, read_tree, segment, text};
use {
    crate::{
        config::{self, Pin, Pins, Publisher, commit_id, valid},
        lock, upstream,
    },
    anyhow::{Context, Result, bail, ensure},
    std::{
        cell::RefCell,
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
    },
    tempfile::TempDir,
};

const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// Keep the remote checkout alive as long as any of its selected files are needed.
enum Location {
    Embedded,
    Local(PathBuf),
    Remote(TempDir),
}

impl Location {
    fn checkout(&self) -> Option<&Path> {
        match self {
            Self::Embedded => None,
            Self::Local(dir) => Some(dir),
            Self::Remote(dir) => Some(dir.path()),
        }
    }
}

pub(crate) struct Source {
    pub spec: String,
    pub publisher: Publisher,
    pins: Pins,
    location: Location,
    dependencies: RefCell<BTreeMap<String, TempDir>>,
}

/// Fetch independent repositories in their own Git object format. Never
/// recurse into a publisher's submodules or execute its installation scripts.
fn checkout(repo: &str, pin: Option<&str>) -> Result<(TempDir, String)> {
    let tmp = tempfile::tempdir()?;
    let run = |args: &[&str]| upstream::git(tmp.path(), args);
    let url = format!("https://github.com/{repo}.git");
    let commit = if let Some(sha) = pin {
        let format = match sha.len() {
            40 => "--object-format=sha1",
            64 => "--object-format=sha256",
            _ => bail!("expected a full commit ID"),
        };
        run(&["init", "--quiet", format])?;
        run(&[
            "fetch",
            "--quiet",
            "--depth=1",
            "--no-tags",
            "--no-recurse-submodules",
            &url,
            sha,
        ])?;
        let actual = run(&["rev-parse", "FETCH_HEAD^{commit}"])?;
        if !sha.eq_ignore_ascii_case(actual.trim()) {
            bail!("pinned commit mismatch");
        }
        actual
    } else {
        // Clone negotiates the remote format even if the caller uses another one.
        run(&[
            "clone",
            "--quiet",
            "--no-checkout",
            "--no-recurse-submodules",
            "--no-tags",
            "--depth=1",
            &url,
            ".",
        ])?;
        run(&["rev-parse", "HEAD^{commit}"])?
    };
    let commit = commit.trim().to_owned();
    run(&["checkout", "--detach", "--quiet", &commit])?;
    Ok((tmp, commit))
}

/// Fetch the package bytes included by build.rs. Minimal projects also use
/// this path when verifying on-demand skills against their existing lock.
pub(crate) fn embedded(id: &str) -> Result<Tree> {
    let prefix = format!("{id}/");
    let tree = FILES
        .iter()
        .filter_map(|(path, bytes)| {
            path.strip_prefix(&prefix)
                .map(|name| (name.to_owned(), bytes.to_vec()))
        })
        .collect();
    description(id, &tree)?;
    Ok(tree)
}

impl Source {
    pub fn builtin() -> Result<Self> {
        let publisher = Publisher::from_table(config::document(include_str!("../../ryvz.toml"))?)?;
        Ok(Self {
            spec: "builtin".into(),
            publisher,
            pins: toml::from_str(include_str!(concat!(env!("OUT_DIR"), "/sources.toml")))?,
            location: Location::Embedded,
            dependencies: RefCell::default(),
        })
    }

    /// Restore a reviewed source without following a moving branch.
    pub fn locked(input: &str) -> Result<Self> {
        ensure!(
            input == "builtin"
                || input.starts_with('.')
                || Path::new(input).is_absolute()
                || input.contains('@'),
            "project Git sources require a full commit SHA"
        );
        Self::resolve(input)
    }

    /// Resolve an unpinned GitHub source once and persist the full object ID.
    pub fn resolve(input: &str) -> Result<Self> {
        if input == "builtin" {
            return Self::builtin();
        }
        let (location, spec) = if input.starts_with('.') || Path::new(input).is_absolute() {
            let dir = PathBuf::from(input);
            ensure!(
                dir.is_dir() && exists(&dir)?,
                "skill source directory missing"
            );
            (Location::Local(dir), input.to_owned())
        } else {
            let (repo, pin) = input
                .split_once('@')
                .map_or((input, None), |(repo, sha)| (repo, Some(sha)));
            ensure!(
                repo.split('/').count() == 2
                    && repo.split('/').all(|part| {
                        !part.is_empty()
                            && !part.starts_with(['.', '-'])
                            && part
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                    }),
                "use builtin, ./path or owner/repo@FULL_SHA"
            );
            ensure!(
                pin.is_none_or(commit_id),
                "project Git sources require a full commit SHA"
            );
            let (dir, commit) = checkout(repo, pin)?;
            (Location::Remote(dir), format!("{repo}@{commit}"))
        };
        let dir = location.checkout().context("missing publisher checkout")?;
        let table = config::document(&text(&dir.join(lock::MANIFEST))?)?;
        let (publisher, pins) = Self::load(dir, table)?;
        Ok(Self {
            spec,
            publisher,
            pins,
            location,
            dependencies: RefCell::default(),
        })
    }

    /// Reuse a manifest already parsed by project discovery.
    pub fn here(table: toml::Table) -> Result<Self> {
        let (publisher, pins) = Self::load(Path::new("."), table)?;
        Ok(Self {
            spec: ".".into(),
            publisher,
            pins,
            location: Location::Local(PathBuf::from(".")),
            dependencies: RefCell::default(),
        })
    }

    fn load(dir: &Path, mut table: toml::Table) -> Result<(Publisher, Pins)> {
        ensure!(
            !table.contains_key("project"),
            "expected a publisher, found [project]"
        );
        legacy::normalize(&mut table)?;
        if !table.contains_key("skills") {
            return legacy::read(dir, table);
        }
        let publisher = Publisher::from_table(table)?;
        let pins = publisher.pins(&text(&dir.join(lock::LOCK))?)?;
        Ok((publisher, pins))
    }

    pub fn categories(&self) -> BTreeMap<&str, Vec<&str>> {
        let mut categories = BTreeMap::<&str, Vec<&str>>::new();
        for (id, skill) in &self.publisher.skills {
            categories.entry(skill.category()).or_default().push(id);
        }
        categories
    }

    pub fn origin(&self, id: &str) -> Option<String> {
        let (key, path) = self.publisher.skills.get(id)?.import()?;
        let pin = self.pins.get(key)?;
        Some(format!("{}@{}:{path}", pin.repository, pin.revision))
    }

    /// A remote publisher's gitlinks are never initialized recursively. Resolve
    /// only the pinned repositories that contain the requested skills.
    fn dependency(&self, dir: &Path, key: &str, pin: &Pin) -> Result<PathBuf> {
        let parent = dir.join("upstreams");
        let base = parent.join(key);
        if exists(&parent)? && exists(&base)? && base.join(".git").exists() {
            return Ok(base);
        }
        ensure!(
            matches!(self.location, Location::Remote(_)),
            "missing {key}. Run ./install.sh sources"
        );
        let mut cache = self.dependencies.borrow_mut();
        if !cache.contains_key(key) {
            let (dep, _) = checkout(&pin.repository, Some(&pin.revision))?;
            cache.insert(key.to_owned(), dep);
        }
        Ok(cache[key].path().to_owned())
    }

    pub fn get(&self, id: &str) -> Result<Tree> {
        ensure!(valid(id), "invalid skill name");
        let Some(dir) = self.location.checkout() else {
            return embedded(id);
        };
        let files = if self.publisher.skills.is_empty() {
            legacy::flat(dir, id)?
        } else {
            let skill = self
                .publisher
                .skills
                .get(id)
                .with_context(|| format!("unknown skill {id}"))?;
            if let Some((key, path)) = skill.import() {
                let pin = self
                    .pins
                    .get(key)
                    .with_context(|| format!("missing locked source {key}"))?;
                let base = self.dependency(dir, key, pin)?;
                let mut tree = Tree::new();
                for (name, path) in upstream::files(&base, pin, path, id, dir, skill)? {
                    tree.insert(name, fs::read(path)?);
                }
                tree
            } else {
                let mut target = dir.to_owned();
                for part in ["skills", skill.category(), id] {
                    target.push(part);
                    ensure!(exists(&target)?, "missing package {id}");
                }
                read_tree(&target).with_context(|| format!("cannot load {id}"))?
            }
        };
        ensure!(
            files.keys().all(|path| path.split('/').all(segment)),
            "invalid path in package"
        );
        description(id, &files)?;
        Ok(files)
    }
}
