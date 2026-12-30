//! Bound filesystem reads and validate Markdown metadata for every package source.

use {
    anyhow::{Context, Result, bail},
    std::{collections::BTreeMap, fs, path::Path},
};

pub(crate) type Tree = BTreeMap<String, Vec<u8>>;

pub(crate) fn exists(p: &Path) -> Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_symlink() => bail!("symlink refused: {}", p.display()),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
pub(crate) fn text(p: &Path) -> Result<String> {
    let m = p
        .symlink_metadata()
        .with_context(|| format!("cannot read {}", p.display()))?;
    if !m.is_file() || m.len() > 4_194_304 {
        bail!("expected regular file up to 4 MiB: {}", p.display());
    }
    Ok(fs::read_to_string(p)?)
}
pub(crate) fn segment(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && !s.ends_with('.')
        && !s.ends_with(' ')
        && !s
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        && !s.eq_ignore_ascii_case(".git")
}
pub(crate) fn read_tree(root: &Path) -> Result<Tree> {
    fn visit(dir: &Path, pre: &str, out: &mut Tree, total: &mut u64, depth: usize) -> Result<()> {
        if depth > 32 || !dir.symlink_metadata()?.is_dir() {
            bail!("unsafe skill directory {}", dir.display());
        }
        for f in fs::read_dir(dir)? {
            let f = f?;
            let p = f.path();
            let name = f
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("non-Unicode path"))?;
            if !segment(&name) {
                bail!("invalid file name {name:?}");
            }
            let key = format!("{pre}{name}");
            crate::rules::files::require_safe(&key)?;
            let kind = f.file_type()?;
            if kind.is_dir() {
                visit(&p, &format!("{key}/"), out, total, depth + 1)?
            } else if kind.is_file() {
                let metadata = f.metadata()?;
                crate::rules::files::single_link(&metadata)?;
                let len = metadata.len();
                if len > 16 * 1024 * 1024 || *total + len > 64 * 1024 * 1024 || out.len() >= 4096 {
                    bail!("skill exceeds package limits");
                }
                *total += len;
                out.insert(key, fs::read(p)?);
            } else {
                bail!("non-regular file in skill: {}", p.display());
            }
        }
        Ok(())
    }
    let mut out = Tree::new();
    visit(root, "", &mut out, &mut 0, 0)?;
    Ok(out)
}

pub(crate) fn description(id: &str, tree: &Tree) -> Result<String> {
    let doc = std::str::from_utf8(
        tree.get("SKILL.md")
            .with_context(|| format!("missing SKILL.md for {id}"))?,
    )?
    .replace("\r\n", "\n");
    let front = doc
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .with_context(|| format!("invalid frontmatter in {id}"))?
        .0;
    let name = format!("name: {id}");
    if !front.lines().any(|l| l.trim_end() == name) {
        bail!("mismatched name for {id}");
    }
    let mut lines = front.lines();
    let raw = lines
        .find_map(|l| l.strip_prefix("description:"))
        .with_context(|| format!("missing description in {id}"))?
        .trim();
    let body = if matches!(raw, ">" | ">-" | ">+" | "|" | "|-" | "|+" | "") {
        lines
            .take_while(|l| l.is_empty() || l.starts_with(' ') || l.starts_with('\t'))
            .collect::<Vec<_>>()
            .join(" ")
    } else if raw.starts_with('"') {
        serde_json::from_str::<String>(raw)?
    } else {
        raw.trim_matches('\'').to_string()
    };
    let summary = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if summary.is_empty() {
        bail!("empty description for {id}");
    }
    Ok(summary)
}
