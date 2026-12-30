//! Lock a stable sidecar. Replacing the data file must never replace the lock inode.

use {
    super::{State, View},
    crate::{hash, source},
    anyhow::{Context, Result, ensure},
    std::{
        fs::{self, File, OpenOptions},
        io::{ErrorKind, Write},
        path::{Path, PathBuf},
    },
    tempfile::NamedTempFile,
};

const LIMIT: u64 = 32 * 1024 * 1024;

pub(super) struct Store {
    pub name: String,
    dir: PathBuf,
}

fn directory(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(path)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(e.into());
    }
    ensure!(
        source::exists(path)? && path.is_dir(),
        "expected {}",
        path.display()
    );
    Ok(())
}

fn guard(path: &Path) -> Result<File> {
    if source::exists(path)? {
        ensure!(path.is_file(), "expected regular guard file");
    }
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?)
}

impl Store {
    pub fn new(name: String) -> Self {
        Self {
            dir: Path::new(".ryvz/flows").join(format!("flow-{name}")),
            name,
        }
    }

    fn binding(&self) -> Result<String> {
        Ok(hash::hash_bytes(
            self.dir.canonicalize()?.as_os_str().as_encoded_bytes(),
        ))
    }

    fn check(&self) -> Result<()> {
        for path in [Path::new(".ryvz"), Path::new(".ryvz/flows"), &self.dir] {
            ensure!(
                source::exists(path)? && path.is_dir(),
                "missing flow {}",
                self.name
            );
        }
        Ok(())
    }

    // A hint for waking an idle dispatcher only. Correctness never depends on mtimes.
    pub fn stamp(&self) -> Option<(std::time::SystemTime, u64)> {
        let file = self.dir.join("state.json").symlink_metadata().ok()?;
        Some((file.modified().ok()?, file.len()))
    }

    pub fn start(&self, mut state: State) -> Result<super::Status> {
        // Check the whole plan before creating any local state.
        let initial = state.view()?.status;
        directory(Path::new(".ryvz"))?;
        let root = Path::new(".ryvz/flows");
        directory(root)?;
        // Ignore all local state before writing any private task data.
        let ignore = root.join(".gitignore");
        if !source::exists(&ignore)? {
            let mut file = NamedTempFile::new_in(root)?;
            file.write_all(b"*\n")?;
            if let Err(e) = file.persist_noclobber(&ignore)
                && e.error.kind() != ErrorKind::AlreadyExists
            {
                return Err(e.error.into());
            }
        }
        ensure!(
            source::text(&ignore)?.trim() == "*",
            "expected * in .ryvz/flows/.gitignore"
        );
        directory(&self.dir)?;
        let lock = guard(&self.dir.join("state.lock"))?;
        lock.lock()?;
        ensure!(
            !source::exists(&self.dir.join("state.json"))?,
            "flow already exists, choose another name"
        );
        let file = tempfile::Builder::new()
            .rand_bytes(20)
            .tempfile_in(&self.dir)?;
        state.binding = self.binding()?;
        state.nonce = hash::hash_bytes(file.path().as_os_str().as_encoded_bytes());
        self.save(file, &state)?;
        Ok(initial)
    }

    // One dispatcher at a time. Readers, external input writers and manual submissions
    // use only state.lock and are never blocked by a running adapter.
    pub fn dispatcher(&self) -> Result<File> {
        self.check()?;
        let lock = guard(&self.dir.join("runner.lock"))?;
        lock.try_lock()
            .context("cannot acquire dispatcher lock. Is another run active?")?;
        Ok(lock)
    }

    fn load(&self, write: bool) -> Result<(File, State, View)> {
        self.check()?;
        let lock = guard(&self.dir.join("state.lock"))?;
        if write {
            lock.lock()?
        } else {
            lock.lock_shared()?
        }
        let path = self.dir.join("state.json");
        let meta = path.symlink_metadata().context("missing flow state")?;
        ensure!(meta.is_file() && meta.len() <= LIMIT, "invalid state file");
        let state: State =
            serde_json::from_slice(&fs::read(path)?).context("invalid flow state")?;
        ensure!(
            state.binding == self.binding()?,
            "flow belongs to a different directory. Use --root with the original project"
        );
        let view = state.view()?;
        Ok((lock, state, view))
    }

    pub fn read<T>(&self, f: impl FnOnce(&State, &View) -> Result<T>) -> Result<T> {
        let (_lock, state, view) = self.load(false)?;
        f(&state, &view)
    }

    pub fn write<T>(&self, f: impl FnOnce(&mut State, &View) -> Result<T>) -> Result<T> {
        let (_lock, mut state, view) = self.load(true)?;
        let result = f(&mut state, &view)?;
        self.save(NamedTempFile::new_in(&self.dir)?, &state)?;
        Ok(result)
    }

    fn save(&self, mut file: NamedTempFile, state: &State) -> Result<()> {
        let data = serde_json::to_vec(state)?;
        ensure!(data.len() as u64 <= LIMIT, "flow state exceeds 32 MiB");
        // Wrapping a valid standalone value in a plan or result can exceed
        // the decoder's depth limit. The previous revision must stay readable.
        let restored: State = serde_json::from_slice(&data)
            .context("cannot restore flow state. Reduce JSON nesting")?;
        ensure!(
            serde_json::to_vec(&restored)? == data,
            "unstable JSON value"
        );
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        file.persist(self.dir.join("state.json"))
            .context("saving flow state")?;
        #[cfg(unix)]
        File::open(&self.dir)?.sync_all()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Seek;

    #[test]
    fn failed_replacement_preserves_the_original_state() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Store {
            name: "test".into(),
            dir: dir.path().to_owned(),
        };
        let mut state = State::new(include_str!("../../examples/flow/checked/faq.toml"))?;
        store.save(NamedTempFile::new_in(&store.dir)?, &state)?;
        let path = store.dir.join("state.json");
        let before = fs::read(&path)?;
        state.set("days", 1, serde_json::json!(30))?;
        let mut temp = NamedTempFile::new_in(&store.dir)?;
        // A lost temporary inode simulates interruption after writing and before rename.
        temp.write_all(b"partial")?;
        temp.rewind()?;
        #[cfg(unix)]
        {
            fs::remove_file(temp.path())?;
            assert!(store.save(temp, &state).is_err());
        }
        #[cfg(not(unix))]
        drop(temp);
        assert_eq!(before, fs::read(&path)?);
        let mut original: State = serde_json::from_slice(&before)?;
        assert_eq!(original.set("days", 1, serde_json::json!(14))?, 1);
        Ok(())
    }
}
