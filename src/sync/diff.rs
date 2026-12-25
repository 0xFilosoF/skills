//! Classify changes using prior ownership and the observed on-disk files.

// Specialized fork of Mars sync/diff.rs (MIT). Pre-hashed inputs, one output root.
// A path with no prior record never becomes managed through a directory scan.
use crate::lock::LockedItem;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffEntry {
    Add,
    Update,
    Unchanged,
    Conflict,
    Orphan { edited: bool },
    LocalModified,
    Unmanaged,
}

pub fn compute(
    locked: Option<&LockedItem>,
    target: Option<&LockedItem>,
    disk: Option<&str>,
) -> DiffEntry {
    use DiffEntry::*;
    let Some(target_item) = target else {
        return Orphan {
            edited: locked.is_some_and(|item| edited(disk, item, None)),
        };
    };
    if let Some(locked_item) = locked {
        let effective_installed = target_item.installed_checksum.as_deref();
        let source_changed = target_item.source_checksum != locked_item.source_checksum
            || effective_installed != locked_item.installed_checksum.as_deref();
        let local_changed = edited(disk, locked_item, effective_installed);
        match (source_changed, local_changed) {
            (false, false) => {
                if disk.is_some() {
                    Unchanged
                } else {
                    Add
                }
            }
            (true, false) => Update,
            (false, true) => LocalModified,
            (true, true) => Conflict,
        }
    } else if disk.is_some() {
        Unmanaged
    } else {
        Add
    }
}
fn edited(disk: Option<&str>, locked: &LockedItem, planned: Option<&str>) -> bool {
    let Some(disk_hash) = disk else { return false };
    Some(disk_hash) != locked.installed_checksum.as_deref() && Some(disk_hash) != planned
}

#[cfg(test)]
mod tests {
    use super::{DiffEntry::*, *};

    fn item(hash: &str) -> LockedItem {
        LockedItem {
            source_checksum: hash.to_owned(),
            installed_checksum: Some(hash.to_owned()),
            upstream: None,
            owners: Default::default(),
        }
    }

    #[test]
    fn ownership_and_drift_control_replacement() {
        let a = item("a");
        let b = item("b");
        assert_eq!(compute(None, Some(&a), None), Add);
        assert_eq!(compute(None, Some(&a), Some("a")), Unmanaged);
        assert_eq!(compute(Some(&a), Some(&a), Some("a")), Unchanged);
        assert_eq!(compute(Some(&a), Some(&a), None), Add);
        assert_eq!(compute(Some(&a), Some(&b), Some("a")), Update);
        assert_eq!(compute(Some(&a), Some(&a), Some("edit")), LocalModified);
        assert_eq!(compute(Some(&a), Some(&b), Some("edit")), Conflict);
        assert_eq!(compute(Some(&a), None, Some("a")), Orphan { edited: false });
        assert_eq!(
            compute(Some(&a), None, Some("edit")),
            Orphan { edited: true }
        );
    }
}
