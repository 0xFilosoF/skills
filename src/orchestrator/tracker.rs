//! Keep the tracker credential and raw brief in the parent.

mod write;

use {
    crate::{config::Names, hash, rules::files, source},
    anyhow::{Context, Result, bail, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{
        collections::BTreeMap,
        io::Write,
        path::PathBuf,
        process::{Command, Stdio},
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tracker {
    kind: String,
    file: Option<PathBuf>,
    project_slug: Option<String>,
    token_env: Option<String>,
    approval_file: Option<PathBuf>,
    required_labels: Option<Names>,
    active_states: Option<Names>,
    terminal_states: Option<Names>,
    parked_states: Option<Names>,
    linear_write: Option<write::LinearWrite>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Issue {
    pub tenant: String,
    pub uuid: String,
    pub issue: String,
    pub state: String,
    pub owner: String,
    pub route: String,
    pub report: String,
    #[serde(default)]
    pub review_feedback: String,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    labels: Names,
    #[serde(default)]
    priority: u8,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    pub blocked_by: Option<String>,
    #[serde(default)]
    claimed: bool,
    #[serde(default)]
    existing_pr: bool,
    #[serde(default)]
    pub pull_requests: Names,
    #[serde(skip)]
    pub delivery: Option<super::delivery::Journal>,
    #[serde(skip)]
    pub previous: Option<String>,
    #[serde(skip)]
    pub team_id: Option<String>,
    #[serde(skip)]
    pub project_id: Option<String>,
    #[serde(skip)]
    pub state_id: Option<String>,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

impl Issue {
    pub fn key(&self) -> String {
        format!("{}/{}", self.tenant, self.uuid)
    }

    // Queue metadata may change independently from the approved assignment.
    // Always check eligibility separately, including claim, PR and blocker state.
    pub fn same_assignment(&self, other: &Self) -> bool {
        self.tenant == other.tenant
            && self.uuid == other.uuid
            && self.issue == other.issue
            && self.owner == other.owner
            && self.report == other.report
            && self.route == other.route
            && self.review_feedback == other.review_feedback
    }

    pub fn refreshed(&self, config: &super::Config, mut fresh: Self) -> Result<bool> {
        if let Some(record) = &self.delivery {
            record.attach(config, &mut fresh)?;
        }
        Ok(self.same_assignment(&fresh) && config.exclusion(&fresh).is_none())
    }

    pub fn revision(&self) -> Result<String> {
        Ok(hash::hash_bytes(&serde_json::to_vec(&(
            self.key(),
            &self.issue,
            &self.owner,
            &self.route,
            &self.report,
            &self.review_feedback,
        ))?))
    }
}

/// Authorizations from the most recent successful tracker and base read.
/// An empty view withholds both new grants and previously prepared handoffs.
#[derive(Default)]
pub(super) struct Intake {
    base: String,
    contract: String,
    revisions: BTreeMap<String, String>,
}

impl Intake {
    pub fn new(config: &super::Config, base: &str, issues: &[Issue]) -> Result<Self> {
        let mut revisions = BTreeMap::new();
        for issue in issues {
            if config.exclusion(issue).is_none() {
                revisions.insert(issue.key(), issue.revision()?);
            }
        }
        Ok(Self {
            base: base.to_owned(),
            contract: config.digest.clone(),
            revisions,
        })
    }

    pub fn contains(&self, key: &str) -> bool {
        self.revisions.contains_key(key)
    }

    pub fn current(&self, key: &str, revision: &str, base: &str, contract: &str) -> bool {
        self.base == base
            && self.contract == contract
            && self.revisions.get(key).is_some_and(|r| r == revision)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    revision: String,
    route: String,
    owner: String,
    #[serde(default)]
    review_feedback: String,
}

impl Tracker {
    pub fn parse(raw: Option<toml::Value>) -> Result<Self> {
        let t: Self = raw
            .context("missing tracker settings")?
            .try_into()
            .map_err(|_| anyhow::anyhow!("invalid tracker settings"))?;
        match t.kind.as_str() {
            "file" => ensure!(
                t.file.as_ref().is_some_and(|p| p.is_absolute()) && t.linear_write.is_none(),
                "file tracker requires an absolute file"
            ),
            "linear" => {
                if let Some(write) = &t.linear_write {
                    write.validate()?;
                }
                ensure!(
                    t.project_slug.as_ref().is_some_and(|s| identifier(s))
                        && t.approval_file.as_ref().is_some_and(|p| p.is_absolute()),
                    "Linear requires a project_slug and a trusted approval_file"
                );
            }
            _ => bail!("expected a file or linear tracker"),
        }
        for states in [
            &t.required_labels,
            &t.active_states,
            &t.terminal_states,
            &t.parked_states,
        ]
        .into_iter()
        .flatten()
        {
            ensure!(
                !states.is_empty() && states.iter().all(|v| !v.trim().is_empty()),
                "invalid tracker filter"
            );
        }
        Ok(t)
    }

    pub fn exclusion(&self, issue: &Issue) -> Option<&'static str> {
        let state = issue.state.as_str();
        let in_set = |set: &Option<Names>, defaults: &[&str]| {
            set.as_ref()
                .map_or_else(|| defaults.contains(&state), |s| s.contains(state))
        };
        if in_set(
            &self.terminal_states,
            &["Done", "Closed", "Duplicate", "Canceled", "Cancelled"],
        ) {
            return Some("terminal");
        }
        if self
            .linear_write
            .as_ref()
            .is_some_and(|write| !write.owns(issue))
        {
            return Some("outside_team");
        }
        if let Some(record) = &issue.delivery
            && let Some(reason) = record.exclusion()
        {
            return Some(reason);
        }
        let own_review = issue.delivery.as_ref().is_some_and(|d| d.number.is_some())
            && self.linear_write.as_ref().map_or_else(
                || state == "Human Review",
                |w| issue.state_id.as_ref() == Some(&w.review_state_id),
            );
        if !own_review
            && (in_set(
                &self.parked_states,
                &["Needs Input", "Human Review", "Paused"],
            ) || !in_set(&self.active_states, &["Todo", "In Progress", "Rework"]))
        {
            return Some("ineligible_state");
        }
        if issue.claimed {
            return Some("human_claim");
        }
        if issue.existing_pr || !issue.pull_requests.is_empty() {
            return Some("existing_pr");
        }
        if issue.blocked_by.is_some() {
            return Some("blocked");
        }
        if !self.required_labels.as_ref().map_or_else(
            || issue.labels.contains("ryvz-ready"),
            |v| v.is_subset(&issue.labels),
        ) {
            return Some("missing_label");
        }
        if !issue.approved || issue.owner.trim().is_empty() || issue.report.trim().is_empty() {
            return Some("approval_required");
        }
        None
    }

    pub fn read(&self) -> Result<Vec<Issue>> {
        let mut issues: Vec<Issue> = match self.kind.as_str() {
            "file" => {
                let text = source::text(self.file.as_ref().context("missing tracker file")?)?;
                serde_json::from_str(&text)
                    .map_err(|_| anyhow::anyhow!("invalid tracker snapshot"))?
            }
            _ => self.linear()?,
        };
        Self::validate(&mut issues)?;
        Ok(issues)
    }

    fn validate(issues: &mut Vec<Issue>) -> Result<()> {
        ensure!(issues.len() <= 1000, "tracker snapshot too large");
        issues.sort_by_key(|i| {
            (
                if i.priority == 0 { u8::MAX } else { i.priority },
                i.created_at.clone(),
                i.key(),
            )
        });
        issues.dedup();
        let mut seen = Names::new();
        let mut tickets = Names::new();
        for issue in issues.iter() {
            ensure!(
                identifier(&issue.tenant)
                    && identifier(&issue.uuid)
                    && identifier(&issue.issue)
                    && seen.insert(issue.key())
                    && tickets.insert(issue.issue.clone())
                    && issue.owner.len() <= 128
                    && !issue.owner.chars().any(char::is_control)
                    && issue.blocked_by.as_deref().is_none_or(identifier)
                    && issue.pull_requests.len() <= 50
                    && issue.pull_requests.iter().all(|s| s.len() <= 2048)
                    && issue.report.len() <= 65536
                    && issue.review_feedback.len() <= 65536,
                "ambiguous or invalid issue identity or brief"
            );
            for field in [&issue.owner, &issue.report, &issue.review_feedback] {
                files::scan(field)?;
            }
        }
        Ok(())
    }

    // The pinned query has no mutation field. Refuse partial data or an
    // incomplete dependency list. A failed refresh never means an empty queue.
    fn linear(&self) -> Result<Vec<Issue>> {
        let approvals: BTreeMap<String, Approval> = serde_json::from_str(&source::text(
            self.approval_file.as_ref().context("missing approvals")?,
        )?)
        .map_err(|_| anyhow::anyhow!("invalid approval file"))?;
        let mut after = Value::Null;
        let mut issues = Vec::new();
        for _ in 0..20 {
            let body = json!({"query":include_str!("linear.graphql"),"variables":{"slug":self.project_slug,"after":after}});
            let page = self.request(&body)?;
            if let Some(write) = &self.linear_write {
                ensure!(
                    page["data"]["projects"]["nodes"][0]["id"] == write.project_id,
                    "Linear project does not match the reviewed write target"
                );
            }
            after = parse_page(&page, &approvals, &mut issues)?;
            if after.is_null() {
                return Ok(issues);
            }
        }
        bail!("incomplete Linear pagination")
    }

    fn request(&self, body: &Value) -> Result<Value> {
        let token = std::env::var(self.token_env.as_deref().unwrap_or("LINEAR_API_KEY"))
            .context("missing tracker credential")?;
        ensure!(
            !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()),
            "invalid tracker credential"
        );
        let mut packet = tempfile::NamedTempFile::new()?;
        serde_json::to_writer(&mut packet, body)?;
        packet.flush()?;
        let mut child = Command::new("/usr/bin/curl")
            .env_clear()
            .current_dir("/")
            .args([
                "--disable",
                "--silent",
                "--fail",
                "--proto",
                "=https",
                "--max-time",
                "15",
                "--max-filesize",
                "4194304",
                "--header",
                "@-",
                "--header",
                "Content-Type: application/json",
                "--data-binary",
            ])
            .arg(format!("@{}", packet.path().display()))
            .arg("https://api.linear.app/graphql")
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        writeln!(
            child.stdin.take().context("missing tracker pipe")?,
            "Authorization: {token}"
        )?;
        let output = child.wait_with_output()?;
        ensure!(output.status.success(), "Linear unavailable");
        let page: Value = serde_json::from_slice(&output.stdout)?;
        ensure!(
            page["errors"].is_null() && page["data"].is_object(),
            "incomplete Linear response"
        );
        Ok(page)
    }
}

fn string(row: &Value, key: &str) -> Result<String> {
    Ok(row[key]
        .as_str()
        .context("incomplete Linear response")?
        .to_owned())
}

fn nodes(connection: &Value) -> Result<&Vec<Value>> {
    ensure!(
        connection["pageInfo"]["hasNextPage"] == false,
        "incomplete Linear dependency list"
    );
    connection["nodes"]
        .as_array()
        .context("missing Linear nodes")
}

fn parse_page(
    page: &Value,
    approvals: &BTreeMap<String, Approval>,
    out: &mut Vec<Issue>,
) -> Result<Value> {
    ensure!(page["errors"].is_null(), "Linear query failed");
    let data = &page["data"];
    let tenant = string(&data["organization"], "id")?;
    let projects = data["projects"]["nodes"]
        .as_array()
        .context("missing project")?;
    ensure!(projects.len() == 1, "ambiguous Linear project");
    let connection = &projects[0]["issues"];
    for row in connection["nodes"]
        .as_array()
        .context("missing Linear issues")?
    {
        let uuid = string(row, "id")?;
        let approval = approvals.get(&format!("{tenant}/{uuid}"));
        let mut issue = Issue {
            tenant: tenant.clone(),
            uuid,
            issue: string(row, "identifier")?,
            state: string(&row["state"], "name")?,
            owner: approval.map_or_else(String::new, |a| a.owner.clone()),
            route: approval.map_or_else(String::new, |a| a.route.clone()),
            report: format!(
                "{}\n{}",
                string(row, "title")?,
                row["description"].as_str().unwrap_or_default()
            ),
            review_feedback: approval.map_or_else(String::new, |a| a.review_feedback.clone()),
            approved: false,
            labels: nodes(&row["labels"])?
                .iter()
                .map(|l| string(l, "name"))
                .collect::<Result<_>>()?,
            priority: row["priority"]
                .as_u64()
                .context("missing priority")?
                .try_into()?,
            created_at: string(row, "createdAt")?,
            blocked_by: None,
            claimed: !row["assignee"].is_null(),
            existing_pr: false,
            pull_requests: nodes(&row["attachments"])?
                .iter()
                .map(|a| string(a, "url"))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .filter(|url| url.contains("/pull/"))
                .collect(),
            delivery: None,
            previous: None,
            project_id: projects[0]["id"].as_str().map(String::from),
            team_id: row["team"]["id"].as_str().map(String::from),
            state_id: row["state"]["id"].as_str().map(String::from),
        };
        for link in nodes(&row["inverseRelations"])? {
            if string(link, "type")? == "blocks"
                && !matches!(
                    link["issue"]["state"]["type"].as_str(),
                    Some("completed" | "canceled")
                )
            {
                issue.blocked_by = Some(string(&link["issue"], "identifier")?);
            }
        }
        let revision = issue.revision()?;
        issue.approved = approval.is_some_and(|a| a.revision == revision);
        out.push(issue);
    }
    let info = &connection["pageInfo"];
    match info["hasNextPage"].as_bool() {
        Some(false) => Ok(Value::Null),
        Some(true) => Ok(json!(string(info, "endCursor")?)),
        None => bail!("missing Linear page information"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_accepts_only_complete_pages_and_matching_approvals() -> Result<()> {
        let empty = json!({"pageInfo":{"hasNextPage":false},"nodes":[]});
        let mut page = json!({"data":{"organization":{"id":"tenant"},"projects":{"nodes":[{"issues":{
            "pageInfo":{"hasNextPage":true,"endCursor":"next"},
            "nodes":[{"id":"id","identifier":"EX-1","title":"Title","description":"Details",
                "state":{"name":"Todo"},"priority":0,"createdAt":"2026-01-01","assignee":null,
                "labels":{"pageInfo":{"hasNextPage":false},"nodes":[{"name":"ryvz-ready"}]},
                "attachments":empty,"inverseRelations":empty}]
        }}]}}});
        let mut approvals = BTreeMap::from([(
            "tenant/id".into(),
            Approval {
                revision: String::new(),
                owner: "Web".into(),
                route: "chart".into(),
                review_feedback: String::new(),
            },
        )]);
        let mut issues = Vec::new();
        assert_eq!(parse_page(&page, &approvals, &mut issues)?, "next");
        assert!(!issues[0].approved);
        approvals.get_mut("tenant/id").unwrap().revision = issues[0].revision()?;
        parse_page(&page, &approvals, &mut issues)?;
        assert!(issues[1].approved);
        let row = &mut page["data"]["projects"]["nodes"][0]["issues"]["nodes"][0];
        row["description"] = json!("Updated brief");
        row["attachments"]["nodes"] = json!([{"url":"https://example.invalid/repo/pull/42"}]);
        row["inverseRelations"]["nodes"] =
            json!([{"type":"blocks","issue":{"state":{"type":"started"},"identifier":"EX-2"}}]);
        parse_page(&page, &approvals, &mut issues)?;
        assert!(!issues[2].approved && !issues[2].pull_requests.is_empty());
        assert_eq!(issues[2].blocked_by.as_deref(), Some("EX-2"));
        page["data"]["projects"]["nodes"][0]["issues"]["nodes"][0]["labels"]["pageInfo"]["hasNextPage"] =
            json!(true);
        assert!(parse_page(&page, &approvals, &mut issues).is_err());
        page["errors"] = json!([{"message":"partial result"}]);
        assert!(parse_page(&page, &approvals, &mut issues).is_err());
        Ok(())
    }
}
