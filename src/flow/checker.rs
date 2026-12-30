//! Host-selected checker identity, strict replies and evidence safe to share with reviewers.

use {
    super::{Map, Plan, plan::Check, state::digest},
    crate::{hash, prompt},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    std::{
        env,
        path::{Path, PathBuf},
        process::Command,
    },
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Binding {
    executable: PathBuf,
    checksum: String,
    args: Vec<String>,
}

impl Binding {
    pub fn resolve(program: &Path, args: Vec<String>) -> Result<Self> {
        let path = if program.components().count() > 1 {
            program.to_owned()
        } else {
            env::split_paths(&env::var_os("PATH").unwrap_or_default())
                .map(|dir| {
                    let file = dir.join(program);
                    #[cfg(windows)]
                    if file.extension().is_none() {
                        return file.with_extension("exe");
                    }
                    file
                })
                .find(|file| file.is_file())
                .context("checker executable not found")?
        };
        let executable = path.canonicalize().context("cannot resolve checker")?;
        ensure!(
            executable.is_file(),
            "expected a regular checker executable"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                executable.metadata()?.permissions().mode() & 0o111 != 0,
                "checker is not executable"
            );
        }
        let checksum = hash::file(&executable)?;
        Ok(Self {
            executable,
            checksum,
            args,
        })
    }

    /// Interpreter flags and inline code cannot stand in for a tracked project test.
    /// Hosts must declare imported helpers and dependencies in watch as well.
    pub fn validate(&self, plan: &Plan) -> Result<()> {
        let stem = self
            .executable
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let interpreter = matches!(
            stem.as_str(),
            "node"
                | "nodejs"
                | "bun"
                | "deno"
                | "sh"
                | "bash"
                | "dash"
                | "zsh"
                | "ruby"
                | "perl"
                | "php"
                | "pwsh"
        ) || stem.starts_with("python")
            || stem.starts_with("pypy");
        if interpreter {
            let script = self
                .args
                .first()
                .filter(|s| !s.starts_with('-'))
                .context("use a watched project script as the first --checker-arg")?;
            let script = Path::new(script);
            let root = env::current_dir()?;
            let rel = script.strip_prefix(&root).unwrap_or(script);
            let name = rel
                .strip_prefix(".")
                .unwrap_or(rel)
                .to_str()
                .context("invalid checker script")?;
            #[cfg(windows)]
            let name = &name.replace('\\', "/");
            for (id, check) in &plan.checks {
                ensure!(
                    check.watch.contains(name),
                    "include the checker script in watch for {id}"
                );
            }
            prompt::project_file(name)?;
        }
        Ok(())
    }

    pub fn confirm(&self) -> Result<()> {
        ensure!(
            hash::file(&self.executable).context("cannot recheck checker executable")?
                == self.checksum,
            "checker executable changed. Start a new flow"
        );
        Ok(())
    }

    pub fn isolated(&self, files: &Map<String>) -> Result<crate::execution::isolation::Sandbox> {
        let mut stage =
            crate::execution::isolation::prepare(&self.executable, &self.checksum, files)?;
        stage.command.args(&self.args);
        Ok(stage)
    }

    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.executable);
        command.args(&self.args);
        command
    }

    pub fn identity(&self) -> Result<String> {
        digest(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Verdict {
    Pass,
    Fail,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    status: Verdict,
    reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Checked {
    cases: Map<Case>,
}

/// This record contains no command line, candidate text or private diagnostics.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Evidence {
    pub revision: u64,
    pub check: String,
    pub digest: String,
    pub inputs: Map<u64>,
    pub artifacts: Map<String>,
    pub watch: Map<String>,
    pub checker: String,
    cases: Map<Verdict>,
}

impl Evidence {
    pub fn passed(&self, contract: &Check) -> bool {
        self.cases.keys().eq(contract.cases.keys())
            && self.cases.values().all(|v| *v == Verdict::Pass)
    }
}

impl Checked {
    pub fn record(
        self,
        contract: &Check,
        key: &str,
        basis: &Map<String>,
        packet: &serde_json::Value,
        revision: u64,
    ) -> Result<(Evidence, Map<String>)> {
        ensure!(
            self.cases.keys().eq(contract.cases.keys()),
            "checker must return exactly the declared case IDs"
        );
        let mut findings = Map::<Vec<String>>::new();
        let mut cases = Map::new();
        for (case, outcome) in self.cases {
            if outcome.status == Verdict::Fail {
                let reason = outcome
                    .reason
                    .filter(|s| !s.trim().is_empty())
                    .context("each failed case requires a reason")?;
                findings
                    .entry(contract.cases[&case].clone())
                    .or_default()
                    .push(format!("{case}: {reason}"));
            }
            cases.insert(case, outcome.status);
        }
        let mut inputs = Map::new();
        for id in &contract.needs {
            inputs.insert(id.clone(), basis[&format!("input:{id}")].parse()?);
        }
        let artifacts = packet["artifacts"]
            .as_object()
            .context("missing check candidates")?
            .iter()
            .map(|(path, text)| {
                Ok((
                    path.clone(),
                    hash::hash_bytes(text.as_str().context("missing text")?.as_bytes()),
                ))
            })
            .collect::<Result<_>>()?;
        let watch = contract
            .watch
            .iter()
            .map(|file| (file.clone(), basis[&format!("file:{file}")].clone()))
            .collect();
        let evidence = Evidence {
            revision,
            check: key.to_owned(),
            cases,
            inputs,
            artifacts,
            watch,
            digest: packet["digest"]
                .as_str()
                .context("missing check digest")?
                .to_owned(),
            checker: basis["checker"].clone(),
        };
        Ok((
            evidence,
            findings
                .into_iter()
                .map(|(owner, reasons)| (owner, reasons.join("\n")))
                .collect(),
        ))
    }
}
