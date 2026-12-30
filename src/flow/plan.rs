//! Resolve only the declared team instructions and the evidence behind one task.

use {
    super::Map,
    crate::{
        cli::FileScope,
        config::{Names, valid},
        context, hash, lock, prompt,
        rules::{Action, files},
        source, sync,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{collections::BTreeMap, path::PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub version: u8,
    pub goal: String,
    #[serde(default)]
    pub inputs: Map<Value>,
    pub tasks: Map<Task>,
    #[serde(default, rename = "final", skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_repairs: Option<u8>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub checks: Map<Check>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Check {
    pub needs: Names,
    pub watch: Names,
    pub cases: Map<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Task {
    instruction: String,
    pub role: Option<String>,
    #[serde(default)]
    bundles: Names,
    #[serde(default)]
    skills: Names,
    #[serde(default)]
    pub needs: Names,
    #[serde(default)]
    docs: Vec<String>,
    #[serde(default)]
    watch: Vec<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub artifacts: Map<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    accept: Map<Value>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub expect_policy: Vec<String>,
}

impl Plan {
    pub fn uncovered(&self) -> Vec<&str> {
        let covered: std::collections::BTreeSet<_> = self
            .checks
            .values()
            .flat_map(|check| check.cases.values())
            .collect();
        let mut files: Vec<_> = self
            .tasks
            .iter()
            .filter(|(id, _)| !covered.contains(*id))
            .flat_map(|(_, task)| task.artifacts.values().map(String::as_str))
            .collect();
        files.sort_unstable();
        files
    }

    pub fn needs(&self, id: &str) -> &Names {
        match self.tasks.get(id) {
            Some(task) => &task.needs,
            None => &self.checks[id].needs,
        }
    }

    fn validate_checks(&self) -> Result<()> {
        if self.version == 1 {
            ensure!(
                self.review.is_none() && self.max_repairs.is_none() && self.checks.is_empty(),
                "checks, final and max_repairs require flow version 2"
            );
            return Ok(());
        }
        ensure!(self.version == 2, "expected flow version 1 or 2");
        ensure!(!self.checks.is_empty(), "version 2 requires checks");
        ensure!(
            self.max_repairs.unwrap_or(2) <= 10,
            "max_repairs must be 0 to 10"
        );
        let id = self
            .review
            .as_deref()
            .context("missing final review task")?;
        let review = self.tasks.get(id).context("unknown final review task")?;
        ensure!(
            review.artifacts.is_empty(),
            "final review cannot own artifacts"
        );
        ensure!(
            match review.accept.get("approved") {
                Some(verdict) => verdict == true,
                None => review.accept.values().any(|value| {
                    value == true || value.as_str().is_some_and(|s| !s.trim().is_empty())
                }),
            },
            "final review requires a positive accept predicate"
        );
        for (name, check) in &self.checks {
            ensure!(
                valid(name) && !self.tasks.contains_key(name),
                "invalid or conflicting check {name}"
            );
            ensure!(
                !check.watch.is_empty(),
                "check {name} must watch its test sources"
            );
            ensure!(!check.cases.is_empty(), "missing cases for check {name}");
            ensure!(
                review.needs.contains(name),
                "final review must depend directly on check {name}"
            );
            for (case, owner) in &check.cases {
                ensure!(valid(case), "invalid case ID for check {name}");
                ensure!(
                    check.needs.contains(owner) && self.tasks.contains_key(owner) && owner != id,
                    "case {name}/{case} must target a direct author dependency"
                );
            }
        }
        for (owner, task) in &self.tasks {
            if !task.artifacts.is_empty() {
                ensure!(
                    review.needs.contains(owner),
                    "final review must depend directly on owner {owner}"
                );
            }
        }
        let uncovered = self.uncovered();
        ensure!(
            uncovered.is_empty(),
            "uncovered outputs: {}",
            uncovered.join(", ")
        );
        Ok(())
    }

    /// A finite DAG makes every unfinished task either ready or waiting on a known owner.
    pub fn order(&self) -> Result<Vec<&str>> {
        ensure!(!self.goal.trim().is_empty(), "missing flow goal");
        let nodes = self
            .tasks
            .keys()
            .chain(self.checks.keys())
            .collect::<Vec<_>>();
        ensure!(
            !self.tasks.is_empty() && nodes.len() <= 64 && self.inputs.len() <= 64,
            "use 1 to 64 tasks including checks and at most 64 inputs"
        );
        self.validate_checks()?;
        let mut known = Names::new();
        for key in self.inputs.keys() {
            ensure!(
                valid(key) && !nodes.contains(&key),
                "invalid or conflicting input {key}"
            );
            known.insert(key.clone());
        }
        for key in &nodes {
            for id in self.needs(key) {
                ensure!(
                    nodes.contains(&id) || known.contains(id),
                    "unknown dependency {id} for {key}"
                );
            }
        }
        let mut files = Names::new();
        for (key, task) in &self.tasks {
            ensure!(
                valid(key) && !task.instruction.trim().is_empty(),
                "invalid task {key}"
            );
            for (field, expected) in &task.accept {
                ensure!(
                    !field.trim().is_empty()
                        && field.len() <= 128
                        && (expected.is_string() || expected.is_boolean() || expected.is_number())
                        && !task.artifacts.contains_key(field),
                    "invalid acceptance condition for {key}"
                );
            }
            for (field, file) in &task.artifacts {
                ensure!(
                    !field.trim().is_empty()
                        && field.len() <= 128
                        && file.len() <= 240
                        && file.split('/').all(source::segment)
                        && !internal(file),
                    "invalid artifact in {key}"
                );
                ensure!(
                    files.insert(file.to_lowercase()),
                    "duplicate artifact {file}"
                );
            }
        }
        ensure!(files.len() <= 128, "at most 128 artifacts per flow");
        ensure!(
            self.checks
                .values()
                .flat_map(|check| &check.watch)
                .all(|file| !files.contains(&file.to_lowercase())),
            "an artifact cannot replace an independent check source"
        );
        for file in &files {
            for (end, _) in file.match_indices('/') {
                ensure!(
                    !files.contains(&file[..end]),
                    "artifact used as a directory: {file}"
                );
            }
        }
        let mut order = Vec::new();
        while order.len() < nodes.len() {
            let id = nodes
                .iter()
                .copied()
                .find(|id| !known.contains(*id) && self.needs(id).is_subset(&known))
                .context("cycle in flow dependencies")?;
            known.insert(id.clone());
            order.push(id.as_str());
        }
        if let Some(review) = &self.review {
            let mut used = Names::from([review.clone()]);
            for &key in order.iter().rev() {
                ensure!(
                    used.contains(key),
                    "node {key} is outside the final dependency chain"
                );
                used.extend(self.needs(key).iter().cloned());
            }
        }
        Ok(order)
    }

    pub fn prepare(
        &self,
        id: &str,
        workspace: &Workspace,
        sources: &mut Sources,
    ) -> Result<Material> {
        if let Some(task) = self.tasks.get(id) {
            let scope = workspace.scope(task.role.as_deref(), Some(id));
            for file in task.docs.iter().chain(&task.watch).chain(&task.paths) {
                scope.require(Action::Read, file)?;
            }
            for file in task.artifacts.values() {
                scope.require(Action::Write, file)?;
            }
            return task.prepare(workspace, &self.goal, sources);
        }
        let check = &self.checks[id];
        let mut basis = Map::new();
        for file in &check.watch {
            workspace
                .scope(None, Some(id))
                .require(Action::Read, file)?;
            sources.watch(file, &mut basis)?;
        }
        let cases = check.cases.keys().collect::<Vec<_>>();
        Ok(Material {
            basis,
            data: json!({"check":id, "cases":cases}),
        })
    }
}

fn internal(file: &str) -> bool {
    file.split('/')
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case(".ryvz"))
}

type EvidenceScope = (Option<String>, Vec<String>, Vec<String>);

/// One observation per distinct file or evidence scope in this view.
/// A second pass catches files edited after their first read while other
/// dependencies were being resolved. Shared CLI state has its own lock.
#[derive(Default)]
pub(super) struct Sources {
    files: Map<String>,
    skills: Names,
    packets: BTreeMap<EvidenceScope, Value>,
    knowledge_root: Option<PathBuf>,
}

impl Sources {
    pub fn new(knowledge_root: Option<PathBuf>) -> Self {
        Self {
            knowledge_root,
            ..Self::default()
        }
    }

    fn watch(&mut self, file: &str, basis: &mut Map<String>) -> Result<()> {
        ensure!(!internal(file), "cannot watch flow state");
        if !self.files.contains_key(file) {
            let path = prompt::project_file(file)?;
            self.files.insert(file.into(), hash::file(&path)?);
        }
        basis.insert(format!("file:{file}"), self.files[file].clone());
        Ok(())
    }

    pub fn confirm(&self, workspace: &Workspace) -> Result<()> {
        let lock = workspace.lock()?;
        for (path, expected) in &self.files {
            ensure!(
                hash::file(&prompt::project_file(path)?)? == *expected,
                "file changed during flow check: {path}. Retry with stable inputs"
            );
        }
        for id in &self.skills {
            if lock.disk(id).is_some() {
                lock::verified(lock, id)?;
            }
        }
        ensure!(
            Workspace::load(false)?.lock()? == lock,
            "project changed during flow check"
        );
        sync::check_idle()
    }
}

pub(super) struct Material {
    pub basis: Map<String>,
    pub data: Value,
}

impl Task {
    pub fn checked_files<'a>(&'a self, value: &'a Value) -> Result<Vec<(&'a str, &'a str)>> {
        for (field, expected) in &self.accept {
            ensure!(
                value.get(field) == Some(expected),
                "acceptance condition failed for {field}. Return actionable findings to the owner or resolve the blocker"
            );
        }
        self.artifacts
            .iter()
            .map(|(field, path)| {
                let content = value
                    .get(field)
                    .and_then(Value::as_str)
                    .with_context(|| format!("expected text field {field} for artifact {path}"))?;
                Ok((path.as_str(), content))
            })
            .collect()
    }

    fn prepare(
        &self,
        workspace: &Workspace,
        goal: &str,
        sources: &mut Sources,
    ) -> Result<Material> {
        let Workspace::Project { project, lock, .. } = workspace else {
            anyhow::bail!("flows require a locked project");
        };
        let role = self.role.as_deref();
        let mut ids = prompt::select(workspace, role, &self.bundles, self.skills.clone())?;
        if ids.is_empty() {
            ids = workspace.members(role.context("select a team role, bundles or skills")?)?;
        }
        ensure!(
            !ids.contains("ryvz"),
            "choose task skills instead of the entry skill"
        );
        ensure!(ids.iter().all(|id| valid(id)), "flows require team skills");
        let prompt = prompt::render(
            workspace,
            &format!("{goal}\n\n{}", self.instruction),
            role,
            &ids,
            &self.docs,
            &self.paths,
        )?;
        let mut basis = Map::from([("prompt".into(), hash::hash_bytes(prompt.as_bytes()))]);
        let mut skills = Map::new();
        for id in ids {
            let text = workspace.read(&id, "SKILL.md")?;
            let digest = &lock.items[&id].source_checksum;
            sources.skills.insert(id.clone());
            basis.insert(format!("skill:{id}"), digest.clone());
            skills.insert(id, json!({"checksum": digest, "text": text}));
        }
        let mut documents = Map::new();
        for file in &self.docs {
            ensure!(!internal(file), "cannot read flow state");
            let text = files::text(file)?;
            let checksum = hash::hash_bytes(text.as_bytes());
            let observed = sources
                .files
                .entry(file.clone())
                .or_insert_with(|| checksum.clone());
            ensure!(
                observed == &checksum,
                "document changed during flow check: {file}"
            );
            basis.insert(format!("doc:{file}"), checksum);
            documents.insert(file.clone(), text);
        }
        for file in &self.watch {
            sources.watch(file, &mut basis)?;
        }
        let mut evidence = None;
        if project.openctx && !self.paths.is_empty() {
            let key = (
                self.role.clone(),
                self.paths.clone(),
                self.expect_policy.clone(),
            );
            let packet = match sources.packets.entry(key) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.get().clone(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let scope = FileScope {
                        path: self.paths.clone(),
                        expect_policy: self.expect_policy.clone(),
                    };
                    entry
                        .insert(context::packet(
                            scope,
                            self.role.clone(),
                            sources.knowledge_root.as_deref(),
                        )?)
                        .clone()
                }
            };
            basis.insert(
                "openctx".into(),
                hash::hash_bytes(&serde_json::to_vec(&packet)?),
            );
            evidence = Some(packet);
        } else {
            ensure!(
                self.expect_policy.is_empty(),
                "expected policy requires project.openctx and paths"
            );
        }
        let data = json!({
            "role": self.role, "bundles": self.bundles, "prompt": prompt,
            "skills": skills, "documents": documents, "evidence": evidence,
            "artifacts": self.artifacts, "accept": self.accept,
        });
        let encoded = serde_json::to_string(&data)?;
        files::scan(&encoded)?;
        ensure!(encoded.len() <= 1024 * 1024, "task material exceeds 1 MiB");
        Ok(Material { basis, data })
    }
}
