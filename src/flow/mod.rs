//! Local, resumable handoffs between independent processes in one locked project.

mod input;
mod plan;
mod receipt;
mod runner;
mod state;
mod store;

use {
    crate::{
        cli::{Flow, write_line},
        prompt, source,
    },
    anyhow::{Context, Result, ensure},
    input::read_json,
    plan::Plan,
    receipt::Receipt,
    serde::Serialize,
    serde_json::{Value, json},
    state::{Outcome, Reply, State, Status, Ticket, View},
    std::{collections::BTreeMap, io, time::Duration},
    store::Store,
};

type Map<T> = BTreeMap<String, T>;
const LIMIT: u64 = 128 * 1024;

fn print(data: impl Serialize) -> Result<()> {
    write_line(serde_json::to_string(&data)?)?;
    Ok(())
}

fn plan_file(file: &str) -> Result<String> {
    let raw = source::text(&prompt::project_file(file)?)?;
    ensure!(raw.len() <= 256 * 1024, "plan exceeds 256 KiB");
    Ok(raw)
}

pub(crate) fn run(command: Flow) -> Result<()> {
    match command {
        Flow::Example => Ok(crate::cli::write_stdout(include_str!(
            "../../examples/flow/faq.toml"
        ))?),
        Flow::Validate { plan } => {
            let raw = plan_file(&plan)?;
            let mut report = State::new(input::plan(&raw)?).validate()?;
            report["plan_digest"] = json!(crate::hash::hash_bytes(raw.as_bytes()));
            print(report)
        }
        Flow::Start { name, plan } => {
            let plan = input::plan(&plan_file(&plan)?)?;
            ensure!(
                plan.version == 1,
                "version 2 is available for validation only"
            );
            print(Store::new(name).start(plan)?)
        }
        Flow::Status { name } => {
            let status =
                Store::new(name).read(|_, view| Ok(serde_json::to_value(&view.status)?))?;
            print(status)
        }
        Flow::Check {
            name,
            expect,
            export,
        } => {
            let accepted = Store::new(name).read(|state, view| {
                let accepted = view
                    .receipt
                    .as_ref()
                    .context("flow incomplete. Inspect flow status for pending work")?;
                ensure!(
                    expect.is_none_or(|id| id == accepted.snapshot),
                    "acceptance snapshot changed"
                );
                if let Some(out) = export {
                    receipt::export(&out, state.files()?)?;
                }
                Ok(accepted.clone())
            })?;
            print(accepted)
        }
        Flow::Verify { expect } => {
            let accepted: Receipt = read_json(io::stdin().lock())?;
            let count = accepted.verify(&expect)?;
            print(json!({"snapshot":expect,"verified":count}))
        }
        Flow::Read { name, task } => {
            let store = Store::new(name);
            print(store.read(|state, view| Ok(state.read(view, &store.name, &task)?.packet))?)
        }
        Flow::Get {
            name,
            key,
            draft,
            expect,
        } => print(Store::new(name).read(|state, view| {
            if let Some(expected) = &expect {
                ensure!(
                    view.status.snapshot.as_ref() == Some(expected),
                    "acceptance snapshot changed or incomplete"
                );
            }
            state.get(view, &key, draft)
        })?),
        Flow::Set {
            name,
            key,
            revision,
        } => {
            let value: Value = read_json(io::stdin().lock())?;
            let version = Store::new(name).write(|state, _| state.set(&key, revision, value))?;
            print(json!({"revision":version}))
        }
        Flow::Submit {
            name,
            task,
            receipt,
        } => {
            let reply = read_json(io::stdin().lock())?;
            let outcome =
                Store::new(name).write(|state, view| state.submit(view, &task, &receipt, reply))?;
            print(&outcome)?;
            ensure!(
                !matches!(outcome, Outcome::Stale),
                "stale submission. Draft retained, read current inputs before retrying"
            );
            Ok(())
        }
        Flow::Run {
            name,
            jobs,
            attempts,
            timeout,
            command,
        } => print(runner::run(
            &Store::new(name),
            usize::from(jobs),
            attempts,
            Duration::from_secs(timeout.into()),
            &command,
        )?),
    }
}
