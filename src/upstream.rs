//! Trusted Git invocation and package file selection, shared by builds and source reads.

use {
    crate::config::{Pin, Skill},
    anyhow::{Context, Result, bail},
    sha2::{Digest, Sha256},
    std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
        process::Command,
    },
};

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .args([
            "--no-replace-objects",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.eol=lf",
            "-c",
            "protocol.version=0",
        ])
        .args(args)
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()?;
    if !out.status.success() {
        bail!("git {}: {}", args[0], String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn checked_file(root: &Path, rel: &str) -> Result<PathBuf> {
    let mut p = root.to_owned();
    if root.symlink_metadata()?.file_type().is_symlink() {
        bail!("symlinked package root");
    }
    for part in rel.split('/') {
        if part.is_empty()
            || part == ".."
            || part == "."
            || part.contains(['\\', ':'])
            || part.chars().any(char::is_control)
        {
            bail!("invalid upstream path");
        }
        p.push(part);
        if p.symlink_metadata()?.file_type().is_symlink() {
            bail!("symlink in package path");
        }
    }
    if !p.is_file() {
        bail!("expected regular package file");
    }
    Ok(p)
}
/// Read only tracked paths from the pinned checkout. Do not package a developer's
/// untracked files, evaluation fixtures, or last30days development tools and assets.
pub(crate) fn files(
    root: &Path,
    pin: &Pin,
    sub: &str,
    id: &str,
    publisher: &Path,
    skill: &Skill,
) -> Result<BTreeMap<String, PathBuf>> {
    if !root.join(".git").exists() || git(root, &["rev-parse", "HEAD"])?.trim() != pin.revision {
        bail!("incorrect upstream checkout for {id}. Run ./install.sh sources");
    }
    if !git(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "HEAD",
            "--",
        ],
    )?
    .is_empty()
    {
        bail!("modified upstream checkout for {id}");
    }
    let mut paths = BTreeMap::new();
    let prefix = format!("{sub}/");
    for path in
        git(root, &["ls-tree", "-rz", "--name-only", "HEAD", "--", sub])?.split_terminator('\0')
    {
        let name = path
            .strip_prefix(&prefix)
            .context("bad upstream package root")?;
        if name.starts_with("evals/") || (id == "last30days" && name.starts_with("assets/")) {
            continue;
        }
        paths.insert(name.to_string(), checked_file(root, path)?);
    }
    if !paths.contains_key("SKILL.md") {
        bail!("no SKILL.md for {id}");
    }
    // The pinned package lists its development scripts as literal paths. Keep
    // agent metadata and all notices. Never interpret patterns or run its build.
    if id == "last30days" && paths.contains_key(".skillignore") {
        let ignore = git(root, &["show", &format!("HEAD:{sub}/.skillignore")])?;
        for name in ignore.lines().filter(|line| line.starts_with("scripts/")) {
            paths.remove(name);
        }
    }
    // Replace only declared, tracked Markdown. Never follow native discovery links.
    for name in skill.overrides() {
        let file = paths
            .get_mut(name)
            .with_context(|| format!("unknown override {id}/{name}"))?;
        *file = checked_file(
            publisher,
            &format!("skills/{}/{id}/{name}", skill.category()),
        )?;
    }
    for (rel, expected) in &pin.notices {
        let path = checked_file(root, rel)?;
        let actual = hex::encode(Sha256::digest(std::fs::read(&path)?));
        if !actual.eq_ignore_ascii_case(expected) {
            bail!("notice checksum mismatch for {id}: {rel}");
        }
        let name = if paths.contains_key(rel) {
            format!("UPSTREAM-{rel}")
        } else {
            rel.clone()
        };
        if paths.insert(name, path).is_some() {
            bail!("notice path collision for {id}: {rel}");
        }
    }
    Ok(paths)
}
