//! A portable record of the exact accepted bytes. The expected snapshot must
//! arrive through a trusted channel independent of the files under review.

use {
    super::Map,
    crate::{hash, lock, prompt},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    std::{fs, io::Write, path::Path},
};

/// Never overwrite a checkout or use plan data to select the destination.
pub(super) fn export(out: &Path, files: Vec<(&str, &str)>) -> Result<()> {
    ensure!(!files.is_empty(), "expected declared artifacts");
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(out)
        .context("export requires a new directory under an existing parent")?;
    for (name, value) in files {
        let path = out.join(name);
        fs::create_dir_all(path.parent().context("missing export parent")?)?;
        fs::File::create_new(&path)?.write_all(value.as_bytes())?;
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    version: u8,
    context: String,
    files: Map<String>,
    pub snapshot: String,
}

impl Receipt {
    pub fn new(context: String, files: Map<String>) -> Result<Self> {
        let bytes = serde_json::to_vec(&("ryvz-flow-v1", &context, &files))?;
        Ok(Self {
            version: 1,
            context,
            files,
            snapshot: hash::hash_bytes(&bytes),
        })
    }

    pub fn verify(self, expected: &str) -> Result<usize> {
        ensure!(
            self.version == 1 && lock::checksum(&self.context),
            "invalid receipt"
        );
        ensure!(
            !self.files.is_empty() && self.files.len() <= 128,
            "expected declared artifacts"
        );
        // Validate the entire receipt against the pinned ID before opening any candidate files.
        let actual = Self::new(self.context, self.files)?;
        ensure!(
            self.snapshot == expected && actual.snapshot == expected,
            "acceptance snapshot changed"
        );
        // Check the whole set again to detect an earlier file changing while
        // later files are still being checked. Use a frozen checkout in CI.
        for _ in 0..2 {
            for (path, checksum) in &actual.files {
                let file = prompt::project_file(path)?;
                ensure!(
                    file.metadata()?.len() <= super::LIMIT && hash::file(&file)? == *checksum,
                    "artifact changed: {path}"
                );
            }
        }
        Ok(actual.files.len())
    }
}
