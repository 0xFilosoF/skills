//! Resolve only the declared team instructions and the evidence behind one task.

use {
    super::Map,
    crate::{
        cli::FileScope,
        config::{Names, valid},
        context, hash, prompt, source,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{fs, path::Path},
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

pub(super) struct Material {
    pub basis: Map<String>,
    pub data: Value,
}

impl Task {
    pub fn prepare(&self, workspace: &Workspace, goal: &str) -> Result<Material> {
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
            basis.insert(format!("skill:{id}"), digest.clone());
            skills.insert(id, json!({"checksum": digest, "text": text}));
        }
        let mut documents = Map::new();
        for file in &self.docs {
            let text = source::text(Path::new(file))?;
            basis.insert(format!("doc:{file}"), hash::hash_bytes(text.as_bytes()));
            documents.insert(file.clone(), text);
        }
        for file in &self.watch {
            ensure!(!file.starts_with(".ryvz/"), "cannot watch flow state");
            let path = prompt::project_file(file)?;
            ensure!(
                path.metadata()?.len() <= 16 * 1024 * 1024,
                "watched file exceeds 16 MiB"
            );
            basis.insert(format!("file:{file}"), hash::hash_bytes(&fs::read(path)?));
        }
        let mut evidence = None;
        if project.openctx && !self.paths.is_empty() {
            let scope = FileScope {
                path: self.paths.clone(),
                expect_policy: self.expect_policy.clone(),
            };
            let packet = context::packet(scope, self.role.clone())?;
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
        });
        ensure!(
            serde_json::to_vec(&data)?.len() <= 1024 * 1024,
            "task material exceeds 1 MiB"
        );
        Ok(Material { basis, data })
    }
}
