//! Only the host accepts an operator brief or synchronizes a verified PR.
//! Stable caller IDs and one status comment make lost replies recoverable.

use {
    super::*,
    std::{
        fs::{File, OpenOptions},
        os::unix::fs::OpenOptionsExt,
        path::Path,
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LinearWrite {
    team_id: String,
    pub project_id: String,
    label_ids: Names,
    todo_state_id: String,
    in_progress_state_id: Option<String>,
    pub review_state_id: String,
    rework_state_id: String,
    done_state_id: String,
}

fn uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
            }
        })
}

impl LinearWrite {
    pub fn validate(&self) -> Result<()> {
        let states = [
            &self.todo_state_id,
            &self.review_state_id,
            &self.rework_state_id,
            &self.done_state_id,
        ];
        ensure!(
            uuid(&self.project_id)
                && uuid(&self.team_id)
                && self
                    .in_progress_state_id
                    .as_ref()
                    .is_none_or(|s| uuid(s) && !states.contains(&s))
                && !self.label_ids.is_empty()
                && self.label_ids.iter().all(|s| uuid(s))
                && states.iter().all(|s| uuid(s))
                && states
                    .into_iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == 4,
            "Linear writes require reviewed project, team, label and four distinct state UUIDs"
        );
        Ok(())
    }

    pub fn owns(&self, issue: &Issue) -> bool {
        issue.team_id.as_ref() == Some(&self.team_id)
            && issue.project_id.as_ref() == Some(&self.project_id)
    }
}

fn lock(path: &Path) -> Result<File> {
    let name = path
        .file_name()
        .context("missing tracker filename")?
        .to_string_lossy();
    let guard = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path.with_file_name(format!(".{name}.ryvz-lock")))?;
    guard
        .try_lock()
        .context("another tracker write is in progress")?;
    Ok(guard)
}

fn replace(path: &Path, data: &impl Serialize) -> Result<()> {
    let parent = path.parent().context("missing tracker directory")?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut tmp, data)?;
    writeln!(tmp)?;
    ensure!(
        tmp.as_file().metadata()?.len() <= 4_194_304,
        "tracker snapshot too large"
    );
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

impl Tracker {
    pub fn submit(&self, id: &str, owner: &str, route: &str, brief: &str) -> Result<Value> {
        let text = brief.trim().replace("\r\n", "\n");
        ensure!(
            identifier(id)
                && !owner.trim().is_empty()
                && owner.len() <= 128
                && !owner.chars().any(char::is_control)
                && !text.is_empty()
                && text.len() < 65_536,
            "expected a valid ticket ID, owner and nonempty brief under 64 KiB"
        );
        files::scan(owner)?;
        files::scan(&text)?;
        let issue = if self.kind == "file" {
            let path = self.file.as_deref().context("missing tracker file")?;
            let _guard = lock(path)?;
            let mut rows = if source::exists(path)? {
                self.read()?
            } else {
                Vec::new()
            };
            let submitted: Issue = serde_json::from_value(json!({
                "tenant":"local","uuid":id,"issue":id,"state":"Todo",
                "owner":owner,"route":route,"report":text,"approved":true,
                "labels":self.required_labels.as_ref().map_or_else(||json!(["ryvz-ready"]), |v|json!(v)),
            }))?;
            if let Some(old) = rows
                .iter()
                .find(|row| row.issue == id || row.key() == submitted.key())
            {
                ensure!(
                    old.same_assignment(&submitted) && old.approved,
                    "ticket ID already used or revoked"
                );
                old.clone()
            } else {
                ensure!(
                    self.exclusion(&submitted).is_none(),
                    "Todo is not an active state"
                );
                rows.push(submitted.clone());
                Self::validate(&mut rows)?;
                replace(path, &rows)?;
                submitted
            }
        } else {
            self.create_linear(id, owner, route, &text)?
        };
        Ok(
            json!({"schema":"work.submitted.v1","identity":issue.key(),"issue":issue.issue,
            "route":issue.route,"revision":issue.revision()?}),
        )
    }

    fn create_linear(&self, id: &str, owner: &str, route: &str, text: &str) -> Result<Issue> {
        let write = self
            .linear_write
            .as_ref()
            .context("Linear writes disabled")?;
        ensure!(uuid(id), "use a stable lowercase Linear issue UUID");
        let (title, description) = text.split_once('\n').unwrap_or((text, ""));
        ensure!(
            title.len() <= 255 && !title.chars().any(char::is_control),
            "invalid Linear title"
        );
        let path = self.approval_file.as_deref().context("missing approvals")?;
        let _guard = lock(path)?;
        let lookup =
            || -> Result<Option<Issue>> { Ok(self.read()?.into_iter().find(|row| row.uuid == id)) };
        let mut row = if let Some(row) = lookup()? {
            row
        } else {
            let result = self.request(&json!({
                "query":"mutation Submit($input:IssueCreateInput!){issueCreate(input:$input){success issue{id}}}",
                "variables":{"input":{"id":id,"teamId":write.team_id,"projectId":write.project_id,
                    "labelIds":write.label_ids,"stateId":write.todo_state_id,"title":title,
                    "description":description,"useDefaultTemplate":false}}
            }))?;
            ensure!(
                result["data"]["issueCreate"]["success"] == true
                    && result["data"]["issueCreate"]["issue"]["id"] == id,
                "Linear submission unconfirmed"
            );
            lookup()?.context("new ticket not visible yet. Retry with the same ID")?
        };
        ensure!(
            write.owns(&row) && row.report == format!("{title}\n{description}"),
            "ticket does not match the reviewed brief, team or project"
        );
        let mut approvals: BTreeMap<String, Approval> = serde_json::from_str(&source::text(path)?)?;
        if let std::collections::btree_map::Entry::Vacant(entry) = approvals.entry(row.key()) {
            ensure!(
                row.state_id.as_ref() == Some(&write.todo_state_id),
                "unexpected initial Linear state"
            );
            row.owner = owner.into();
            row.route = route.into();
            row.approved = true;
            ensure!(
                self.exclusion(&row).is_none(),
                "new Linear issue is not eligible"
            );
            entry.insert(Approval {
                owner: owner.into(),
                route: route.into(),
                revision: row.revision()?,
                review_feedback: String::new(),
            });
            replace(path, &approvals)?;
        } else {
            ensure!(
                row.approved && row.owner == owner && row.route == route,
                "approval differs from this assignment"
            );
        }
        Ok(row)
    }

    // Only operate on the exact raw record just re-authorized by the delivery owner.
    pub fn sync(&self, current: &Issue, url: &str, head: &str, phase: &str) -> Result<()> {
        if self.kind == "file" {
            let path = self.file.as_deref().context("missing tracker file")?;
            let _guard = lock(path)?;
            let mut rows = self.read()?;
            let row = rows
                .iter_mut()
                .find(|row| row.key() == current.key())
                .context("ticket missing")?;
            ensure!(row == current, "concurrent tracker update");
            row.pull_requests.insert(url.into());
            row.state = match phase {
                "merged" => "Done",
                "closed" => "Closed",
                "rework" => "Rework",
                _ => "Human Review",
            }
            .into();
            if row != current {
                replace(path, &rows)?;
            }
        } else if let Some(write) = &self.linear_write {
            ensure!(
                write.owns(current),
                "outside the reviewed Linear team or project"
            );
            let state = match phase {
                "merged" => &write.done_state_id,
                "rework" => &write.rework_state_id,
                _ => &write.review_state_id,
            };
            let body = format!(
                "ryvz · {} · {}\n\n{url}\n\n{phase} at {head}\n\n{}",
                current.issue,
                current.route,
                super::super::status::next(phase)
            );
            self.comment(current, &body)?;
            if phase != "closed" && current.state_id.as_ref() != Some(state) {
                self.move_issue(current, state)?;
            }
        }
        Ok(())
    }

    pub fn reports_progress(&self) -> bool {
        self.linear_write.is_some()
    }

    pub fn progress(&self, current: &Issue, body: &str, started: bool) -> Result<()> {
        let write = self
            .linear_write
            .as_ref()
            .context("Linear writes disabled")?;
        ensure!(
            write.owns(current),
            "outside the reviewed Linear team or project"
        );
        self.comment(current, body)?;
        if started
            && current.state_id.as_ref() == Some(&write.todo_state_id)
            && let Some(state) = &write.in_progress_state_id
        {
            self.move_issue(current, state)?;
        }
        Ok(())
    }

    fn move_issue(&self, current: &Issue, state: &str) -> Result<()> {
        ensure!(
            self.read()?.iter().any(|issue| issue == current),
            "Linear assignment or state changed during write-back"
        );
        let result = self.request(&json!({
                    "query":"mutation Move($id:String!,$state:String!){issueUpdate(id:$id,input:{stateId:$state}){success issue{id state{id}}}}",
                    "variables":{"id":current.uuid,"state":state}
                }))?;
        let updated = &result["data"]["issueUpdate"];
        ensure!(
            updated["success"] == true
                && updated["issue"]["id"] == current.uuid
                && updated["issue"]["state"]["id"] == state,
            "Linear transition unconfirmed"
        );
        Ok(())
    }

    fn comment(&self, current: &Issue, body: &str) -> Result<()> {
        let seed = hash::hash_bytes(format!("ryvz/status/{}", current.key()).as_bytes());
        let id = format!(
            "{}-{}-5{}-8{}-{}",
            &seed[7..15],
            &seed[15..19],
            &seed[20..23],
            &seed[24..27],
            &seed[27..39]
        );
        let result = self.request(&json!({
            "query":"query Status($id:ID!){viewer{id} comments(first:2,filter:{id:{eq:$id}}){pageInfo{hasNextPage} nodes{id body user{id} issue{id}}}}",
            "variables":{"id":id}
        }))?;
        let data = &result["data"];
        let (query, field) = match nodes(&data["comments"])?.as_slice() {
            [] => (
                "mutation Post($id:String!,$issue:String!,$body:String!){commentCreate(input:{id:$id,issueId:$issue,body:$body}){success comment{id}}}",
                "commentCreate",
            ),
            [row] => {
                ensure!(
                    row["id"] == id
                        && row["issue"]["id"] == current.uuid
                        && row["user"]["id"].is_string()
                        && row["user"]["id"] == data["viewer"]["id"],
                    "unknown status comment owner"
                );
                if row["body"] == body {
                    return Ok(());
                }
                (
                    "mutation Edit($id:String!,$body:String!){commentUpdate(id:$id,input:{body:$body}){success comment{id}}}",
                    "commentUpdate",
                )
            }
            _ => bail!("ambiguous Linear status comment"),
        };
        let result = self.request(
            &json!({"query":query,"variables":{"id":id,"issue":current.uuid,"body":body}}),
        )?;
        ensure!(
            result["data"][field]["success"] == true
                && result["data"][field]["comment"]["id"] == id,
            "Linear status update unconfirmed"
        );
        Ok(())
    }
}
