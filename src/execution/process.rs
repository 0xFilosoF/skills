//! Bound the lifetime of a single child and keep its protocol off the command line.

use {
    anyhow::{Context, Result, bail, ensure},
    serde::Serialize,
    std::{
        fs::File,
        io::Seek,
        process::Command,
        thread,
        time::{Duration, Instant},
    },
};

#[derive(Debug)]
pub(crate) struct Transient(&'static str);

impl std::fmt::Display for Transient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Transient {}

pub(crate) fn invoke(
    adapter: Command,
    packet: &impl Serialize,
    timeout: Duration,
    limit: u64,
) -> Result<File> {
    observed(adapter, packet, timeout, limit, |_| Ok(()))
}

pub(crate) fn observed(
    mut adapter: Command,
    packet: &impl Serialize,
    timeout: Duration,
    limit: u64,
    mut observe: impl FnMut(Duration) -> Result<()>,
) -> Result<File> {
    // Independent anonymous files avoid pipe deadlocks and keep task data out of argv.
    let mut input = tempfile::tempfile()?;
    serde_json::to_writer(&mut input, packet)?;
    input.rewind()?;
    let mut output = tempfile::tempfile()?;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        adapter.process_group(0);
    }
    let mut child = adapter
        .stdin(input)
        .stdout(output.try_clone()?)
        .spawn()
        .context("starting flow adapter")?;
    let start = Instant::now();
    let result: Result<()> = (|| {
        observe(Duration::ZERO)?;
        loop {
            if let Some(status) = child.try_wait()? {
                if status.code() == Some(75) {
                    return Err(Transient("adapter reported a temporary failure").into());
                }
                ensure!(status.success(), "adapter exited with {status}");
                return Ok(());
            }
            if start.elapsed() >= timeout {
                return Err(Transient("adapter exceeded its time or output limit").into());
            }
            if output.metadata()?.len() > limit {
                bail!("adapter exceeded its time or output limit");
            }
            observe(start.elapsed())?;
            thread::sleep(Duration::from_millis(20));
        }
    })();
    if let Err(e) = result {
        if !matches!(child.try_wait(), Ok(Some(_))) {
            #[cfg(unix)]
            {
                use rustix::process::{Pid, Signal, kill_process_group};
                let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
            }
            let _ = child.kill();
            child.wait()?;
        }
        return Err(e);
    }
    output.rewind()?;
    ensure!(
        output.metadata()?.len() <= limit,
        "adapter exceeded its time or output limit"
    );
    Ok(output)
}
