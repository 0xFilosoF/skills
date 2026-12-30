//! Only the supervisor can queue a delivery from the current outbox row.
//! A poll reads remote state before choosing at most one GitHub mutation.

mod github;

use {
    super::{Config, Db, tracker::Issue, workspace},
    crate::{agents::config::Host, config::Names, hash},
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    sqlx::Row,
    std::{
        path::PathBuf,
        sync::atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Merge {
    #[default]
    Manual,
    Review,
    Auto,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub routes: Names,
    base: String,
    github_cli: PathBuf,
    #[serde(default)]
    merge: Merge,
    #[serde(default)]
    reviewers: Names,
    max_review_rounds: Option<u8>,
    token_env: Option<String>,
}

impl Settings {
    pub fn parse(raw: toml::Value, host: &Host) -> Result<Self> {
        let cfg: Self = raw
            .try_into()
            .map_err(|_| anyhow::anyhow!("invalid delivery settings"))?;
        ensure!(
            !cfg.routes.is_empty()
                && cfg.routes.iter().all(|id| {
                    host.routes.get(id).is_some_and(|route| {
                        route.checker.is_some()
                            && (cfg.merge == Merge::Manual || route.human_merge.is_none())
                    })
                }),
            "delivery requires checked routes. Explicit human_merge requires manual mode"
        );
        ensure!(
            cfg.base.split('/').all(|s| !s.is_empty()
                && !s.starts_with(['.', '-'])
                && !s.ends_with('.')
                && !s.ends_with(".lock")
                && !s.contains("..")
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)))
                && !cfg.base.starts_with("ryvz/"),
            "invalid delivery base"
        );
        ensure!(
            cfg.github_cli.is_absolute()
                && cfg.github_cli.is_file()
                && cfg
                    .github_cli
                    .as_os_str()
                    .as_encoded_bytes()
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(b))
                && !cfg
                    .github_cli
                    .canonicalize()?
                    .starts_with(host.project.checkout.as_ref().context("missing checkout")?),
            "use an absolute, trusted GitHub CLI outside the project"
        );
        ensure!(
            cfg.max_review_rounds.unwrap_or(2) <= 10
                && (cfg.merge != Merge::Review || !cfg.reviewers.is_empty())
                && cfg.reviewers.iter().all(|s| !s.is_empty()
                    && s.len() <= 39
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')),
            "review mode needs named GitHub reviewers. Review limit is 0 to 10"
        );
        Ok(cfg)
    }

    pub fn preview(&self) -> Value {
        json!({"repository_base":self.base, "routes":self.routes, "merge":self.merge,
            "max_review_rounds":self.max_review_rounds.unwrap_or(2)})
    }
}

// Never serialize this struct onto the operator socket. The private journal
// contains the accepted review text required for restart during rework.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(super) struct Journal {
    repository: String,
    contract: String,
    assignment: String,
    base: String,
    branch: String,
    pub number: Option<i64>,
    published: Option<String>,
    phase: String,
    pub rounds: u8,
    pub spent_before_round: i64,
    feedback: Option<String>,
    review: Option<String>,
    synced: Option<String>,
    #[serde(skip)]
    mismatch: bool,
}

impl Journal {
    fn new(config: &Config, issue: &Issue, base: &str) -> Result<Self> {
        let digest = hash::hash_bytes(issue.key().as_bytes());
        Ok(Self {
            repository: config.repository.clone(),
            contract: config.digest.clone(),
            assignment: issue.revision()?,
            base: base.into(),
            branch: format!(
                "ryvz/{}-{}",
                issue.issue.to_ascii_lowercase(),
                &digest[7..23]
            ),
            number: None,
            published: None,
            phase: "publishing".into(),
            rounds: 0,
            spent_before_round: 0,
            feedback: None,
            review: None,
            synced: None,
            mismatch: false,
        })
    }

    fn url(&self) -> Option<String> {
        self.number
            .map(|n| format!("https://github.com/{}/pull/{n}", self.repository))
    }

    pub fn attach(&self, config: &Config, issue: &mut Issue) -> Result<()> {
        let mut record = self.clone();
        record.mismatch |= self.contract != config.digest
            || self.repository != config.repository
            || self.assignment != issue.revision()?;
        if !record.mismatch {
            if let Some(url) = self.url() {
                issue
                    .pull_requests
                    .retain(|v| !v.trim_end_matches('/').eq_ignore_ascii_case(&url));
            }
            if let Some(value) = &self.feedback {
                issue.review_feedback = value.clone();
            }
            issue.previous = self.published.clone();
        }
        issue.delivery = Some(record);
        Ok(())
    }

    pub fn discover(&self) -> bool {
        !self.mismatch && self.number.is_none() && self.published.is_some()
    }

    pub fn exclusion(&self) -> Option<&'static str> {
        if matches!(self.phase.as_str(), "merged" | "closed") {
            Some("terminal")
        } else {
            self.mismatch.then_some("delivery_binding_changed")
        }
    }

    pub fn public(&self) -> Value {
        json!({"branch":self.branch,"pull_request":self.url(),"number":self.number,"head":self.published,
            "phase":self.phase,"review_rounds":self.rounds})
    }

    fn phase(mut self, phase: &str) -> Self {
        self.phase = phase.into();
        self
    }
}

pub(super) struct Task {
    issue: Issue,
    journal: Journal,
    head: String,
    snapshot: String,
    launches: i64,
}

impl Db {
    pub async fn journal(&mut self, key: &str) -> Result<Option<Journal>> {
        if !self.1 {
            return Ok(None);
        }
        let row: Option<String> =
            sqlx::query_scalar("SELECT journal FROM delivery WHERE identity=?")
                .bind(key)
                .fetch_optional(&mut self.0)
                .await?;
        row.map(|v| Ok(serde_json::from_str(&v)?)).transpose()
    }

    pub async fn attach(
        &mut self,
        config: &Config,
        base: &str,
        issues: &mut [Issue],
    ) -> Result<()> {
        for issue in issues {
            if let Some(mut journal) = self.journal(&issue.key()).await? {
                journal.mismatch = journal.base != base;
                journal.attach(config, issue)?;
            } else if !issue.review_feedback.is_empty() {
                // Also keep an ordinary local review fast-forwardable on the same base.
                issue.previous = sqlx::query_scalar("SELECT head FROM outbox WHERE identity=? AND base=? ORDER BY generation DESC LIMIT 1")
                    .bind(issue.key()).bind(base).fetch_optional(&mut self.0).await?;
            }
        }
        Ok(())
    }

    pub async fn delivery_task(
        &mut self,
        config: &Config,
        issue: &Issue,
        base: &str,
    ) -> Result<Option<Task>> {
        if !config
            .delivery
            .as_ref()
            .is_some_and(|d| d.routes.contains(&issue.route))
        {
            return Ok(None);
        }
        let key = issue.key();
        let Some(row) = sqlx::query("SELECT o.head,o.snapshot,i.launches FROM issue i JOIN outbox o
            ON i.identity=o.identity AND i.generation=o.generation AND i.snapshot=o.snapshot AND i.base=o.base
            WHERE i.identity=? AND i.base=? AND i.contract=? AND i.revision=? AND i.paused=0 AND i.canceled=0
            AND i.status='human_review' AND o.state='review'")
            .bind(&key).bind(base).bind(&config.digest).bind(issue.revision()?)
            .fetch_optional(&mut self.0).await? else { return Ok(None) };
        let journal = if let Some(record) = &issue.delivery {
            record.clone()
        } else {
            let record = Journal::new(config, issue, base)?;
            self.save_delivery(&key, &record).await?;
            record
        };
        Ok(Some(Task {
            issue: issue.clone(),
            journal,
            head: row.get("head"),
            snapshot: row.get("snapshot"),
            launches: row.get("launches"),
        }))
    }

    pub async fn save_delivery(&mut self, key: &str, journal: &Journal) -> Result<()> {
        let changed = sqlx::query("INSERT INTO delivery(identity,journal) VALUES(?,?)
            ON CONFLICT(identity) DO UPDATE SET journal=excluded.journal WHERE journal<>excluded.journal")
            .bind(key).bind(serde_json::to_string(journal)?).execute(&mut self.0).await?;
        if changed.rows_affected() != 0 {
            self.event(key, "delivery", None, None, Some(&journal.phase))
                .await?;
        }
        Ok(())
    }
}

impl Task {
    // Re-read host policy, trusted base and ticket immediately before any side effect.
    fn authorized(&self, config: &Config, stop: &AtomicBool) -> Result<Issue> {
        ensure!(!stop.load(Ordering::Acquire), "delivery revoked");
        let raw = config
            .tracker
            .read()?
            .into_iter()
            .find(|row| row.key() == self.issue.key())
            .context("ticket missing")?;
        let mut current = raw.clone();
        self.journal.attach(config, &mut current)?;
        ensure!(
            self.issue.same_assignment(&current)
                && config.exclusion(&current).is_none()
                && workspace::base(config)? == self.journal.base
                && !stop.load(Ordering::Acquire),
            "delivery revoked"
        );
        Ok(raw)
    }

    pub fn run(mut self, config: &Config, stop: &AtomicBool) -> Journal {
        match self.advance(config, stop) {
            Ok(phase) => self.journal.phase(phase),
            Err(_) => self.journal.phase("unavailable"),
        }
    }
}
