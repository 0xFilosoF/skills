//! Durable v2 decisions and repair groups. A hold never publishes a partial return.

use {
    super::{Feedback, Map, Material, Names, Outcome, State, Status, View, digest},
    crate::flow::checker::{Binding, Evidence},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::flow) struct Blocked {
    input: String,
    reason: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    revision: u64,
    input_revision: u64,
    request: Blocked,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Repairs {
    basis: String,
    used: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    revision: u64,
    receipt: String,
    reasons: Map<String>,
    exhausted: Names,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Override {
    count: u64,
    revision: u64,
    hold: u64,
    reason: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Quality {
    pub plan_digest: String,
    pub checker: Option<Binding>,
    pub evidence: Map<Evidence>,
    decisions: Map<Decision>,
    groups: Map<Group>,
    repairs: Map<Repairs>,
    stale: Map<u64>,
    returns: Map<Map<u64>>,
    overrides: Map<Override>,
}

#[derive(Default, Serialize)]
pub(in crate::flow) struct Progress {
    pub held: Map<Hold>,
    pub pending_checks: Names,
    pub repairs: Map<u64>,
    pub max_repairs: u8,
}

#[derive(Serialize)]
pub(in crate::flow) struct Hold {
    code: &'static str,
    revision: u64,
    from: String,
    next: String,
}

impl Quality {
    pub fn new(plan_digest: String) -> Self {
        Self {
            plan_digest,
            ..Self::default()
        }
    }

    pub fn stale(&mut self, key: &str) {
        *self.stale.entry(key.into()).or_default() += 1;
    }

    pub fn count(&self, key: &str, basis: &Map<String>) -> Result<u64> {
        let Some(record) = self.repairs.get(key) else {
            return Ok(0);
        };
        Ok(if record.basis == digest(basis)? {
            record.used
        } else {
            0
        })
    }

    pub fn decision(&self, key: &str, inputs: &Map<u64>) -> Option<Hold> {
        let decision = self.decisions.get(key)?;
        let input = &decision.request.input;
        let version = decision.input_revision;
        (inputs.get(input) == Some(&version)).then(|| Hold {
            code: "decision_required",
            revision: decision.revision,
            from: input.clone(),
            next: format!("flow set <name> {input} --revision {version}"),
        })
    }

    /// Ignore superseded findings. Freeze overlapping returns until this group
    /// is released, so concurrent checks cannot charge a second correction.
    pub fn holds(
        &self,
        state: &State,
        status: &mut Status,
        ready: &mut Map<Material>,
    ) -> Result<()> {
        let progress = status.progress.as_mut().context("missing check progress")?;
        for (from, group) in &self.groups {
            let Some(material) = ready.get(from) else {
                continue;
            };
            if state.receipt(from, material)? != group.receipt {
                continue;
            }
            for target in group.reasons.keys() {
                let (code, next) = if group.exhausted.contains(target) {
                    (
                        "repair_limit",
                        format!(
                            "flow retry <name> {target} --revision {} --reason TEXT",
                            group.revision
                        ),
                    )
                } else {
                    (
                        "waiting_group",
                        "Resolve the other repair limits in this group".into(),
                    )
                };
                progress.held.insert(
                    target.clone(),
                    Hold {
                        code,
                        revision: group.revision,
                        from: from.clone(),
                        next,
                    },
                );
            }
        }
        let held: Names = progress.held.keys().cloned().collect();
        status.ready.retain(|key| {
            let missing: Names = state.plan.needs(key).intersection(&held).cloned().collect();
            if missing.is_empty() {
                return true;
            }
            status.waiting.insert(key.clone(), missing);
            ready.remove(key);
            false
        });
        Ok(())
    }
}

impl State {
    pub fn require_plan(&self, raw: &str) -> Result<()> {
        let q = self
            .quality
            .as_ref()
            .context("--require-plan requires a version 2 flow")?;
        ensure!(
            q.plan_digest == crate::hash::hash_bytes(raw.as_bytes()),
            "reviewed plan changed. Start a new flow"
        );
        Ok(())
    }

    pub fn bind(&mut self, binding: &Binding) -> Result<()> {
        let q = self
            .quality
            .as_mut()
            .context("--checker requires a version 2 flow")?;
        if let Some(prior) = &q.checker {
            ensure!(
                prior == binding,
                "checker binding changed. Start a new flow"
            );
        } else {
            binding.validate(&self.plan)?;
            q.checker = Some(binding.clone());
        }
        Ok(())
    }

    pub(super) fn block(&mut self, key: &str, request: Blocked) -> Result<Outcome> {
        ensure!(
            !request.reason.trim().is_empty() && self.plan.needs(key).contains(&request.input),
            "blocked requires a direct input and a reason"
        );
        let input_revision = *self
            .versions
            .get(&request.input)
            .context("blocked requires a direct input")?;
        let revision = self.tick()?;
        let q = self
            .quality
            .as_mut()
            .context("blocked requires a version 2 flow")?;
        q.decisions.insert(
            key.into(),
            Decision {
                revision,
                input_revision,
                request,
            },
        );
        Ok(Outcome::Held {
            revision,
            owners: Names::from([key.to_owned()]),
        })
    }

    pub(super) fn correct(
        &mut self,
        view: &View,
        from: &str,
        revision: u64,
        reasons: Map<String>,
    ) -> Result<Outcome> {
        ensure!(!reasons.is_empty(), "specify at least one correction");
        for (id, reason) in &reasons {
            ensure!(
                self.plan.needs(from).contains(id)
                    && self.plan.tasks.contains_key(id)
                    && view.status.done.contains_key(id),
                "can only return a direct upstream task: {id}"
            );
            ensure!(!reason.trim().is_empty(), "missing feedback for {id}");
        }
        if self.quality.is_some() {
            // A current finding supersedes the last pass. Reverting a watched
            // file must not revive that pass alongside newer failing evidence.
            self.results.remove(from);
            let progress = view
                .status
                .progress
                .as_ref()
                .context("missing check progress")?;
            let exhausted: Names = reasons
                .keys()
                .filter(|id| progress.repairs[*id] >= u64::from(progress.max_repairs))
                .cloned()
                .collect();
            if !exhausted.is_empty() {
                let owners = reasons.keys().cloned().collect();
                // Removing a previous pass changes the prior revision in the
                // receipt. Bind the hold to the state readers will now see.
                let receipt = self.receipt(from, &view.ready[from])?;
                let q = self.quality.as_mut().context("missing check progress")?;
                q.groups.insert(
                    from.into(),
                    Group {
                        revision,
                        receipt,
                        reasons,
                        exhausted,
                    },
                );
                return Ok(Outcome::Held { revision, owners });
            }
        }
        self.return_group(from, revision, reasons)
    }

    fn return_group(&mut self, from: &str, revision: u64, reasons: Map<String>) -> Result<Outcome> {
        let owners = reasons.keys().cloned().collect();
        for (id, message) in reasons {
            if let Some(q) = &mut self.quality {
                let basis = &self.results[&id].basis;
                let used = q.count(&id, basis)? + 1;
                q.repairs.insert(
                    id.clone(),
                    Repairs {
                        basis: digest(basis)?,
                        used,
                    },
                );
                *q.returns
                    .entry(from.into())
                    .or_default()
                    .entry(id.clone())
                    .or_default() += 1;
            }
            self.feedback.insert(
                id,
                Feedback {
                    from: from.into(),
                    revision,
                    message,
                },
            );
        }
        Ok(Outcome::Returned { revision, owners })
    }

    pub fn retry(&mut self, view: &View, key: &str, hold: u64, reason: String) -> Result<Outcome> {
        ensure!(
            !reason.trim().is_empty() && reason.len() <= 4096,
            "give a retry reason up to 4096 bytes"
        );
        let target = view
            .status
            .progress
            .as_ref()
            .and_then(|p| p.held.get(key))
            .context("no current repair hold")?;
        ensure!(
            target.revision == hold && target.code == "repair_limit",
            "stale or ineligible repair hold"
        );
        let revision = self.tick()?;
        let q = self
            .quality
            .as_mut()
            .context("retry requires a version 2 flow")?;
        let group = q
            .groups
            .get_mut(&target.from)
            .context("missing repair hold")?;
        ensure!(group.exhausted.remove(key), "retry already granted");
        let count = q.overrides.get(key).map_or(1, |old| old.count + 1);
        q.overrides.insert(
            key.into(),
            Override {
                count,
                revision,
                hold,
                reason,
            },
        );
        if !group.exhausted.is_empty() {
            return Ok(Outcome::Held {
                revision: hold,
                owners: group.exhausted.clone(),
            });
        }
        let group = q
            .groups
            .remove(&target.from)
            .context("missing repair hold")?;
        self.return_group(&target.from, revision, group.reasons)
    }

    pub fn report(&self, view: &View) -> Result<Value> {
        let q = self.quality.as_ref().context(
            "report requires a version 2 flow. Use flow status for v1 or start a new checked flow",
        )?;
        let mut checks = Map::new();
        for (id, check) in &self.plan.checks {
            checks.insert(
                id.clone(),
                json!({
                    "cases":check.cases, "current":view.status.done.contains_key(id),
                    "evidence":q.evidence.get(id),
                }),
            );
        }
        let overrides: Map<_> = q
            .overrides
            .iter()
            .map(|(id, item)| {
                (
                    id.clone(),
                    json!({"count":item.count,"revision":item.revision,"hold":item.hold}),
                )
            })
            .collect();
        Ok(json!({
            "version":2, "plan_digest":q.plan_digest, "inputs":self.versions, "checks":checks,
            "returns":q.returns, "stale":q.stale, "overrides":overrides,
            "progress":view.status.progress, "snapshot":view.status.snapshot,
        }))
    }
}
