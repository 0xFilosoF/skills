//! Stable digests of skill paths and file content.

// Fork of haowjy/mars-agents src/hash/mod.rs (MIT, see THIRD_PARTY.md).
use {
    crate::source::Tree,
    sha2::{Digest, Sha256},
};

pub fn hash_bytes(content: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(content)))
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
