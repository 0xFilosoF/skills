//! Give trusted OpenCtx 0.3 a private copy of its declared Markdown roots.
//! A required document excluded by the baseline stays missing in the copy.

use {
    crate::{
        rules::{Action, files},
        source,
    },
    anyhow::{Context, Result, ensure},
    std::{fs, io::Read, path::Path},
    tempfile::TempDir,
};

struct Copy<'a> {
    base: &'a Path,
    stage: &'a Path,
    entries: usize,
    bytes: usize,
}

impl Copy<'_> {
    fn walk(&mut self, relative: &Path, depth: usize) -> Result<()> {
        ensure!(depth <= 128, "knowledge root too deep");
        let dir = self.base.join(relative);
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "invalid knowledge directory"
        );
        fs::create_dir_all(self.stage.join(relative))?;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let os = entry.file_name();
            // The pinned reader ignores hidden entries.
            if os.as_encoded_bytes().first() == Some(&b'.') {
                continue;
            }
            let name = os.to_str().context("invalid knowledge filename")?;
            self.entries += 1;
            ensure!(self.entries <= 200_000, "too many knowledge entries");
            if files::protected(name, Action::Read).is_some() {
                continue;
            }
            ensure!(source::segment(name), "invalid knowledge path");
            let path = relative.join(name);
            let meta = entry.path().symlink_metadata()?;
            if meta.is_dir() {
                self.walk(&path, depth + 1)?;
            } else {
                files::single_link(&meta)?;
                let dest = self.stage.join(&path);
                if name.ends_with(".md") {
                    let text = read(self.base, &path)?;
                    self.bytes += text.len();
                    ensure!(self.bytes <= 128 * 1024 * 1024, "knowledge exceeds 128 MiB");
                    fs::write(dest, text)?;
                } else if !dest.exists() {
                    // Preserve file presence for link checks without copying content.
                    fs::File::create_new(dest)?;
                }
            }
        }
        Ok(())
    }
}

fn read(root: &Path, relative: &Path) -> Result<String> {
    #[cfg(target_os = "linux")]
    let dir = fs::File::open(root)?;
    #[cfg(target_os = "linux")]
    let file = files::beneath(&dir, relative)?;
    #[cfg(not(target_os = "linux"))]
    let file = {
        let path = root.join(relative);
        files::single_link(&path.symlink_metadata()?)?;
        fs::File::open(path)?
    };
    let mut text = String::new();
    file.take(4_194_305).read_to_string(&mut text)?;
    ensure!(text.len() <= 4_194_304, "knowledge document exceeds 4 MiB");
    files::scan(&text)?;
    Ok(text)
}

pub(super) fn stage(root: &Path, config: &str) -> Result<TempDir> {
    let text = read(root, Path::new(config))?;
    let table = toml::from_str::<toml::Table>(&text)
        .map_err(|_| anyhow::anyhow!("invalid openctx config"))?;
    let bundles = table
        .get("bundles")
        .and_then(toml::Value::as_array)
        .context("missing openctx bundles")?;
    let stage = tempfile::tempdir()?;
    let dest = stage.path().join(config);
    fs::create_dir_all(dest.parent().context("missing configuration directory")?)?;
    fs::write(dest, text)?;
    let mut copy = Copy {
        base: root,
        stage: stage.path(),
        entries: 0,
        bytes: 0,
    };
    for bundle in bundles {
        let path = bundle
            .get("root")
            .and_then(toml::Value::as_str)
            .context("missing bundle root")?;
        let relative = if matches!(path, "." | "./") {
            ""
        } else {
            let path = path
                .strip_prefix("./")
                .unwrap_or(path)
                .trim_end_matches('/');
            let public = path.strip_prefix(".openctx/").unwrap_or(path);
            files::require_safe(public)?;
            ensure!(
                !path.starts_with('/') && path.split('/').all(source::segment),
                "invalid knowledge root"
            );
            let mut cursor = root.to_owned();
            for component in path.split('/') {
                cursor.push(component);
                ensure!(
                    cursor.symlink_metadata()?.is_dir(),
                    "invalid knowledge root"
                );
            }
            path
        };
        copy.walk(Path::new(relative), 0)?;
    }
    Ok(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_approved_markdown_enters_the_workspace_copy() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let docs = root.join("docs");
        fs::create_dir_all(docs.join("secrets"))?;
        let name = "openctx.toml";
        let config =
            |path: &str| format!("schema = 1\n[[bundles]]\nalias = 'local'\nroot = '{path}'\n");
        fs::write(root.join(name), config("docs"))?;
        fs::write(docs.join("guide.md"), "public")?;
        let private = "ryvz-secret-canary-1234567890abcdef";
        for item in ["secrets/item.md", "test.env.md", "img.png", ".ENV"] {
            fs::write(docs.join(item), private)?;
        }
        let copy = stage(root, name)?;
        assert_eq!(
            fs::read_to_string(copy.path().join("docs/guide.md"))?,
            "public"
        );
        assert_eq!(fs::metadata(copy.path().join("docs/img.png"))?.len(), 0);
        for item in ["secrets", "test.env.md", ".ENV"] {
            assert!(!copy.path().join("docs").join(item).exists());
        }
        fs::write(root.join(name), config("docs/.env.local"))?;
        assert!(
            stage(root, name)
                .unwrap_err()
                .to_string()
                .contains("builtin.dotenv")
        );
        fs::write(root.join(name), config("docs"))?;
        #[cfg(unix)]
        {
            fs::hard_link(docs.join(".ENV"), docs.join("alias.md"))?;
            assert!(stage(root, name).is_err());
            fs::remove_file(docs.join("alias.md"))?;
            std::os::unix::fs::symlink(".ENV", docs.join("alias.md"))?;
            assert!(stage(root, name).is_err());
            fs::remove_file(docs.join("alias.md"))?;
        }
        fs::write(docs.join("guide.md"), private)?;
        assert!(
            stage(root, name)
                .unwrap_err()
                .to_string()
                .contains("builtin.sensitive_output")
        );
        Ok(())
    }
}
