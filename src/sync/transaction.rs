//! Stage on the destination filesystem, install the lock last and roll back failed moves.

use {
    super::{Change, snapshot},
    crate::{
        hash,
        lock::{self, LOCK, MANIFEST, STORE},
        source,
    },
    anyhow::{Context, Result, bail},
    std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
    },
};

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}
pub(super) const GUARD: &str = ".ryvz-applying";

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = fs::remove_dir(GUARD);
    }
}
struct Move {
    dest: PathBuf,
    backup: Option<PathBuf>,
    added: bool,
}
fn replace(
    journal: &mut Vec<Move>,
    stage: &Path,
    dest: &Path,
    prepared: Option<&Path>,
) -> Result<()> {
    let backup = if source::exists(dest)? {
        let path = stage.join(format!("old-{}", journal.len()));
        fs::rename(dest, &path)?;
        Some(path)
    } else {
        None
    };
    journal.push(Move {
        dest: dest.to_owned(),
        backup,
        added: false,
    });
    if let Some(path) = prepared {
        fs::rename(path, dest)?;
        journal.last_mut().context("missing rollback record")?.added = true;
    }
    Ok(())
}
fn rollback(changes: &[Move], stage: &Path) -> Result<()> {
    for (i, m) in changes.iter().enumerate().rev() {
        if m.added {
            fs::rename(&m.dest, stage.join(format!("undo-{i}")))?;
        }
        if let Some(old) = &m.backup {
            fs::rename(old, &m.dest)?;
        }
    }
    Ok(())
}
pub(super) fn apply(
    changes: &[Change],
    manifest: Option<&str>,
    new_lock: Option<&str>,
    prev_config: Option<String>,
    prev_lock: Option<String>,
) -> Result<()> {
    fs::create_dir(GUARD).context("cannot acquire .ryvz-applying guard")?;
    let _guard = Guard;
    let temp = tempfile::Builder::new()
        .prefix(".ryvz-stage-")
        .tempdir_in(".")?;
    let stage = temp.path();
    let mut journal = vec![];
    let mut created = Vec::new();
    let action = (|| -> Result<()> {
        for change in changes {
            if let Some(tree) = &change.after {
                let dir = stage.join(format!("new-{}", change.id));
                fs::create_dir(&dir)?;
                for (path, data) in tree {
                    let dest = dir.join(path);
                    fs::create_dir_all(dest.parent().context("invalid staged path")?)?;
                    write_file(&dest, data)?;
                    #[cfg(unix)]
                    if path.starts_with("scripts/") && data.starts_with(b"#!") {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))?;
                    }
                }
                if source::read_tree(&dir)? != *tree {
                    bail!("staged tree failed verification");
                }
            }
        }
        for (name, data) in [(MANIFEST, manifest), (LOCK, new_lock)] {
            if let Some(s) = data {
                write_file(&stage.join(name), s.as_bytes())?
            }
        }
        if snapshot(MANIFEST)? != prev_config || snapshot(LOCK)? != prev_lock {
            bail!("manifest or lock changed during sync");
        }
        lock::check_root()?;
        for path in [".agents", STORE] {
            let dir = Path::new(path);
            if !source::exists(dir)? {
                fs::create_dir(dir)?;
                created.push(dir);
            }
        }
        for change in changes {
            if lock::disk_tree(&change.id)?.as_ref().map(hash::tree) != change.before {
                bail!("concurrent edit during sync");
            }
            let new = stage.join(format!("new-{}", change.id));
            let dest = Path::new(STORE).join(&change.id);
            replace(
                &mut journal,
                stage,
                &dest,
                change.after.as_ref().map(|_| new.as_path()),
            )?;
        }
        // A slow package move can outlive concurrent edits to either document.
        if snapshot(MANIFEST)? != prev_config || snapshot(LOCK)? != prev_lock {
            bail!("manifest or lock changed during sync");
        }
        for (name, data) in [(MANIFEST, manifest), (LOCK, new_lock)] {
            if data.is_some() {
                replace(
                    &mut journal,
                    stage,
                    Path::new(name),
                    Some(&stage.join(name)),
                )?;
            }
        }
        Ok(())
    })();
    if let Err(e) = action {
        if let Err(recovery) = rollback(&journal, stage) {
            bail!(
                "{e}. Rollback failed ({recovery}). Preserve backups in {}",
                temp.keep().display()
            );
        }
        for dir in created.into_iter().rev() {
            let _ = fs::remove_dir(dir);
        }
        return Err(e);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_second_rename_restores_all_preimages() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let p = dir.path();
        let mut journal = vec![];
        fs::write(p.join("a"), "A")?;
        fs::write(p.join("b"), "B")?;
        fs::write(p.join("c"), "C")?;
        replace(&mut journal, p, &p.join("a"), Some(&p.join("c")))?;
        assert!(replace(&mut journal, p, &p.join("b"), Some(&p.join("missing"))).is_err());
        rollback(&journal, p)?;
        assert_eq!(fs::read_to_string(p.join("a"))?, "A");
        assert_eq!(fs::read_to_string(p.join("b"))?, "B");
        Ok(())
    }
}
