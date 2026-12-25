//! Validate the publisher and embed selected packages from prepared submodules.

#[path = "src/config/mod.rs"]
mod config;
#[path = "src/upstream.rs"]
mod upstream;

use {
    anyhow::{Context, Result, ensure},
    config::{Pins, Publisher, Skill},
    std::{
        env, fs,
        path::{Path, PathBuf},
    },
};

fn include(id: &str, key: &str, path: &Path, lines: &mut Vec<String>) {
    println!("cargo:rerun-if-changed={}", path.display());
    let name = format!("{id}/{key}");
    lines.push(format!("({name:?}, include_bytes!({path:?}) as &[u8]),\n"));
}

fn local(dir: &Path, base: &Path, id: &str, out: &mut Vec<String>) -> Result<()> {
    ensure!(
        dir.symlink_metadata()?.is_dir(),
        "expected a local skill directory at {}",
        dir.display()
    );
    for file in fs::read_dir(dir)? {
        let entry = file?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            local(&path, base, id, out)?;
        } else {
            ensure!(
                kind.is_file(),
                "expected a regular file at {}",
                path.display()
            );
            let key = path
                .strip_prefix(base)?
                .to_str()
                .context("non-UTF8 skill path")?
                .replace('\\', "/");
            include(id, &key, &path, out);
        }
    }
    Ok(())
}

fn package(root: &Path, id: &str, skill: &Skill, pins: &Pins, out: &mut Vec<String>) -> Result<()> {
    if let Some((key, path)) = skill.import() {
        let repo = root.join("upstreams").join(key);
        for (name, file) in upstream::files(&repo, &pins[key], path, id, root, skill)? {
            include(id, &name, &file, out);
        }
    } else {
        let dir = root.join("skills").join(skill.category()).join(id);
        println!("cargo:rerun-if-changed={}", dir.display());
        ensure!(dir.join("SKILL.md").is_file(), "missing SKILL.md");
        local(&dir, &dir, id, out)?;
    }
    Ok(())
}

fn main() -> Result<()> {
    for input in ["ryvz.toml", "ryvz.lock", "src/config", "src/upstream.rs"] {
        println!("cargo:rerun-if-changed={input}");
    }
    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").context("missing manifest directory")?);
    let output = PathBuf::from(env::var_os("OUT_DIR").context("missing output directory")?);
    let publisher = Publisher::from_table(config::document(include_str!("ryvz.toml"))?)?;
    let pins = publisher.pins(include_str!("ryvz.lock"))?;
    // The full publisher lock also contains optional installer tools.
    fs::write(output.join("sources.toml"), toml::to_string(&pins)?)?;
    let mut files = Vec::new();
    for (id, skill) in &publisher.skills {
        package(&root, id, skill, &pins, &mut files)
            .with_context(|| format!("cannot embed {id}. Run ./install.sh sources"))?;
    }
    files.sort();
    fs::write(output.join("files.rs"), format!("&[{}]", files.concat()))?;
    Ok(())
}
