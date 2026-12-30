//! Local, resumable handoffs between independent processes in one locked project.

mod checker;
mod control;
mod input;
mod plan;
mod receipt;
mod route;
mod runner;
mod state;
mod store;

use {
    crate::{
        cli::{Flow, write_line},
        rules::files,
    },
    anyhow::{Context, Result, ensure},
    input::read_json,
    plan::Plan,
    receipt::Receipt,
    serde::Serialize,
    serde_json::{Value, json},
    state::{Outcome, Reply, State, Status, Ticket, View},
    std::{collections::BTreeMap, io},
    store::Store,
};

type Map<T> = BTreeMap<String, T>;
const LIMIT: u64 = 128 * 1024;

fn print(data: impl Serialize) -> Result<()> {
    write_line(serde_json::to_string(&data)?)?;
    Ok(())
}

fn plan_file(file: &str) -> Result<String> {
    let raw = files::text(file)?;
    ensure!(raw.len() <= 256 * 1024, "plan exceeds 256 KiB");
    Ok(raw)
}

fn example(export: Option<&std::path::Path>, v1: bool) -> Result<()> {
    let (plan, worker) = if v1 {
        (
            include_str!("../../examples/flow/faq.toml"),
            include_str!("../../examples/flow/faq.mjs"),
        )
    } else {
        (
            include_str!("../../examples/flow/checked/faq.toml"),
            include_str!("../../examples/flow/checked/work.mjs"),
        )
    };
    let Some(dir) = export else {
        return Ok(crate::cli::write_stdout(plan)?);
    };
    let mut files = vec![("faq.toml", plan), ("work.mjs", worker)];
    if !v1 {
        files.push((
            "qa/refunds.mjs",
            include_str!("../../examples/flow/checked/qa/refunds.mjs"),
        ));
    }
    receipt::export(dir, files)
}

pub(crate) fn run(command: Flow) -> Result<()> {
    match command {
        Flow::Example { export, v1 } => example(export.as_deref(), v1),
        Flow::Validate { plan, routing } => {
            let raw = plan_file(&plan)?;
            let mut state = State::new(&raw)?;
            state.route = routing.selection();
            let mut report = state.validate()?;
            report["plan_digest"] = json!(crate::hash::hash_bytes(raw.as_bytes()));
            print(report)
        }
        Flow::Start {
            name,
            plan,
            routing,
        } => {
            let mut state = State::new(&plan_file(&plan)?)?;
            state.route = routing.selection();
            print(Store::new(name).start(state)?)
        }
        Flow::Report { name } => print(Store::new(name).read(State::report)?),
        Flow::Retry {
            name,
            task,
            revision,
            reason,
        } => {
            files::scan(&reason)?;
            print(Store::new(name).write(|state, view| state.retry(view, &task, revision, reason))?)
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
            require_plan,
        } => {
            let accepted = Store::new(name).read(|state, view| {
                if let Some(file) = require_plan {
                    state.require_plan(&plan_file(&file)?)?;
                }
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
            let outcome = Store::new(name).write(|state, view| {
                ensure!(
                    state.route.is_none(),
                    "configured flows require a verified dispatcher"
                );
                state.submit(view, &task, &receipt, reply)
            })?;
            print(&outcome)?;
            ensure!(
                !matches!(outcome, Outcome::Stale),
                "stale submission. Draft retained, read current inputs before retrying"
            );
            Ok(())
        }
        Flow::Run(args) => print(runner::run(args)?),
    }
}

#[cfg(all(feature = "orchestrator", target_os = "linux"))]
pub(crate) fn checker_identity(program: &std::path::Path, args: Vec<String>) -> Result<String> {
    checker::Binding::resolve(program, args)?.identity()
}
