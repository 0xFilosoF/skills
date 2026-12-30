//! Single-host settings. No tracker or service setting is needed by local Flow.

use {
    super::tracker::Tracker,
    crate::{agents::config::Host, config::valid, hash, rules::pattern, source},
    anyhow::{Context, Result, ensure},
    serde::Deserialize,
    std::path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Settings {
    pub state_dir: PathBuf,
    pub poll_seconds: u64,
    pub shutdown_grace_seconds: u64,
    pub max_active_issues: usize,
    pub steps_per_issue: u8,
    pub heartbeat_seconds: u64,
    pub lost_contact_seconds: u64,
    pub no_progress_seconds: u64,
    pub timeout_seconds: u32,
    pub approval_seconds: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            state_dir: PathBuf::new(),
            poll_seconds: 15,
            shutdown_grace_seconds: 30,
            max_active_issues: 2,
            steps_per_issue: 2,
            heartbeat_seconds: 10,
            lost_contact_seconds: 45,
            no_progress_seconds: 300,
            timeout_seconds: 600,
            approval_seconds: 300,
        }
    }
}

impl Settings {
    fn read(value: Option<toml::Value>) -> Result<Self> {
        let config: Self = value
            .context("missing service settings")?
            .try_into()
            .map_err(|_| anyhow::anyhow!("invalid service settings"))?;
        ensure!(
            config.state_dir.is_absolute()
                && config.state_dir.parent().is_some()
                && config.state_dir.join("control.sock").as_os_str().len() < 104,
            "use an absolute private state_dir short enough for Unix sockets"
        );
        ensure!(
            (1..=16).contains(&config.max_active_issues)
                && (1..=32).contains(&config.steps_per_issue)
                && (1..=86400).contains(&config.poll_seconds)
                && (1..=3600).contains(&config.heartbeat_seconds)
                && config.lost_contact_seconds > config.heartbeat_seconds
                && config.lost_contact_seconds <= 86400
                && (1..=86400).contains(&config.no_progress_seconds)
                && (1..=86400).contains(&config.timeout_seconds)
                && (1..=3600).contains(&config.shutdown_grace_seconds)
                && (1..=86400).contains(&config.approval_seconds),
            "invalid service limits"
        );
        Ok(config)
    }

    pub fn socket(config: &Path) -> Result<PathBuf> {
        Ok(Self::read(Host::load(config)?.service)?
            .state_dir
            .join("control.sock"))
    }
}

pub(super) struct Config {
    pub file: PathBuf,
    pub digest: String,
    pub settings: Settings,
    pub host: Host,
    pub tracker: Tracker,
    pub delivery: Option<super::delivery::Settings>,
    pub checkout: PathBuf,
    pub repository: String,
    pub trusted_ref: String,
}

impl Config {
    pub fn load(file: PathBuf) -> Result<Self> {
        let digest = hash::hash_bytes(source::text(&file)?.as_bytes());
        let mut host = Host::load(&file)?;
        let settings = Settings::read(host.service.take())?;
        let tracker = Tracker::parse(host.tracker.take())?;
        let delivery = host
            .delivery
            .take()
            .map(|value| super::delivery::Settings::parse(value, &host))
            .transpose()?;
        ensure!(!host.routes.is_empty(), "no reviewed routes configured");
        let project = &host.project;
        let checkout = project
            .checkout
            .clone()
            .context("missing project.checkout")?;
        let repository = project
            .repository
            .clone()
            .context("missing project.repository")?;
        let trusted_ref = project
            .trusted_ref
            .clone()
            .context("missing project.trusted_ref")?;
        ensure!(
            checkout.is_absolute()
                && checkout.canonicalize()? == checkout
                && checkout.is_dir()
                && !file.canonicalize()?.starts_with(&checkout)
                && !settings.state_dir.starts_with(&checkout)
                && !checkout.starts_with(&settings.state_dir)
                && repository
                    .split_once('/')
                    .is_some_and(
                        |(owner, repo)| [owner, repo].iter().all(|part| !part.is_empty()
                            && *part != "."
                            && *part != ".."
                            && part
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
                    )
                && trusted_ref.starts_with("refs/")
                && !trusted_ref.contains("..")
                && trusted_ref
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/_-.".contains(&c)),
            "use a dedicated checkout, host config, private state directory and trusted ref"
        );
        for route in host.routes.values() {
            ensure!(
                !route.paths.is_empty()
                    && !route.write_scopes.is_empty()
                    && route
                        .write_scopes
                        .iter()
                        .all(|s| pattern::valid(s, false) && s.split('/').all(valid))
                    && route.implementation_task.as_deref().is_some_and(valid)
                    && route.max_candidates.unwrap_or(3) > 0
                    && route.max_infrastructure_retries.unwrap_or(2) <= 10,
                "managed routes require paths, normalized write_scopes, an implementation_task and valid limits"
            );
            if let Some(checker) = &route.checker {
                ensure!(
                    checker.is_absolute() && checker.is_file(),
                    "use an absolute managed checker"
                );
            }
        }
        let config = Self {
            file,
            digest,
            settings,
            host,
            tracker,
            delivery,
            checkout,
            repository,
            trusted_ref,
        };
        config.confirm()?;
        Ok(config)
    }

    pub fn confirm(&self) -> Result<()> {
        ensure!(
            hash::hash_bytes(source::text(&self.file)?.as_bytes()) == self.digest,
            "host configuration changed. Restart after review"
        );
        Ok(())
    }

    pub fn exclusion(&self, issue: &super::tracker::Issue) -> Option<&'static str> {
        self.tracker
            .exclusion(issue)
            .or_else(|| (!self.host.routes.contains_key(&issue.route)).then_some("unknown_route"))
    }
}
