//! Run one explicitly supplied program per ready task. No commands come from plans or replies.

use {
    super::{LIMIT, Map, Reply, Store, Ticket, read_json},
    crate::config::Names,
    anyhow::{Context, Result, bail, ensure},
    serde_json::{Value, json},
    std::{
        ffi::OsString,
        io::Seek,
        process::Command,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    },
};

fn invoke(command: &[OsString], ticket: &Ticket, timeout: Duration) -> Result<Reply> {
    // Independent anonymous files avoid pipe deadlocks and keep task data out of argv.
    let mut input = tempfile::tempfile()?;
    serde_json::to_writer(&mut input, &ticket.packet)?;
    input.rewind()?;
    let mut output = tempfile::tempfile()?;
    let mut adapter = Command::new(&command[0]);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        adapter.process_group(0);
    }
    let mut child = adapter
        .args(&command[1..])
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
        if start.elapsed() >= timeout || output.metadata()?.len() > LIMIT {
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
    read_json(output)
}

pub(super) fn run(
    store: &Store,
    jobs: usize,
    attempts: u8,
    timeout: Duration,
    command: &[OsString],
) -> Result<Value> {
    let _dispatcher = store.dispatcher()?;
    let mut active = Names::new();
    let mut counts = Map::<u8>::new();
    let mut events = Vec::new();
    let mut failure = None;
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        'dispatch: loop {
            let before = store.stamp();
            if failure.is_none() {
                let next = store.read(|state, view| {
                    let mut tickets = Vec::new();
                    for id in view
                        .status
                        .ready
                        .difference(&active)
                        .take(jobs - active.len())
                    {
                        ensure!(
                            counts.get(id).copied().unwrap_or_default() < attempts,
                            "attempt limit reached for {id}. Inspect the flow before resuming"
                        );
                        tickets.push(state.read(view, &store.name, id)?);
                    }
                    Ok((tickets, view.status.snapshot.clone()))
                });
                match next {
                    Ok((tickets, snapshot)) => {
                        if active.is_empty() && tickets.is_empty() {
                            ensure!(snapshot.is_some(), "no ready tasks in incomplete flow");
                            return Ok(json!({"snapshot": snapshot, "events":events}));
                        }
                        for ticket in tickets {
                            active.insert(ticket.task.clone());
                            *counts.entry(ticket.task.clone()).or_default() += 1;
                            let send = tx.clone();
                            scope.spawn(move || {
                                let reply = invoke(command, &ticket, timeout);
                                let _ = send.send((ticket.task, ticket.receipt, reply));
                            });
                        }
                    }
                    Err(err) => failure = Some(err),
                }
            }
            // Stop dispatching after an error, but retain valid work already in progress.
            if active.is_empty() {
                return Err(failure.context("missing flow error")?);
            }
            // A writer can amend a contract while every active author is still
            // working. Use spare capacity for newly unblocked work immediately.
            let (key, receipt, reply) = loop {
                if active.len() == jobs || failure.is_some() {
                    break rx.recv()?;
                }
                match rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(result) => break result,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if store.stamp() != before {
                            continue 'dispatch;
                        }
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            active.remove(&key);
            let outcome = reply
                .and_then(|r| store.write(|state, view| state.submit(view, &key, &receipt, r)));
            match outcome {
                Ok(outcome) => {
                    events.push(json!({"task":key, "attempt":counts[&key], "outcome":outcome}))
                }
                Err(e) => {
                    failure.get_or_insert_with(|| e.context(format!("task {key}")));
                }
            }
        }
    })
}
