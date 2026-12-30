//! Test every component before touching the filesystem, including for missing paths.

use {
    super::{Action, Scope},
    anyhow::{Context, Result, ensure},
    std::{fs::File, io::Read, path::Path},
};

pub(crate) fn protected(target: &str, action: Action) -> Option<&'static str> {
    for name in target.split('/') {
        let lower = name.to_ascii_lowercase();
        let name = lower.as_str();
        if name == ".envrc" || name.ends_with(".env") || name.contains(".env.") {
            return Some("builtin.dotenv");
        }
        if matches!(
            name,
            ".ssh"
                | ".aws"
                | ".gnupg"
                | ".kube"
                | ".docker"
                | ".netrc"
                | ".npmrc"
                | ".pypirc"
                | ".git-credentials"
                | "secrets"
                | "id_rsa"
                | "id_ed25519"
        ) || [".pem", ".key", ".p12", ".pfx"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
        {
            return Some("builtin.credentials");
        }
        if matches!(
            name,
            ".git"
                | ".ryvz"
                | ".ryvz-applying"
                | ".openctx"
                | "openctx.toml"
                | "state.sqlite3"
                | "state.sqlite3-wal"
                | "state.sqlite3-shm"
                | "control.sock"
                | "ryvz.toml"
                | "ryvz.lock"
                | "hooks.json"
                | ".github"
                | ".gitlab-ci.yml"
        ) || (action != Action::Read
            && matches!(
                name,
                ".gitattributes"
                    | ".gitmodules"
                    | ".gitignore"
                    | ".agents"
                    | "plans"
                    | ".claude"
                    | ".codex"
                    | ".pi"
                    | ".opencode"
            ))
        {
            return Some("builtin.control");
        }
    }
    None
}

pub(crate) fn require_safe(path: &str) -> Result<()> {
    Scope::default().require(Action::Read, path)
}

pub(crate) fn single_link(file: &std::fs::Metadata) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(file.nlink() == 1, "hard link refused");
    }
    ensure!(file.is_file(), "expected a regular file");
    Ok(())
}

/// Use one descriptor for validation and reading. Restricted execution requires
/// Linux. Other hosts retain the portable symlink checks for trusted adapters.
pub(crate) fn open(path: &Path) -> Result<File> {
    #[cfg(target_os = "linux")]
    {
        beneath(rustix::fs::CWD, path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let file = File::open(path)?;
        single_link(&file.metadata()?)?;
        Ok(file)
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn beneath(root: impl std::os::fd::AsFd, path: &Path) -> Result<File> {
    use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
    let fd = openat2(
        root,
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )
    .context("cannot open a regular project file without following links")?;
    let file = File::from(fd);
    single_link(&file.metadata()?)?;
    Ok(file)
}

pub(crate) fn text(name: &str) -> Result<String> {
    let path = crate::prompt::project_file(name)?;
    let mut buffer = String::new();
    open(&path)?.take(4_194_305).read_to_string(&mut buffer)?;
    ensure!(buffer.len() <= 4_194_304, "project document exceeds 4 MiB");
    scan(&buffer)?;
    Ok(buffer)
}

/// Reject recognizable credentials without logging matched data. A heuristic
/// cannot detect arbitrary secrets placed in an otherwise approved document.
pub(crate) fn scan(text: &str) -> Result<()> {
    for line in text.lines() {
        let key = line.contains("-----BEGIN ") && line.contains("PRIVATE KEY-----");
        let token = [
            "ghp_",
            "github_pat_",
            "sk-proj-",
            "xoxb-",
            "lin_api_",
            "ryvz-secret-canary-",
        ]
        .iter()
        .any(|prefix| {
            line.split(prefix).skip(1).any(|s| {
                s.bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                    .count()
                    >= 16
            })
        });
        ensure!(!key && !token, "policy_denied (builtin.sensitive_output)");
    }
    Ok(())
}
