//! Trusted host configuration. The project can select an ID, never a command.

use {
    crate::{
        config::{Names, valid},
        hash, lock,
        rules::pattern,
        source,
    },
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Host {
    schema: u32,
    pub project: Project,
    #[serde(default)]
    pub security: Security,
    #[serde(default)]
    pub drivers: BTreeMap<String, Driver>,
    #[serde(default)]
    pub routes: BTreeMap<String, Route>,
    // The local reader never interprets service settings or looks up credentials.
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub service: Option<toml::Value>,
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub tracker: Option<toml::Value>,
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub delivery: Option<toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Project {
    pub adapter: Option<PathBuf>,
    pub adapter_sha256: Option<String>,
    pub adapter_version: Option<String>,
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub repository: Option<String>,
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub checkout: Option<PathBuf>,
    #[cfg_attr(
        not(all(feature = "orchestrator", target_os = "linux")),
        allow(dead_code)
    )]
    pub trusted_ref: Option<String>,
    pub knowledge_root: Option<PathBuf>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Security {
    enforcement: Option<String>,
    allow_provider_bypass: Option<bool>,
    on_unattended_ask: Option<String>,
    worker_network: Option<String>,
    inherit_environment: Option<bool>,
    #[serde(default)]
    registered_operations: Names,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Driver {
    pub protocol: String,
    pub executable: PathBuf,
    pub sha256: String,
    pub version: String,
    #[serde(default)]
    pub mode: Mode,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    #[default]
    Unattended,
    Yolo,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Route {
    pub plan: String,
    #[serde(default)]
    pub paths: Names,
    #[serde(default)]
    pub write_scopes: Names,
    #[serde(default)]
    pub required_policies: Names,
    pub implementation_task: Option<String>,
    pub input: Option<String>,
    #[serde(default)]
    pub approval_tasks: Names,
    pub max_candidates: Option<u32>,
    pub max_infrastructure_retries: Option<u32>,
    pub human_merge: Option<bool>,
    pub checker: Option<PathBuf>,
    #[serde(default)]
    pub checker_args: Vec<String>,
    #[serde(default)]
    pub role_agents: BTreeMap<String, Names>,
    #[serde(default)]
    pub task_agents: BTreeMap<String, String>,
}

impl Route {
    pub fn allows(&self, file: &str) -> bool {
        self.paths
            .iter()
            .any(|pattern| pattern::matches(pattern, file))
    }

    pub fn select<'a>(
        &'a self,
        task: &str,
        role: Option<&str>,
        preferred: Option<&'a str>,
    ) -> Result<&'a str> {
        if let Some(selected) = self.task_agents.get(task) {
            return Ok(selected);
        }
        let selected = preferred.unwrap_or("team");
        let allowed = role.and_then(|id| self.role_agents.get(id));
        ensure!(
            allowed.map_or(selected == "team", |ids| ids.contains(selected)),
            "driver is outside the role allowlist for {task}"
        );
        Ok(selected)
    }
}

impl Driver {
    pub fn verify(&self) -> Result<()> {
        ensure!(
            self.protocol == "flow-json",
            "unsupported or unverified driver protocol"
        );
        ensure!(
            self.executable.is_absolute() && self.executable.symlink_metadata()?.is_file(),
            "expected an absolute, regular driver executable"
        );
        ensure!(
            !self.version.is_empty()
                && self.version.len() <= 80
                && self
                    .version
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-+".contains(&c)),
            "invalid driver version"
        );
        ensure!(
            lock::checksum(&self.sha256) && hash::file(&self.executable)? == self.sha256,
            "unverified driver executable or digest changed"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            ensure!(
                self.executable.metadata()?.permissions().mode() & 0o111 != 0,
                "driver is not executable"
            );
        }
        Ok(())
    }
}

impl Host {
    pub fn load(path: &Path) -> Result<Self> {
        ensure!(path.is_absolute(), "use an absolute host config path");
        let raw = source::text(path)?;
        let mut host: Self = toml::from_str(&raw)
            .map_err(|_: toml::de::Error| anyhow::anyhow!("invalid host configuration"))?;
        ensure!(host.schema == 1, "expected host schema 1");
        let security = &host.security;
        ensure!(
            security
                .enforcement
                .as_deref()
                .is_none_or(|v| v == "required")
                && security
                    .on_unattended_ask
                    .as_deref()
                    .is_none_or(|v| v == "pause")
                && security
                    .worker_network
                    .as_deref()
                    .is_none_or(|v| v == "deny")
                && !security.allow_provider_bypass.unwrap_or(false)
                && !security.inherit_environment.unwrap_or(false)
                && security.registered_operations.is_empty(),
            "unsupported security profile. Isolation is required. Native bypass and broker tools are disabled"
        );
        ensure!(
            host.drivers.keys().all(|id| valid(id) && id != "team"),
            "invalid driver ID or reserved team override"
        );
        let project = &host.project;
        if let Some(path) = &project.adapter {
            host.drivers.insert(
                "team".into(),
                Driver {
                    protocol: "flow-json".into(),
                    executable: path.clone(),
                    sha256: project
                        .adapter_sha256
                        .clone()
                        .context("missing adapter_sha256 verification record")?,
                    version: project
                        .adapter_version
                        .clone()
                        .unwrap_or_else(|| "flow-json.v1".into()),
                    mode: Mode::Unattended,
                },
            );
        }
        ensure!(
            project
                .knowledge_root
                .as_ref()
                .is_none_or(|p| p.is_absolute()),
            "use an absolute knowledge_root"
        );
        for (id, route) in &host.routes {
            ensure!(
                valid(id)
                    && route.human_merge != Some(false)
                    && pattern::valid(&route.plan, false)
                    && route
                        .input
                        .as_deref()
                        .is_none_or(|v| valid(v) && v != "review-feedback")
                    && (route.checker.is_some() || route.checker_args.is_empty())
                    && route.paths.iter().all(|p| pattern::valid(p, true)),
                "invalid route or missing human review"
            );
            for (role, ids) in &route.role_agents {
                ensure!(
                    valid(role)
                        && !ids.is_empty()
                        && ids.iter().all(|id| host.drivers.contains_key(id)),
                    "invalid role allowlist"
                );
            }
            ensure!(
                route
                    .task_agents
                    .values()
                    .all(|id| host.drivers.contains_key(id)),
                "unknown fixed task driver"
            );
        }
        Ok(host)
    }
}
