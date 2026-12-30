//! Host-verified driver selection for a local or managed dispatcher.

pub(crate) mod config;

use {
    crate::{execution::isolation, hash},
    anyhow::{Context, Result, ensure},
    config::{Driver, Host, Mode, Route},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::path::{Path, PathBuf},
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub config: PathBuf,
    pub route: String,
}

#[derive(Clone)]
pub(crate) struct Profile {
    pub id: String,
    pub driver: Driver,
    pub digest: String,
}

impl Profile {
    pub fn describe(&self) -> Value {
        json!({
            "agent":self.id, "protocol":self.driver.protocol, "mode":self.driver.mode,
            "version":self.driver.version, "profile_digest":self.digest, "backend":isolation::BACKEND,
            "provider_bypass":false,
        })
    }
}

impl Host {
    pub fn profile(
        &self,
        route: &Route,
        task: &str,
        role: Option<&str>,
        preferred: Option<&str>,
    ) -> Result<Profile> {
        let id = route.select(task, role, preferred)?;
        let driver = self.drivers.get(id).context("unregistered driver")?;
        let digest = hash::hash_bytes(&serde_json::to_vec(&(
            isolation::BACKEND,
            crate::rules::BUILTIN,
            &self.security,
            &route.paths,
            &route.required_policies,
            route.approval_tasks.contains(task),
            &self.project.knowledge_root,
            id,
            driver,
            role,
            task,
        ))?);
        Ok(Profile {
            id: id.into(),
            driver: driver.clone(),
            digest,
        })
    }
}

pub(crate) fn verify(config: &Path, agent: &str, mode: Mode) -> Result<Value> {
    let host = Host::load(config)?;
    let driver = host.drivers.get(agent).context("unregistered driver")?;
    ensure!(
        mode == driver.mode || mode == Mode::Yolo,
        "unverified driver mode"
    );
    driver.verify()?;
    isolation::probe()?;
    Ok(json!({
        "agent":agent, "protocol":driver.protocol, "version":driver.version, "sha256":driver.sha256,
        "mode":mode, "provider_bypass":false, "backend":isolation::BACKEND,
        "network":"deny", "verified":true, "tools":[],
    }))
}
