//! One read-only source of issue intent. Keep the token and raw brief in the parent.

use {
    crate::{config::Names, hash, rules::files, source},
    anyhow::{Context, Result, bail, ensure},
    serde::Deserialize,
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
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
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

    pub fn revision(&self) -> Result<String> {
        Ok(hash::hash_bytes(&serde_json::to_vec(&(
            self.key(),
            &self.route,
            &self.report,
            &self.review_feedback,
        ))?))
    }
}

#[derive(Deserialize)]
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
                t.file.as_ref().is_some_and(|p| p.is_absolute()),
                "file tracker requires an absolute file"
            ),
            "linear" => {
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
        if in_set(
            &self.parked_states,
            &["Needs Input", "Human Review", "Paused"],
        ) || !in_set(&self.active_states, &["Todo", "In Progress", "Rework"])
        {
            return Some("ineligible_state");
        }
        if issue.claimed {
            return Some("human_claim");
        }
        if issue.existing_pr {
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
        for issue in &issues {
            ensure!(
                identifier(&issue.tenant)
                    && identifier(&issue.uuid)
                    && identifier(&issue.issue)
                    && seen.insert(issue.key())
                    && tickets.insert(issue.issue.clone())
                    && issue.owner.len() <= 128
                    && !issue.owner.chars().any(char::is_control)
                    && issue.blocked_by.as_deref().is_none_or(identifier)
                    && issue.report.len() <= 65536
                    && issue.review_feedback.len() <= 65536,
                "ambiguous or invalid issue identity or brief"
            );
            for field in [&issue.owner, &issue.report, &issue.review_feedback] {
                files::scan(field)?;
            }
        }
        Ok(issues)
    }

    // The pinned query has no mutation field. Refuse partial data or an
    // incomplete dependency list. A failed refresh never means an empty queue.
    fn linear(&self) -> Result<Vec<Issue>> {
        let approvals: BTreeMap<String, Approval> = serde_json::from_str(&source::text(
            self.approval_file.as_ref().context("missing approvals")?,
        )?)
        .map_err(|_| anyhow::anyhow!("invalid approval file"))?;
        let token = std::env::var(self.token_env.as_deref().unwrap_or("LINEAR_API_KEY"))
            .context("missing tracker credential")?;
        ensure!(
            !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()),
            "invalid tracker credential"
        );
        let mut after = Value::Null;
        let mut issues = Vec::new();
        for _ in 0..20 {
            let body = json!({"query":include_str!("linear.graphql"),"variables":{"slug":self.project_slug,"after":after}});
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
                .arg(serde_json::to_string(&body)?)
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
            after = parse_page(&page, &approvals, &mut issues)?;
            if after.is_null() {
                return Ok(issues);
            }
        }
        bail!("incomplete Linear pagination")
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
            existing_pr: nodes(&row["attachments"])?
                .iter()
                .any(|a| a["url"].as_str().is_none_or(|url| url.contains("/pull/"))),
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
