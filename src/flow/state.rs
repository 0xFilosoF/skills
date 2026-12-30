//! Content-based invalidation and optimistic commits. No model or process runs here.

mod quality;

use {
    super::{
        Map, Plan, Receipt,
        checker::Checked,
        plan::{Material, Sources},
    },
    crate::{
        agents::{Profile, Selection},
        config::Names,
        hash, lock, sync,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    quality::{Blocked, Progress, Quality},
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Selection>,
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
    Blocked(Blocked),
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub(super) enum Outcome {
    Published { revision: u64 },
    Returned { revision: u64, owners: Names },
    Held { revision: u64, owners: Names },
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
    #[serde(flatten)]
    pub progress: Option<Progress>,
}

pub(super) struct View {
    pub status: Status,
    pub receipt: Option<Receipt>,
    ready: Map<Material>,
    skills: Map<Names>,
    pub profiles: Map<Profile>,
    pub protected: bool,
}

pub(super) struct Ticket {
    pub task: String,
    pub receipt: String,
    pub packet: Value,
    pub check: bool,
    pub profile: Option<Profile>,
    pub sources: Map<String>,
}

pub(super) fn digest(value: &impl Serialize) -> Result<String> {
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
            "drivers":view.profiles.iter().map(|(key,p)| (key,p.describe())).collect::<std::collections::BTreeMap<_,_>>(),
            "inputs":self.versions, "owners":owners, "uncovered":self.plan.uncovered(), "ready":view.status.ready,
        }))
    }

    pub fn new(raw: &str) -> Result<Self> {
        let plan = super::input::plan(raw)?;
        Ok(Self {
            quality: (plan.version == 2).then(|| Quality::new(hash::hash_bytes(raw.as_bytes()))),
            binding: String::new(),
            route: None,
            nonce: String::new(),
            clock: 1,
            versions: plan.inputs.keys().map(|k| (k.clone(), 1)).collect(),
            plan,
            results: Map::new(),
            feedback: Map::new(),
            drafts: Map::new(),
        })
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
        let policy = match &workspace {
            Workspace::Project { schema, rules, .. }
                if *schema == 3 || self.plan.version == 2 || self.route.is_some() =>
            {
                Some(crate::rules::fingerprint(rules.as_deref(), *schema)?)
            }
            _ => None,
        };
        ensure!(
            self.versions.keys().eq(self.plan.inputs.keys())
                && (self.plan.version == 2) == self.quality.is_some(),
            "invalid flow inputs"
        );
        let protected = matches!(&workspace, Workspace::Project { schema: 3, .. });
        let (profiles, knowledge_root) = if let Some(selected) = &self.route {
            super::route::resolve(
                &self.plan,
                &workspace,
                selected,
                self.quality.as_ref().map(|q| q.plan_digest.as_str()),
            )?
        } else {
            (Map::new(), None)
        };
        let mut status = Status {
            inputs: self.versions.clone(),
            progress: self.quality.as_ref().map(|_| Progress {
                pending_checks: self.plan.checks.keys().cloned().collect(),
                max_repairs: self.plan.max_repairs.unwrap_or(2),
                ..Progress::default()
            }),
            ..Status::default()
        };
        let mut ready = Map::new();
        let mut skills = Map::new();
        let mut sources = Sources::new(knowledge_root);
        for key in self.plan.order()? {
            let mut material = self
                .plan
                .prepare(key, &workspace, &mut sources)
                .with_context(|| format!("checking task {key}"))?;
            if let Some(profile) = profiles.get(key) {
                material
                    .basis
                    .insert("profile".into(), profile.digest.clone());
            }
            if let Some(policy) = &policy {
                material.basis.insert("policy".into(), policy.clone());
            }
            if let Some(selected) = material.data["skills"].as_object() {
                skills.insert(key.to_owned(), selected.keys().cloned().collect());
            } else if let Some(binding) = self.quality.as_ref().and_then(|q| q.checker.as_ref()) {
                material.basis.insert("checker".into(), binding.identity()?);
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
            if let (Some(q), Some(progress)) = (&self.quality, &mut status.progress)
                && self.plan.tasks.contains_key(key)
            {
                progress
                    .repairs
                    .insert(key.into(), q.count(key, &material.basis)?);
                if let Some(hold) = q.decision(key, &self.versions) {
                    progress.held.insert(key.into(), hold);
                    continue;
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
                    if let Some(check) = self.plan.checks.get(key) {
                        let evidence = self
                            .quality
                            .as_ref()
                            .and_then(|q| q.evidence.get(key))
                            .context("missing check evidence")?;
                        ensure!(
                            evidence.revision == output.revision
                                && evidence.passed(check)
                                && serde_json::to_value(evidence)? == output.value,
                            "invalid check evidence"
                        );
                        status
                            .progress
                            .as_mut()
                            .context("missing progress")?
                            .pending_checks
                            .remove(key);
                    }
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
        if let Some(q) = &self.quality {
            q.holds(self, &mut status, &mut ready)?;
        }
        let mut receipt = None;
        if status.done.len() == self.plan.tasks.len() + self.plan.checks.len() {
            let original = (&self.nonce, &self.plan, &self.versions, &self.results);
            let context = if let Some(q) = &self.quality {
                ensure!(
                    status
                        .progress
                        .as_ref()
                        .is_some_and(|p| p.held.is_empty() && p.pending_checks.is_empty()),
                    "unresolved flow holds"
                );
                let checker = q.checker.as_ref().context("missing checker binding")?;
                checker.confirm()?;
                digest(&(
                    "ryvz-flow-v2",
                    original,
                    &q.plan_digest,
                    checker,
                    &q.evidence,
                ))?
            } else {
                digest(&original)?
            };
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
            profiles,
            protected,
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
        let check = self.plan.checks.contains_key(key);
        let mut artifacts = Map::new();
        for id in self.plan.needs(key) {
            inputs.insert(id.clone(), self.get(view, id, false)?);
            if check && let Some(task) = self.plan.tasks.get(id) {
                for (path, content) in task.checked_files(&self.results[id].value)? {
                    artifacts.insert(path.into(), content);
                }
            }
        }
        if check {
            packet["digest"] = json!(digest(&(&inputs, &artifacts))?);
            packet["artifacts"] = json!(artifacts);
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
        let mut sources = Map::new();
        if check && self.route.is_some() {
            for path in &self.plan.checks[key].watch {
                sources.insert(
                    path.clone(),
                    material.basis[&format!("file:{path}")].clone(),
                );
            }
        }
        if view.profiles.contains_key(key) {
            for path in &self.plan.tasks[key].paths {
                if let Some(digest) = material.basis.get(&format!("file:{path}")) {
                    sources.insert(path.clone(), digest.clone());
                }
            }
        }
        Ok(Ticket {
            sources,
            profile: view.profiles.get(key).cloned(),
            task: key.into(),
            receipt,
            packet,
            check,
        })
    }

    pub fn is_check(&self, key: &str) -> bool {
        self.plan.checks.contains_key(key)
    }

    pub(super) fn current(&self, view: &View, key: &str, receipt: &str) -> Result<bool> {
        Ok(view
            .ready
            .get(key)
            .map(|m| self.receipt(key, m))
            .transpose()?
            .as_deref()
            == Some(receipt))
    }

    fn stale(&mut self, key: &str) -> Outcome {
        if let Some(q) = &mut self.quality {
            q.stale(key);
        }
        Outcome::Stale
    }

    /// Only the dispatcher can supply a typed checker response. Use its original
    /// ticket and recompute currency under the same writer lock as worker replies.
    pub fn checked(&mut self, view: &View, ticket: &Ticket, reply: Checked) -> Result<Outcome> {
        let key = &ticket.task;
        if !self.current(view, key, &ticket.receipt)? {
            return Ok(self.stale(key));
        }
        let revision = self.tick()?;
        let basis = &view.ready[key].basis;
        let (evidence, reasons) =
            reply.record(&self.plan.checks[key], key, basis, &ticket.packet, revision)?;
        let q = self.quality.as_mut().context("missing checker contract")?;
        q.checker
            .as_ref()
            .context("missing checker binding")?
            .confirm()?;
        if reasons.is_empty() {
            self.results.insert(
                key.clone(),
                Output {
                    revision,
                    basis: basis.clone(),
                    value: serde_json::to_value(&evidence)?,
                },
            );
        }
        q.evidence.insert(key.clone(), evidence);
        if reasons.is_empty() {
            Ok(Outcome::Published { revision })
        } else {
            self.correct(view, key, revision, reasons)
        }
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
        ensure!(
            !self.is_check(key),
            "check nodes require the trusted checker"
        );
        let task = self.plan.tasks.get(key).context("unknown task")?;
        ensure!(
            self.quality.is_some() || !matches!(reply, Reply::Blocked(_)),
            "blocked requires a version 2 flow"
        );
        ensure!(
            receipt
                .strip_prefix(&format!("{}/{key}/", self.nonce))
                .is_some_and(lock::checksum),
            "receipt does not belong to this flow and task"
        );
        if !self.current(view, key, receipt)? {
            // Never replace a winner or feed a losing writer's draft to another task.
            self.drafts.insert(key.into(), reply);
            return Ok(self.stale(key));
        }
        match reply {
            Reply::Value(value) => {
                task.checked_files(&value)?;
                let revision = self.tick()?;
                let basis = view.ready[key].basis.clone();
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
                let revision = self.tick()?;
                self.correct(view, key, revision, reasons)
            }
            Reply::Blocked(request) => self.block(key, request),
        }
    }
}
