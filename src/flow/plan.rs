//! Resolve only the declared team instructions and the evidence behind one task.

use {
    super::Map,
    crate::{
        cli::FileScope,
        config::{Names, valid},
        context, hash, lock, prompt, source, sync,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{collections::BTreeMap, path::Path},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub version: u8,
    pub goal: String,
    #[serde(default)]
    pub inputs: Map<Value>,
    pub tasks: Map<Task>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Task {
    instruction: String,
    role: Option<String>,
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
    artifacts: Map<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    accept: Map<Value>,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    expect_policy: Vec<String>,
}

impl Plan {
    /// A finite DAG makes every unfinished task either ready or waiting on a known owner.
    pub fn order(&self) -> Result<Vec<&str>> {
        ensure!(self.version == 1, "expected flow version 1");
        ensure!(!self.goal.trim().is_empty(), "missing flow goal");
        ensure!(
            (1..=64).contains(&self.tasks.len()) && self.inputs.len() <= 64,
            "use 1 to 64 tasks and at most 64 inputs"
        );
        let mut known = Names::new();
        for key in self.inputs.keys() {
            ensure!(
                valid(key) && !self.tasks.contains_key(key),
                "invalid or conflicting input {key}"
            );
            known.insert(key.clone());
        }
        let mut files = Names::new();
        for (key, task) in &self.tasks {
            ensure!(
                valid(key) && !task.instruction.trim().is_empty(),
                "invalid task {key}"
            );
            for id in &task.needs {
                ensure!(
                    self.tasks.contains_key(id) || known.contains(id),
                    "unknown dependency {id} for {key}"
                );
            }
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
        for file in &files {
            for (end, _) in file.match_indices('/') {
                ensure!(
                    !files.contains(&file[..end]),
                    "artifact used as a directory: {file}"
                );
            }
        }
        let mut order = Vec::new();
        while order.len() < self.tasks.len() {
            let (id, _) = self
                .tasks
                .iter()
                .find(|(id, t)| !known.contains(*id) && t.needs.is_subset(&known))
                .context("cycle in flow dependencies")?;
            known.insert(id.clone());
            order.push(id.as_str());
        }
        Ok(order)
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
}

impl Sources {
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

    pub fn prepare(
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
            let text = source::text(Path::new(file))?;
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
            ensure!(!internal(file), "cannot watch flow state");
            if !sources.files.contains_key(file) {
                let path = prompt::project_file(file)?;
                sources.files.insert(file.clone(), hash::file(&path)?);
            }
            basis.insert(format!("file:{file}"), sources.files[file].clone());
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
                        .insert(context::packet(scope, self.role.clone())?)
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
        ensure!(
            serde_json::to_vec(&data)?.len() <= 1024 * 1024,
            "task material exceeds 1 MiB"
        );
        Ok(Material { basis, data })
    }
}
