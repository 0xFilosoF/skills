//! An opt-in, packet-only Linux worker. No checkout, home, host socket, network
//! or writable host mount enters the worker namespace. Only the host commits results.

use {
    anyhow::{Context, Result, ensure},
    std::{collections::BTreeMap, path::Path, process::Command, time::Duration},
    tempfile::TempDir,
};

pub(crate) const BACKEND: &str = "bubblewrap-seccomp-v1";

pub(crate) struct Sandbox {
    _stage: TempDir,
    pub command: Command,
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn sandbox(root: &Path) -> Result<Command> {
    use {
        seccompiler::{BpfProgram, SeccompAction, SeccompFilter},
        std::io::{Seek, Write},
    };
    let blocked = [
        libc::SYS_socket,
        libc::SYS_connect,
        libc::SYS_bind,
        libc::SYS_listen,
        libc::SYS_io_uring_setup,
        libc::SYS_setns,
        libc::SYS_unshare,
        libc::SYS_mount,
        libc::SYS_ptrace,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
    ];
    let filter: BpfProgram = SeccompFilter::new(
        blocked.into_iter().map(|number| (number, vec![])).collect(),
        SeccompAction::Allow,
        SeccompAction::Errno(libc::EPERM as u32),
        std::env::consts::ARCH.try_into()?,
    )?
    .try_into()?;
    // Use the child's diagnostic descriptor for the private filter. The worker
    // has no direct stderr path to a terminal, log collector or parent process.
    let mut fd = tempfile::tempfile()?;
    for op in filter {
        fd.write_all(&op.code.to_ne_bytes())?;
        fd.write_all(&[op.jt, op.jf])?;
        fd.write_all(&op.k.to_ne_bytes())?;
    }
    fd.rewind()?;
    // Bubblewrap inherits descriptors supplied by the invoking shell. Close
    // them in a fresh, single-threaded process before entering the sandbox.
    // The launcher executes fixed code with no site hooks or ambient environment.
    let mut command = Command::new("/usr/bin/python3");
    command.args([
        "-I",
        "-S",
        "-c",
        r#"
import os, sys
os.closerange(3, max(map(int, os.listdir('/proc/self/fd'))) + 1)
os.execv('/usr/bin/bwrap', sys.argv[1:])
"#,
        "/usr/bin/bwrap",
    ]);
    command
        .current_dir("/")
        .env_clear()
        .stderr(fd)
        .args([
            "--unshare-user",
            "--disable-userns",
            "--assert-userns-disabled",
            "--unshare-pid",
            "--unshare-net",
            "--unshare-uts",
            "--unshare-ipc",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--setenv",
            "PATH",
            "/usr/bin",
            "--setenv",
            "HOME",
            "/tmp",
            "--setenv",
            "TMPDIR",
            "/tmp",
            "--setenv",
            "LC_ALL",
            "C.UTF-8",
            "--ro-bind",
            "/usr/bin",
            "/usr/bin",
            "--ro-bind",
            "/usr/lib",
            "/usr/lib",
            "--ro-bind",
            "/lib",
            "/lib",
            "--ro-bind-try",
            "/lib64",
            "/lib64",
            "--symlink",
            "usr/bin",
            "/bin",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--size",
            "67108864",
            "--tmpfs",
            "/tmp",
            "--ro-bind",
        ])
        .arg(root)
        .args(["/work", "--chdir", "/work", "--seccomp", "2"]);
    Ok(command)
}

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
fn sandbox(_: &Path) -> Result<Command> {
    anyhow::bail!("isolation_unavailable. The verified profile requires Linux x86_64 or aarch64")
}

pub(crate) fn probe() -> Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("approved"), "public")?;
    let mut command = sandbox(dir.path())?;
    command.args(["--","/usr/bin/python3","-I","-c", r#"
import errno, os, socket, subprocess, sys
assert os.getcwd() == '/work'
assert os.environ['HOME'] == '/tmp'
assert not any(k in os.environ for k in ['RYVZ_OPENCTX_ROOT','SSH_AUTH_SOCK','LINEAR_API_KEY'])
assert not any(os.path.exists(p) for p in ['/home','/root','/run','/.git','/work/.env'])
assert open('approved').read() == 'public'
try:
    open('approved', 'w')
    raise AssertionError('writable input')
except OSError as e:
    assert e.errno == errno.EROFS
try:
    socket.socket()
    raise AssertionError('socket creation permitted')
except OSError as e:
    assert e.errno == errno.EPERM
assert subprocess.run(['/bin/sh','-c','test ! -e /home && test ! -e /run']).returncode == 0
assert all(int(fd) <= 2 or not os.path.exists('/proc/self/fd/'+fd) for fd in os.listdir('/proc/self/fd'))
print('isolated')
"#]);
    let result = super::process::invoke(command, &(), Duration::from_secs(8), 1024).context(
        "isolation_unavailable. Check /usr/bin/bwrap, Python 3, user namespaces and seccomp",
    )?;
    ensure!(
        std::io::read_to_string(result)?.trim() == "isolated",
        "isolation_unavailable. Probe failed"
    );
    Ok(())
}

pub(crate) fn prepare(
    executable: &Path,
    expected_digest: &str,
    files: &BTreeMap<String, String>,
) -> Result<Sandbox> {
    use crate::{hash, rules::files as sources};
    let stage = tempfile::tempdir()?;
    let root = stage.path().join("work");
    std::fs::create_dir(&root)?;
    for (name, expected) in files {
        let text = sources::text(name)?;
        ensure!(
            hash::hash_bytes(text.as_bytes()) == *expected,
            "input changed during staging"
        );
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().context("missing staging directory")?)?;
        std::fs::write(path, text)?;
    }
    let program = stage.path().join("adapter");
    std::fs::copy(executable, &program)?;
    ensure!(
        hash::file(&program)? == expected_digest,
        "driver changed after verification"
    );
    let mut command = sandbox(&root)?;
    command
        .arg("--ro-bind")
        .arg(&program)
        .args(["/adapter", "--", "/adapter"]);
    Ok(Sandbox {
        _stage: stage,
        command,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires Linux, bubblewrap, user namespaces and Python 3"]
    fn linux_boundary() {
        super::probe().unwrap();
    }
}
