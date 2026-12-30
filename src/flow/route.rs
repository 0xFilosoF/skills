//! Resolve a reviewed host route against the same locked graph used for local runs.

use {
    super::{Map, Plan, input, plan_file},
    crate::{
        agents::{Profile, Selection, config::Host},
        config::Names,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    std::path::{Path, PathBuf},
};

pub(super) fn resolve(
    plan: &Plan,
    workspace: &Workspace,
    selection: &Selection,
    digest: Option<&str>,
) -> Result<(Map<Profile>, Option<PathBuf>)> {
    let file = &selection.config;
    ensure!(
        file.is_absolute()
            && !file
                .canonicalize()?
                .starts_with(std::env::current_dir()?.canonicalize()?),
        "use an absolute host configuration outside the controlling project"
    );
    let host = Host::load(file)?;
    let route = host
        .routes
        .get(&selection.route)
        .context("unknown host route")?;
    ensure!(
        route
            .approval_tasks
            .iter()
            .all(|task| plan.tasks.contains_key(task) || plan.checks.contains_key(task)),
        "unknown approval task"
    );
    let raw = plan_file(&route.plan)?;
    if let Some(expected) = digest {
        ensure!(
            crate::hash::hash_bytes(raw.as_bytes()) == expected,
            "route plan changed. Start a new flow"
        );
    } else {
        // Original v1 stores carry live inputs. Compare topology and input names
        // separately so flow set does not require changing the reviewed file.
        let mut original = input::plan(&raw)?;
        ensure!(
            original.inputs.keys().eq(plan.inputs.keys()),
            "route inputs changed"
        );
        original.inputs.clone_from(&plan.inputs);
        ensure!(
            serde_json::to_vec(&original)? == serde_json::to_vec(plan)?,
            "route plan changed"
        );
    }
    let roles = &workspace.definitions().roles;
    ensure!(
        route
            .role_agents
            .keys()
            .all(|role| roles.contains_key(role)),
        "unknown route role"
    );
    ensure!(
        route
            .task_agents
            .keys()
            .all(|task| plan.tasks.contains_key(task)),
        "unknown route task"
    );
    let mut verified = Names::new();
    let mut profiles = Map::new();
    for (id, task) in &plan.tasks {
        for path in task.artifacts.values() {
            ensure!(
                route.allows(path) && !Path::new(path).eq(Path::new(&route.plan)),
                "policy_denied (route.write_scope)"
            );
            ensure!(
                route
                    .required_policies
                    .iter()
                    .all(|policy| task.expect_policy.contains(policy))
                    && (route.required_policies.is_empty() || task.paths.contains(path)),
                "route requires explicit evidence for each artifact"
            );
        }
        let role = task.role.as_deref();
        let preferred = role
            .and_then(|id| roles.get(id))
            .and_then(|r| r.agent.as_deref());
        let profile = host.profile(route, id, role, preferred)?;
        if verified.insert(profile.id.clone()) {
            profile.driver.verify()?;
        }
        profiles.insert(id.clone(), profile);
    }
    Ok((profiles, host.project.knowledge_root))
}
