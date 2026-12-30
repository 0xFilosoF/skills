//! Content-based invalidation and optimistic commits. No model or process runs here.

use {
    super::{
        Map, Plan, Receipt,
        plan::{Material, Sources},
    },
    crate::{config::Names, hash, lock, sync, workspace::Workspace},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
    pub binding: String,
    pub nonce: String,
    clock: u64,
    plan: Plan,
    versions: Map<u64>,
    results: Map<Output>,
    feedback: Map<Feedback>,
    drafts: Map<Reply>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    revision: u64,
    value: Value,
    basis: Map<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Feedback {
    from: String,
    revision: u64,
    message: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
pub(super) enum Reply {
    Value(Value),
    Return(Map<String>),
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub(super) enum Outcome {
    Published { revision: u64 },
    Returned { revision: u64, owners: Names },
    Stale,
}

#[derive(Default, Serialize)]
pub(super) struct Status {
    pub inputs: Map<u64>,
    pub ready: Names,
    waiting: Map<Names>,
    done: Map<u64>,
    reopened: Map<Names>,
    pub snapshot: Option<String>,
}

pub(super) struct View {
    pub status: Status,
    pub receipt: Option<Receipt>,
    ready: Map<Material>,
    skills: Map<Names>,
}

pub(super) struct Ticket {
    pub task: String,
    pub receipt: String,
    pub packet: Value,
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(hash::hash_bytes(&serde_json::to_vec(value)?))
}

impl State {
    pub fn validate(&self) -> Result<Value> {
        let view = self.view()?;
        let mut graph = Map::new();
        let mut owners = Map::new();
        for (key, task) in &self.plan.tasks {
            for path in task.artifacts.values() {
                owners.insert(path.clone(), key);
            }
            graph.insert(
                key.clone(),
                json!({
                    "kind":"task", "needs":task.needs, "role":task.role,
                    "skills":view.skills[key], "artifacts":task.artifacts,
                }),
            );
        }
        for (key, check) in &self.plan.checks {
            graph.insert(
                key.clone(),
                json!({
                    "kind":"check", "needs":check.needs, "cases":check.cases, "watch":check.watch,
                }),
            );
        }
        Ok(json!({
            "version":self.plan.version, "final":self.plan.review, "graph":graph,
            "inputs":self.versions, "owners":owners, "uncovered":[], "ready":view.status.ready,
        }))
    }

    pub fn new(plan: Plan) -> Self {
        Self {
            binding: String::new(),
            nonce: String::new(),
            clock: 1,
            versions: plan.inputs.keys().map(|k| (k.clone(), 1)).collect(),
            plan,
            results: Map::new(),
            feedback: Map::new(),
            drafts: Map::new(),
        }
    }

    fn tick(&mut self) -> Result<u64> {
        self.clock = self
            .clock
            .checked_add(1)
            .context("flow revision overflow")?;
        Ok(self.clock)
    }

    /// Build the same view for discovery, submission, dispatch and acceptance.
    /// A result can only be current after its entire dependency chain is current.
    pub fn view(&self) -> Result<View> {
        sync::check_idle()?;
        let workspace = Workspace::load(false)?;
        workspace.lock()?;
        ensure!(
            self.versions.keys().eq(self.plan.inputs.keys()),
            "invalid flow inputs"
        );
        let mut status = Status {
            inputs: self.versions.clone(),
            ..Status::default()
        };
        let mut ready = Map::new();
        let mut skills = Map::new();
        let mut sources = Sources::default();
        for key in self.plan.order()? {
            let mut material = self
                .plan
                .prepare(key, &workspace, &mut sources)
                .with_context(|| format!("checking task {key}"))?;
            if let Some(selected) = material.data["skills"].as_object() {
                skills.insert(key.to_owned(), selected.keys().cloned().collect());
            }
            let mut missing = Names::new();
            for id in self.plan.needs(key) {
                if let Some(version) = self.versions.get(id).or_else(|| status.done.get(id)) {
                    material
                        .basis
                        .insert(format!("input:{id}"), version.to_string());
                } else {
                    missing.insert(id.clone());
                }
            }
            if let Some(output) = self.results.get(key) {
                let mut reasons = Names::new();
                if let Some(feedback) = self.feedback.get(key) {
                    reasons.insert(format!("return:{}", feedback.from));
                }
                for name in output.basis.keys().chain(material.basis.keys()) {
                    if output.basis.get(name) != material.basis.get(name) {
                        reasons.insert(name.clone());
                    }
                }
                if reasons.is_empty() && missing.is_empty() {
                    status.done.insert(key.to_owned(), output.revision);
                    continue;
                }
                status.reopened.insert(key.to_owned(), reasons);
            }
            if missing.is_empty() {
                status.ready.insert(key.to_owned());
                ready.insert(key.to_owned(), material);
            } else {
                status.waiting.insert(key.to_owned(), missing);
            }
        }
        let mut receipt = None;
        if status.done.len() == self.plan.tasks.len() + self.plan.checks.len() {
            let context = digest(&(&self.nonce, &self.plan, &self.versions, &self.results))?;
            let files = self
                .files()?
                .into_iter()
                .map(|(path, content)| (path.to_owned(), hash::hash_bytes(content.as_bytes())))
                .collect();
            let accepted = Receipt::new(context, files)?;
            status.snapshot = Some(accepted.snapshot.clone());
            receipt = Some(accepted);
        }
        sources.confirm(&workspace)?;
        Ok(View {
            status,
            ready,
            receipt,
            skills,
        })
    }

    pub fn files(&self) -> Result<Vec<(&str, &str)>> {
        let mut files = Vec::new();
        for (id, task) in &self.plan.tasks {
            let output = self.results.get(id).context("incomplete flow")?;
            files.extend(task.checked_files(&output.value)?);
        }
        Ok(files)
    }

    pub fn get(&self, view: &View, key: &str, draft: bool) -> Result<Value> {
        if draft {
            let reply = self.drafts.get(key).context("no rejected draft")?;
            return Ok(json!({"status":"stale", "reply":reply}));
        }
        if let Some(value) = self.plan.inputs.get(key) {
            return Ok(json!({"revision":self.versions[key],"value":value}));
        }
        ensure!(
            view.status.done.contains_key(key),
            "no current result for {key}"
        );
        let entry = &self.results[key];
        Ok(json!({"revision":entry.revision,"value":entry.value}))
    }

    fn receipt(&self, key: &str, material: &Material) -> Result<String> {
        let prior = self.results.get(key).map(|r| r.revision);
        let token = digest(&(&material.basis, prior, self.feedback.get(key)))?;
        Ok(format!("{}/{key}/{token}", self.nonce))
    }

    pub fn read(&self, view: &View, name: &str, key: &str) -> Result<Ticket> {
        let material = view
            .ready
            .get(key)
            .with_context(|| format!("task {key} is not ready"))?;
        let receipt = self.receipt(key, material)?;
        let mut packet = material.data.clone();
        let mut inputs = Map::new();
        for id in &self.plan.tasks[key].needs {
            inputs.insert(id.clone(), self.get(view, id, false)?);
        }
        packet["flow"] = json!(name);
        packet["task"] = json!(key);
        packet["receipt"] = json!(receipt);
        packet["basis"] = json!(material.basis);
        packet["inputs"] = json!(inputs);
        if let Some(feedback) = self.feedback.get(key)
            && let Some(previous) = self.results.get(key)
            && previous.basis == material.basis
        {
            packet["feedback"] = json!(feedback);
            packet["previous"] = previous.value.clone();
        }
        Ok(Ticket {
            task: key.into(),
            receipt,
            packet,
        })
    }

    pub fn set(&mut self, key: &str, revision: u64, value: Value) -> Result<u64> {
        ensure!(
            *self.versions.get(key).context("unknown flow input")? == revision,
            "stale input revision for {key}. Read the current input before retrying"
        );
        if self.plan.inputs[key] == value {
            return Ok(revision);
        }
        let version = self.tick()?;
        self.versions.insert(key.into(), version);
        self.plan.inputs.insert(key.into(), value);
        Ok(version)
    }

    pub fn submit(
        &mut self,
        view: &View,
        key: &str,
        receipt: &str,
        reply: Reply,
    ) -> Result<Outcome> {
        let task = self.plan.tasks.get(key).context("unknown task")?;
        ensure!(
            receipt
                .strip_prefix(&format!("{}/{key}/", self.nonce))
                .is_some_and(lock::checksum),
            "receipt does not belong to this flow and task"
        );
        let current = view.ready.get(key);
        if current
            .map(|m| self.receipt(key, m))
            .transpose()?
            .as_deref()
            != Some(receipt)
        {
            // Never replace a winner or feed a losing writer's draft to another task.
            self.drafts.insert(key.into(), reply);
            return Ok(Outcome::Stale);
        }
        match reply {
            Reply::Value(value) => {
                task.checked_files(&value)?;
                let revision = self.tick()?;
                let basis = current.context("missing material")?.basis.clone();
                self.results.insert(
                    key.into(),
                    Output {
                        revision,
                        value,
                        basis,
                    },
                );
                self.feedback.remove(key);
                Ok(Outcome::Published { revision })
            }
            Reply::Return(reasons) => {
                ensure!(!reasons.is_empty(), "specify at least one correction");
                for (id, reason) in &reasons {
                    ensure!(
                        task.needs.contains(id) && view.status.done.contains_key(id),
                        "can only return a direct upstream task: {id}"
                    );
                    ensure!(!reason.trim().is_empty(), "missing feedback for {id}");
                }
                let revision = self.tick()?;
                let owners = reasons.keys().cloned().collect();
                for (id, message) in reasons {
                    self.feedback.insert(
                        id,
                        Feedback {
                            from: key.into(),
                            revision,
                            message,
                        },
                    );
                }
                Ok(Outcome::Returned { revision, owners })
            }
        }
    }
}
