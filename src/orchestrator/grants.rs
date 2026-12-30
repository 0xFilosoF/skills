//! A launch is debited before authorization leaves the supervisor. Duplicate
//! requests recover a decision only for the identical, still-live invocation.

use {
    super::{config::Config, db::Db, job::Event, now, workspace::Project},
    crate::{hash, lock},
    anyhow::{Context, Result, ensure},
    sqlx::{Connection, Row},
};

impl Event {
    pub fn validate(&self, project: &Project) -> Result<()> {
        let graph = &project.plan.graph;
        let node = &graph["graph"][&self.task];
        ensure!(
            lock::checksum(&self.fingerprint)
                && self.policy == project.plan.policy
                && self
                    .invocation
                    .strip_prefix(&format!("{}-", self.task))
                    .is_some_and(|s| s.parse::<u8>().is_ok_and(|v| v > 0)),
            "invalid invocation or policy"
        );
        ensure!(
            if self.outcome == "returned" {
                self.defect.as_deref().is_some_and(lock::checksum)
            } else {
                self.defect.is_none()
            },
            "invalid outcome fingerprint"
        );
        match node["kind"].as_str() {
            Some("task") => ensure!(
                graph["drivers"][&self.task] == self.profile
                    && node["role"].as_str() == self.role.as_deref(),
                "unapproved driver or role"
            ),
            Some("check") => ensure!(
                self.role.is_none()
                    && self.profile["agent"] == "checker"
                    && self.profile["profile_digest"].as_str() == project.plan.checker.as_deref(),
                "unapproved checker"
            ),
            _ => anyhow::bail!("unknown managed step"),
        }
        Ok(())
    }

    pub fn digest(&self) -> Result<String> {
        Ok(hash::hash_bytes(&serde_json::to_vec(&(
            self.generation,
            &self.invocation,
            &self.task,
            &self.role,
            &self.profile,
            &self.policy,
            &self.fingerprint,
        ))?))
    }
}

impl Db {
    pub async fn dispatcher(&mut self, key: &str, generation: i64, pid: u32) -> Result<()> {
        let updated=sqlx::query("UPDATE execution SET state='running',pid=? WHERE identity=? AND generation=? AND state='starting'")
            .bind(pid).bind(key).bind(generation).execute(&mut self.0).await?;
        ensure!(updated.rows_affected() == 1, "stale worker");
        self.event(key, "dispatcher_started", None, None, None)
            .await
    }

    pub async fn request(&mut self, key: &str, event: &Event, expires: i64) -> Result<String> {
        let fingerprint = event.digest()?;
        let hash = hash::hash_bytes(&serde_json::to_vec(&(key, &fingerprint, expires))?);
        let id = format!("req-{}", &hash[7..31]);
        let updated=sqlx::query("INSERT INTO approval(request,execution_id,fingerprint,task,expires,state)
            SELECT ?,id,?,?,?,'pending' FROM execution WHERE identity=? AND generation=? AND state='running'")
            .bind(&id).bind(&fingerprint).bind(&event.task).bind(expires).bind(key).bind(event.generation)
            .execute(&mut self.0).await?;
        ensure!(updated.rows_affected() == 1, "stale approval request");
        self.state(key, "approval_required", None).await?;
        Ok(id)
    }

    pub async fn grant(
        &mut self,
        config: &Config,
        key: &str,
        event: &Event,
        approval: Option<(&str, u32)>,
    ) -> Result<Option<&'static str>> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let owner = sqlx::query("SELECT e.id,i.route,i.launches,i.launch_limit,i.contract,i.repeats FROM execution e JOIN issue i ON i.identity=e.identity
            WHERE e.identity=? AND e.generation=? AND i.generation=e.generation AND e.state='running'
            AND i.paused=0 AND i.canceled=0 AND EXISTS (SELECT 1 FROM reservation WHERE execution_id=e.id)")
            .bind(key).bind(event.generation).fetch_optional(&mut *tx).await?.context("generation no longer owns this issue")?;
        let id: i64 = owner.get("id");
        ensure!(
            owner.get::<&str, _>("contract") == config.digest,
            "host contract changed"
        );
        let route = config
            .host
            .routes
            .get(owner.get::<&str, _>("route"))
            .context("unknown route")?;
        let scopes = sqlx::query_scalar::<_, String>(
            "SELECT scope FROM reservation WHERE execution_id=? AND repository=?",
        )
        .bind(id)
        .bind(&config.repository)
        .fetch_all(&mut *tx)
        .await?;
        ensure!(
            super::db::scopes(route)
                .iter()
                .eq(scopes.iter().collect::<std::collections::BTreeSet<_>>()),
            "incomplete reservations"
        );
        let body = event.digest()?;
        if let Some(record) = sqlx::query(
            "SELECT request_fingerprint,decision,started,outcome FROM invocation
            WHERE execution_id=? AND invocation_id=?",
        )
        .bind(id)
        .bind(&event.invocation)
        .fetch_optional(&mut *tx)
        .await?
        {
            ensure!(
                record.get::<String, _>("request_fingerprint") == body
                    && record.get::<Option<i64>, _>("started").is_none()
                    && record.get::<Option<String>, _>("outcome").is_none(),
                "invocation was changed or already used"
            );
            return Ok((record.get::<String, _>("decision") != "granted").then_some("denied"));
        }
        if route.approval_tasks.contains(&event.task) {
            let (request, actor) = approval.context("approval_required")?;
            let result = sqlx::query(
                "UPDATE approval SET state='consumed',actor=? WHERE request=? AND execution_id=?
                AND fingerprint=? AND state='pending' AND expires>?",
            )
            .bind(actor)
            .bind(request)
            .bind(id)
            .bind(&body)
            .bind(now())
            .execute(&mut *tx)
            .await?;
            ensure!(
                result.rows_affected() == 1,
                "approval expired or already used"
            );
        }
        let charge = route.implementation_task.as_ref() == Some(&event.task);
        let denial = if owner.get::<i64, _>("repeats") >= 2 {
            Some("repeated_failure")
        } else if charge && owner.get::<i64, _>("launches") >= owner.get::<i64, _>("launch_limit") {
            Some("candidate_limit")
        } else {
            None
        };
        let denied = denial.is_some();
        sqlx::query("INSERT INTO invocation(execution_id,invocation_id,request_fingerprint,task,role,agent,version,mode,profile,policy,decision,charged)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(id).bind(&event.invocation).bind(body).bind(&event.task).bind(&event.role)
            .bind(event.profile["agent"].as_str()).bind(event.profile["version"].as_str())
            .bind(event.profile["mode"].as_str()).bind(event.profile["profile_digest"].as_str()).bind(&event.policy)
            .bind(if denied {"denied"} else {"granted"}).bind(charge && !denied).execute(&mut *tx).await?;
        if charge && !denied {
            sqlx::query("UPDATE issue SET launches=launches+1 WHERE identity=?")
                .bind(key)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.event(
            key,
            if denied { "denied" } else { "granted" },
            Some(&event.task),
            approval.map(|(_, actor)| actor),
            None,
        )
        .await?;
        Ok(denial)
    }

    pub async fn record(&mut self, key: &str, event: &Event, timeout: u32) -> Result<()> {
        let row=sqlx::query("SELECT e.id,v.started,v.outcome,v.request_fingerprint FROM execution e JOIN invocation v
            ON v.execution_id=e.id WHERE e.identity=? AND e.generation=? AND e.state='running'
            AND v.invocation_id=? AND v.decision='granted'")
            .bind(key).bind(event.generation).bind(&event.invocation).fetch_optional(&mut self.0).await?
            .context("ungranted invocation")?;
        let id: i64 = row.get("id");
        let started = row.get::<Option<i64>, _>("started").is_some();
        ensure!(
            row.get::<String, _>("request_fingerprint") == event.digest()?
                && row.get::<Option<String>, _>("outcome").is_none(),
            "stale or changed progress event"
        );
        match event.event.as_str() {
            "started" if !started => {
                sqlx::query("UPDATE invocation SET started=?,deadline=? WHERE execution_id=? AND invocation_id=?")
                    .bind(now()).bind(now()+i64::from(timeout)).bind(id).bind(&event.invocation).execute(&mut self.0).await?;
                self.state(key, "running", None).await?;
            }
            "heartbeat" if started => {}
            "committed" | "failed" if started => {
                ensure!(
                    matches!(
                        event.outcome.as_str(),
                        "published" | "stale" | "returned" | "held" | "contract" | "transient"
                    ),
                    "unknown outcome"
                );
                sqlx::query(
                    "UPDATE invocation SET outcome=?,finished=? WHERE execution_id=? AND invocation_id=?",
                )
                .bind(&event.outcome)
                .bind(now())
                .bind(id)
                .bind(&event.invocation)
                .execute(&mut self.0)
                .await?;
            }
            _ => anyhow::bail!("out of order event"),
        }
        if let Some(defect) = &event.defect {
            sqlx::query("UPDATE issue SET repeats=CASE WHEN last_failure=? THEN repeats+1 ELSE 1 END,last_failure=? WHERE identity=?")
                .bind(defect).bind(defect).bind(key).execute(&mut self.0).await?;
        }
        sqlx::query("UPDATE issue SET heartbeat=?,progress=CASE WHEN ? THEN ? ELSE progress END WHERE identity=?")
            .bind(now()).bind(event.event=="committed" && event.outcome!="stale").bind(now()).bind(key).execute(&mut self.0).await?;
        if event.event != "heartbeat" {
            self.event(
                key,
                &event.event,
                Some(&event.task),
                None,
                Some(&event.outcome),
            )
            .await?;
        }
        Ok(())
    }
}

impl Db {
    pub async fn resume_grants(&mut self, key: &str) -> Result<()> {
        self.state(key, "running", None).await
    }
}
