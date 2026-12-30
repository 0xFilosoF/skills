//! Stable digests of skill paths and file content.

// Fork of haowjy/mars-agents src/hash/mod.rs (MIT, see THIRD_PARTY.md).
use {
    crate::source::Tree,
    anyhow::{Result, ensure},
    sha2::{Digest, Sha256},
    std::{fs::File, io::Read, path::Path},
};

pub fn hash_bytes(content: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(content)))
}

/// Read a watched build or source file with constant memory. Limit the read
/// to the original length so a growing file cannot hold the reader forever.
pub(crate) fn file(path: &Path) -> Result<String> {
    let mut file = if path.is_absolute() {
        File::open(path)?
    } else {
        crate::rules::files::open(path)?
    };
    let before = file.metadata()?;
    let mut remaining = before.len();
    let mut digest = Sha256::new();
    let mut buf = [0; 64 * 1024];
    while remaining != 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..n])?;
        digest.update(&buf[..n]);
        remaining -= n as u64;
    }
    let after = path.symlink_metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            before.dev() == after.dev() && before.ino() == after.ino(),
            "file changed while reading"
        );
    }
    ensure!(
        after.is_file()
            && before.len() == after.len()
            && before.modified().ok() == after.modified().ok(),
        "file changed while reading {}",
        path.display()
    );
    Ok(format!("sha256:{}", hex::encode(digest.finalize())))
}

pub(crate) fn hash_file_manifest(mut entries: Vec<(String, String)>) -> String {
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut manifest = String::new();
    for (rel_path, hash) in &entries {
        manifest.push_str(rel_path);
        manifest.push(':');
        manifest.push_str(hash);
        manifest.push('\n');
    }

    hash_bytes(manifest.as_bytes())
}

pub fn tree(files: &Tree) -> String {
    hash_file_manifest(
        files
            .iter()
            .map(|(p, b)| (p.clone(), hash_bytes(b)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_is_order_independent() {
        let mut a = vec![
            ("z".to_owned(), hash_bytes(b"3")),
            ("a".to_owned(), hash_bytes(b"1")),
        ];
        let x = hash_file_manifest(a.clone());
        a.reverse();
        assert_eq!(x, hash_file_manifest(a.clone()));
        a[0].0 = "b".into();
        assert_ne!(x, hash_file_manifest(a));
    }
}
