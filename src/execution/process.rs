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

pub(crate) fn invoke(
    mut adapter: Command,
    packet: &impl Serialize,
    timeout: Duration,
    limit: u64,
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
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "adapter exited with {status}");
            break;
        }
        if start.elapsed() >= timeout || output.metadata()?.len() > limit {
            #[cfg(unix)]
            {
                use rustix::process::{Pid, Signal, kill_process_group};
                let _ = kill_process_group(Pid::from_child(&child), Signal::KILL);
            }
            let _ = child.kill();
            child.wait()?;
            bail!("adapter exceeded its time or output limit");
        }
        thread::sleep(Duration::from_millis(20));
    }
    output.rewind()?;
    ensure!(
        output.metadata()?.len() <= limit,
        "adapter exceeded its time or output limit"
    );
    Ok(output)
}
