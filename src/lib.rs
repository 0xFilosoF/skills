//! ryvz manages one shared project skill tree and a reproducible lock.
//!
//! [run] is the command-line entry point. Use [command] to inspect the Clap
//! interface without opening a project or resolving any sources.
#![warn(missing_docs)]

mod agents;
mod cli;
mod config;
mod context;
mod execution;
mod flow;
mod hash;
mod hooks;
mod init;
mod lock;
#[cfg(all(feature = "orchestrator", target_os = "linux"))]
mod orchestrator;
mod profile;
mod project;
mod prompt;
mod rules;
mod runtime;
mod source;
mod sync;
mod upstream;
mod workspace;

pub use cli::{command, run};
