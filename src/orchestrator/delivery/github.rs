//! GitHub is authoritative for branch ownership, checks and review decisions.
//! All payloads use stdin. The publication credential stays out of dispatchers.

use {
    super::*,
    crate::{execution::process, rules::files},
    anyhow::bail,
    std::{
        process::{Command, Stdio},
        time::Duration,
    },
};

const OPEN: &str = "mutation Open($input:CreatePullRequestInput!){createPullRequest(input:$input){pullRequest{number headRefOid}}}";
const READY: &str = "mutation Ready($id:ID!){markPullRequestReadyForReview(input:{pullRequestId:$id}){pullRequest{id}}}";
const DRAFT: &str = "mutation Draft($id:ID!){convertPullRequestToDraft(input:{pullRequestId:$id}){pullRequest{id}}}";
const MERGE: &str = "mutation Merge($id:ID!,$head:GitObjectID!){mergePullRequest(input:{pullRequestId:$id,expectedHeadOid:$head,mergeMethod:SQUASH}){pullRequest{id state}}}";

impl Settings {
    fn credential(&self, command: &mut Command) -> Result<()> {
        let token = std::env::var(self.token_env.as_deref().unwrap_or("GH_TOKEN"))
            .context("missing GitHub credential")?;
        ensure!(
            !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()),
            "invalid GitHub credential"
        );
        command
            .env("GH_TOKEN", token)
            .env("GH_HOST", "github.com")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1")
            .stderr(Stdio::null());
        Ok(())
    }

    fn api(&self, query: &str, variables: Value) -> Result<Value> {
        let mut cmd = Command::new(&self.github_cli);
        let home = tempfile::tempdir()?;
        cmd.env_clear()
            .env("PATH", "/usr/bin")
            .env("HOME", home.path())
            .current_dir("/")
            .args(["api", "graphql", "--hostname", "github.com", "--input", "-"]);
        self.credential(&mut cmd)?;
        let packet = json!({"query":query,"variables":variables});
        let mut response: Value = serde_json::from_reader(process::invoke(
            cmd,
            &packet,
            Duration::from_secs(30),
            4_194_304,
        )?)?;
        ensure!(
            response["errors"].is_null() && response["data"].is_object(),
            "incomplete GitHub response"
        );
        Ok(response["data"].take())
    }

    fn push(&self, config: &Config, delivery: &Journal, head: &str) -> Result<()> {
        let reference = format!("refs/heads/{}", delivery.branch);
        let expected = delivery.published.as_deref().unwrap_or("");
        let parent = if expected.is_empty() {
            &delivery.base
        } else {
            expected
        };
        // Require an exact first parent locally, then compare-and-swap the remote
        // ref. The empty expectation permits creation only. Never rewrite history.
        let result = workspace::git(&config.checkout)
            .args(["rev-parse", "--verify", &format!("{head}^")])
            .output()?;
        ensure!(
            result.status.success() && String::from_utf8(result.stdout)?.trim() == parent,
            "non-fast-forward candidate"
        );
        let mut cmd = workspace::git(&config.checkout);
        let home = tempfile::tempdir()?;
        cmd.env("HOME", home.path()).args([
            "-c",
            "credential.helper=",
            "-c",
            &format!(
                "credential.https://github.com.helper=!{} auth git-credential",
                self.github_cli.display()
            ),
            "-c",
            "http.followRedirects=false",
            "push",
            "--porcelain",
            "--no-follow-tags",
            "--recurse-submodules=no",
            &format!("--force-with-lease={reference}:{expected}"),
            &format!("https://github.com/{}.git", config.repository),
            &format!("{head}:{reference}"),
        ]);
        self.credential(&mut cmd)?;
        process::invoke(cmd, &Value::Null, Duration::from_secs(60), 1_048_576)?;
        Ok(())
    }
}

fn nodes(value: &Value) -> Result<&[Value]> {
    ensure!(
        value["pageInfo"]["hasNextPage"] == false,
        "incomplete remote decision"
    );
    Ok(value["nodes"]
        .as_array()
        .context("missing remote decision")?)
}

fn number(pr: &Value) -> Result<i64> {
    pr["number"]
        .as_i64()
        .filter(|n| *n > 0)
        .context("invalid PR number")
}

enum Decision {
    Hold(&'static str),
    Ready,
    Draft,
    Rework(String, String),
    Merge,
}

impl Task {
    fn decide(&self, options: &Settings, repo: &Value, pr: &Value) -> Result<Decision> {
        use Decision::{Draft, Hold, Ready, Rework};
        let draft = pr["isDraft"].as_bool().context("unknown draft state")?;
        let mut approved = false;
        let mut changes = std::collections::BTreeMap::new();
        for row in nodes(&pr["latestOpinionatedReviews"])? {
            if row["commit"]["oid"] != self.head
                || row["authorCanPushToRepository"] != true
                || row["author"]["login"] == pr["author"]["login"]
            {
                continue;
            }
            let login = row["author"]["login"]
                .as_str()
                .context("missing reviewer")?;
            let trusted = options
                .reviewers
                .iter()
                .any(|name| name.eq_ignore_ascii_case(login));
            if row["state"] == "CHANGES_REQUESTED" {
                if !trusted {
                    return Ok(Hold("changes_requested"));
                }
                let body = row["body"].as_str().unwrap_or("").trim();
                if body.is_empty() || body.len() > 8192 || files::scan(body).is_err() {
                    return Ok(Hold("needs_feedback"));
                }
                changes.insert(row["id"].as_str().context("missing review ID")?, body);
            } else if trusted && row["state"] == "APPROVED" {
                approved = true;
            }
        }
        if !changes.is_empty() {
            if self.journal.rounds >= options.max_review_rounds.unwrap_or(2) {
                return Ok(Hold("review_limit"));
            }
            let feedback = changes.values().copied().collect::<Vec<_>>().join("\n\n");
            let id = hash::hash_bytes(&serde_json::to_vec(&changes)?);
            if feedback.len() > 8192
                || self.journal.review.as_ref() == Some(&id)
                || self.issue.review_feedback == feedback
            {
                return Ok(Hold("needs_feedback"));
            }
            if !draft {
                return Ok(Draft);
            }
            return Ok(Rework(id, feedback));
        }
        match repo["head"]["target"]["statusCheckRollup"]["state"].as_str() {
            Some("SUCCESS") => {}
            Some("ERROR" | "FAILURE") => return Ok(Hold("checks_failed")),
            _ => return Ok(Hold("waiting_checks")),
        }
        if draft {
            return Ok(Ready);
        }
        if options.merge == Merge::Manual {
            return Ok(Hold("waiting_merge"));
        }
        let rule = &repo["base"]["branchProtectionRule"];
        if rule["requiresStatusChecks"] != true
            || rule["requiresStrictStatusChecks"] != true
            || rule["isAdminEnforced"] != true
            || pr["viewerCanMergeAsAdmin"] != false
            || rule["requiredStatusCheckContexts"]
                .as_array()
                .is_none_or(Vec::is_empty)
        {
            return Ok(Hold("protection_required"));
        }
        let decision = pr["reviewDecision"].as_str();
        if pr.get("reviewDecision").is_none()
            || (rule["requiresApprovingReviews"] != false && decision != Some("APPROVED"))
            || options.merge == Merge::Review
                && (!approved
                    || decision != Some("APPROVED")
                    || rule["requiresApprovingReviews"] != true
                    || rule["requiredApprovingReviewCount"].as_u64().unwrap_or(0) == 0)
            || decision.is_some_and(|v| v != "APPROVED")
        {
            return Ok(Hold("waiting_review"));
        }
        if pr["mergeStateStatus"] != "CLEAN" || pr["mergeable"] != "MERGEABLE" {
            return Ok(Hold("merge_blocked"));
        }
        Ok(Decision::Merge)
    }

    fn sync(
        &mut self,
        config: &Config,
        stop: &AtomicBool,
        phase: &'static str,
    ) -> Result<&'static str> {
        let stamp = format!("{phase}/{}", self.head);
        if self.journal.synced.as_ref() != Some(&stamp) {
            let raw = self.authorized(config, stop)?;
            config.tracker.sync(
                &raw,
                &self.journal.url().context("missing PR")?,
                &self.head,
                phase,
            )?;
            self.journal.synced = Some(stamp);
        }
        Ok(phase)
    }

    pub(super) fn advance(&mut self, config: &Config, stop: &AtomicBool) -> Result<&'static str> {
        let options = config.delivery.as_ref().context("delivery disabled")?;
        let (owner, repo) = config
            .repository
            .split_once('/')
            .context("invalid repository")?;
        let data = options.api(
            include_str!("github.graphql"),
            json!({
                "owner":owner,"repo":repo,"base":format!("refs/heads/{}",options.base),
                "ref":format!("refs/heads/{}",self.journal.branch),"branch":self.journal.branch
            }),
        )?;
        let repo = &data["repository"];
        let viewer = data["viewer"]["login"]
            .as_str()
            .context("missing GitHub viewer")?;
        ensure!(
            repo["nameWithOwner"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(&config.repository))
                && repo["id"].is_string()
                && repo.get("head").is_some(),
            "unverified repository"
        );
        let observed = repo["head"]["target"]["oid"].as_str();
        let discovery = config.exclusion(&self.issue).is_some();
        let marker = format!(
            "<!-- ryvz {} {} -->",
            self.journal.branch, self.journal.assignment
        );
        let pr = match nodes(&repo["pullRequests"])? {
            [] if self.journal.number.is_none() && !discovery => None,
            [pr] if pr["author"]["login"] == viewer
                && pr["headRepository"]["id"] == repo["id"]
                && pr["headRefName"] == self.journal.branch
                && pr["baseRefName"] == options.base
                && pr["body"]
                    .as_str()
                    .is_some_and(|text| text.contains(&marker))
                && pr["id"].is_string()
                && self.journal.number.is_none_or(|n| pr["number"] == n) =>
            {
                let published = pr["headRefOid"]
                    .as_str()
                    .context("missing pull request head")?;
                if published != self.head && Some(published) != self.journal.published.as_deref() {
                    return Ok("foreign_head");
                }
                self.journal.number = Some(number(pr)?);
                if discovery {
                    return Ok("linked");
                }
                if matches!(pr["state"].as_str(), Some("MERGED" | "CLOSED")) {
                    if published != self.head {
                        return Ok("foreign_head");
                    }
                    self.journal.published = Some(published.into());
                    return self.sync(
                        config,
                        stop,
                        if pr["state"] == "MERGED" {
                            "merged"
                        } else {
                            "closed"
                        },
                    );
                }
                if pr["state"] != "OPEN"
                    || observed != Some(published)
                    || !pr["autoMergeRequest"].is_null()
                    || pr["isInMergeQueue"] != false
                {
                    return Ok("remote_conflict");
                }
                Some(pr)
            }
            _ => return Ok("remote_conflict"),
        };
        if repo["base"]["target"]["oid"] != self.journal.base {
            return Ok("base_changed");
        }
        if observed != Some(&self.head) {
            if observed != self.journal.published.as_deref()
                || (observed.is_some() && pr.is_none())
                || (!repo["head"].is_null() && observed.is_none())
            {
                return Ok("foreign_head");
            }
            if let Some(old) = observed {
                let diff = workspace::git(&config.checkout)
                    .args(["diff", "--quiet", old, &self.head, "--"])
                    .status()?;
                if diff.success() {
                    return Ok("unchanged_candidate");
                }
                ensure!(diff.code() == Some(1), "invalid change");
            }
            self.authorized(config, stop)?;
            let project = workspace::prepare(config, &self.issue, &self.journal.base)?;
            ensure!(
                project.candidate(config, &self.snapshot, observed)? == self.head,
                "outbox candidate changed"
            );
            self.authorized(config, stop)?;
            options.push(config, &self.journal, &self.head)?;
            self.journal.published = Some(self.head.clone());
            return Ok("pushed");
        }
        self.journal.published = Some(self.head.clone());
        let Some(pr) = pr else {
            self.authorized(config, stop)?;
            let created = options.api(OPEN,json!({"input":{
                "repositoryId":repo["id"], "baseRefName":options.base, "headRefName":self.journal.branch,
                "draft":true, "title":format!("{} · checked change",self.issue.issue),
                "body":format!("{}\n\nChecked Flow for {}. Review the current head and CI before merging.",marker,self.issue.issue)
            }}))?;
            let pr = &created["createPullRequest"]["pullRequest"];
            ensure!(pr["headRefOid"] == self.head, "unconfirmed PR creation");
            self.journal.number = Some(number(pr)?);
            return Ok("draft");
        };
        let decision = self.decide(options, repo, pr)?;
        match decision {
            Decision::Hold(phase) => self.sync(config, stop, phase),
            Decision::Rework(id, feedback) => {
                self.sync(config, stop, "rework")?;
                self.journal.rounds += 1;
                self.journal.spent_before_round = self.launches;
                self.journal.review = Some(id);
                self.journal.feedback = Some(feedback);
                Ok("rework")
            }
            Decision::Ready | Decision::Draft | Decision::Merge => {
                let (query, field, phase) = match decision {
                    Decision::Ready => (READY, "markPullRequestReadyForReview", "ready"),
                    Decision::Draft => (DRAFT, "convertPullRequestToDraft", "draft"),
                    _ => (MERGE, "mergePullRequest", "merging"),
                };
                self.authorized(config, stop)?;
                let result = options.api(query, json!({"id":pr["id"],"head":self.head}))?;
                if result[field]["pullRequest"]["id"] != pr["id"] {
                    bail!("unconfirmed GitHub mutation");
                }
                Ok(phase)
            }
        }
    }
}
