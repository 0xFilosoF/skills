//! One ready set and one optimistic commit path. The host chooses both executables.

use {
    super::{
        LIMIT, Map, Reply, Store, Ticket,
        checker::{Binding, Checked},
        control::Control,
        read_json,
    },
    crate::{
        cli::Run,
        config::Names,
        execution::{isolation, process},
    },
    anyhow::{Context, Result, ensure},
    serde_json::{Value, json},
    std::{ffi::OsString, process::Command, sync::mpsc, thread, time::Duration},
};

#[derive(serde::Serialize)]
enum Response {
    Worker(Reply),
    Checker(Checked),
}

// Ignore revision counters when identical candidate bytes and feedback recur.
// Only the digest leaves Flow. The supervisor never receives findings or values.
fn defect(ticket: &Ticket, response: &Response) -> Result<String> {
    let packet = &ticket.packet;
    let inputs: Map<_> = packet["inputs"]
        .as_object()
        .context("missing inputs")?
        .iter()
        .map(|(key, item)| (key.clone(), &item["value"]))
        .collect();
    let basis: Map<_> = packet["basis"]
        .as_object()
        .context("missing basis")?
        .iter()
        .filter(|(key, _)| !key.starts_with("input:"))
        .map(|(key, item)| (key.clone(), item))
        .collect();
    super::state::digest(&(&ticket.task, inputs, basis, response))
}

struct Programs {
    control: Control,
    worker: Vec<OsString>,
    checker: Option<Binding>,
    timeout: Duration,
}

impl Programs {
    fn invoke(&self, ticket: &Ticket, attempt: u8) -> Result<Response> {
        let sandbox;
        let adapter = if ticket.check {
            let checker = self.checker.as_ref().context("v2 runs require --checker")?;
            if !ticket.sources.is_empty() {
                sandbox = checker.isolated(&ticket.sources)?;
                sandbox.command
            } else {
                checker.command()
            }
        } else if let Some(profile) = &ticket.profile {
            sandbox = isolation::prepare(
                &profile.driver.executable,
                &profile.driver.sha256,
                &ticket.sources,
            )?;
            sandbox.command
        } else {
            let mut adapter = Command::new(self.worker.first().context("missing worker command")?);
            adapter.args(&self.worker[1..]);
            adapter
        };
        let event = |name| self.control.event(ticket, attempt, name, "", None);
        event("request_start")?;
        if self.control.managed {
            // An operator may have spent minutes reviewing this request.
            let name = ticket.packet["flow"]
                .as_str()
                .context("missing managed flow")?;
            Store::new(name.into()).read(|state, view| {
                ensure!(
                    state.current(view, &ticket.task, &ticket.receipt)?,
                    "inputs changed while waiting for a grant"
                );
                Ok(())
            })?;
        }
        let mut heartbeat = self.control.heartbeat;
        let output = process::observed(adapter, &ticket.packet, self.timeout, LIMIT, |elapsed| {
            if elapsed.is_zero() {
                event("started")?;
            } else if elapsed >= heartbeat {
                event("heartbeat")?;
                heartbeat = elapsed + self.control.heartbeat;
            }
            Ok(())
        })?;
        if ticket.check {
            read_json(output).map(Response::Checker)
        } else {
            read_json(output).map(Response::Worker)
        }
    }
}

pub(super) fn run(args: Run) -> Result<Value> {
    let store = Store::new(args.name);
    let _dispatcher = store.dispatcher()?;
    let jobs = usize::from(args.jobs);
    let attempts = args.attempts;
    let selected = args.routing.selection();
    let control = Control::connect(selected.is_some())?;
    let checker = args
        .checker
        .map(|program| Binding::resolve(&program, args.checker_arg))
        .transpose()?;
    if let Some(selected) = &selected {
        let config = crate::agents::config::Host::load(&selected.config)?;
        let route = config
            .routes
            .get(&selected.route)
            .context("unknown host route")?;
        ensure!(
            control.managed || route.approval_tasks.is_empty(),
            "approval_required. This route needs the supervisor"
        );
        if let Some(path) = &route.checker {
            ensure!(
                checker.as_ref() == Some(&Binding::resolve(path, route.checker_args.clone())?),
                "checker does not match the reviewed host route"
            );
        }
        isolation::probe()?;
    }
    if selected.is_some() || checker.is_some() {
        store.write(|state, view| {
            ensure!(
                state.route.is_none() || state.route == selected,
                "resume using the original host config and route"
            );
            ensure!(
                !view.protected || selected.is_some(),
                "schema 3 workers require --config and --route"
            );
            ensure!(
                view.status.progress.is_none() || checker.is_some(),
                "v2 runs require --checker"
            );
            if let Some(binding) = &checker {
                state.bind(binding)?;
            }
            state.route = selected;
            state.view()?;
            Ok(())
        })?;
    } else {
        store.read(|state, view| {
            ensure!(
                !view.protected && state.route.is_none(),
                "isolated workers require --config and --route"
            );
            ensure!(view.status.progress.is_none(), "v2 runs require --checker");
            Ok(())
        })?;
    }
    let programs = Programs {
        control,
        worker: args.command,
        checker,
        timeout: Duration::from_secs(args.timeout.into()),
    };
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
                        .filter(|id| !args.checks_only || state.is_check(id))
                        .take(jobs - active.len())
                    {
                        ensure!(
                            counts.get(id).copied().unwrap_or_default() < attempts,
                            "attempt limit reached for {id}. Inspect the flow before resuming"
                        );
                        tickets.push(state.read(view, &store.name, id)?);
                    }
                    if active.is_empty() && tickets.is_empty() {
                        ensure!(
                            view.status.progress.as_ref().is_none_or(|p| p.held.is_empty()),
                            "flow held. Inspect flow status for the required decision or repair override"
                        );
                        ensure!(args.checks_only || view.status.snapshot.is_some(), "no ready tasks in incomplete flow");
                    }
                    Ok((tickets, view.status.snapshot.clone()))
                });
                match next {
                    Ok((tickets, snapshot)) => {
                        if active.is_empty() && tickets.is_empty() {
                            return Ok(json!({"snapshot": snapshot, "events":events}));
                        }
                        for ticket in tickets {
                            active.insert(ticket.task.clone());
                            *counts.entry(ticket.task.clone()).or_default() += 1;
                            let send = tx.clone();
                            let programs = &programs;
                            let attempt = counts[&ticket.task];
                            scope.spawn(move || {
                                let reply = programs.invoke(&ticket, attempt);
                                let _ = send.send((ticket, reply));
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
            let (ticket, reply) = loop {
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
            let key = &ticket.task;
            active.remove(key);
            let mut finding = None;
            let outcome = reply.and_then(|r| {
                if programs.control.managed
                    && matches!(
                        &r,
                        Response::Worker(Reply::Return(_)) | Response::Checker(_)
                    )
                {
                    finding = Some(defect(&ticket, &r)?);
                }
                store.write(|state, view| match r {
                    Response::Worker(reply) => state.submit(view, key, &ticket.receipt, reply),
                    Response::Checker(reply) => state.checked(view, &ticket, reply),
                })
            });
            let (event, code) = match &outcome {
                Ok(super::Outcome::Published { .. }) => ("committed", "published"),
                Ok(super::Outcome::Returned { .. }) => ("committed", "returned"),
                Ok(super::Outcome::Held { .. }) => ("committed", "held"),
                Ok(super::Outcome::Stale) => ("committed", "stale"),
                Err(e) if e.is::<process::Transient>() => ("failed", "transient"),
                Err(_) => ("failed", "contract"),
            };
            if code != "returned" {
                finding = None;
            }
            if let Err(error) =
                programs
                    .control
                    .event(&ticket, counts[key], event, code, finding.as_deref())
            {
                failure.get_or_insert(error);
            }
            match outcome {
                Ok(outcome) => {
                    events.push(json!({"task":key, "attempt":counts[key], "outcome":outcome}))
                }
                Err(e) => {
                    failure.get_or_insert_with(|| e.context(format!("task {key}")));
                }
            }
        }
    })
}
