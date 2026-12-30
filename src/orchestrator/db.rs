//! SQLite owns reservations and spend. Never hold a transaction across a
//! process invocation, control request or tracker read.

use {
    super::{config::Config, now, tracker::Issue},
    crate::agents::config::Route,
    anyhow::{Context, Result, ensure},
    serde_json::{Value, json},
    sqlx::{Connection, Row, SqliteConnection, sqlite::SqliteConnectOptions},
    std::{collections::BTreeSet, path::Path, time::Duration},
};

pub(super) struct Db(pub SqliteConnection, pub bool);

fn overlaps(first: &str, second: &str) -> bool {
    fn contains(a: &str, b: &str) -> bool {
        a == b || b.strip_prefix(a).is_some_and(|tail| tail.starts_with('/'))
    }
    contains(first, second) || contains(second, first)
}

/// A coarse prefix can delay independent issues, but cannot leave a nested
/// write unreserved. Keep explicit business scopes and path prefixes separate.
pub(super) fn scopes(route: &Route) -> BTreeSet<String> {
    let mut scopes: BTreeSet<_> = route
        .write_scopes
        .iter()
        .map(|s| format!("scope/{s}"))
        .collect();
    for path in &route.paths {
        let mut prefix = "path".to_owned();
        for part in path.split('/') {
            if part.contains('*') {
                break;
            }
            prefix.push('/');
            prefix.push_str(&part.to_lowercase());
        }
        scopes.insert(prefix);
    }
    scopes
}

impl Db {
    pub async fn open(root: &Path, read_only: bool) -> Result<Self> {
        let path = root.join("state.sqlite3");
        if crate::source::exists(&path)? {
            crate::rules::files::single_link(&path.symlink_metadata()?)?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(!read_only)
            .read_only(read_only)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(2));
        let mut conn = SqliteConnection::connect_with(&options).await?;
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut conn)
            .await?;
        if version == 0 && !read_only {
            let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
            sqlx::raw_sql(include_str!("001_queue.sql"))
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }
        ensure!(
            matches!(version, 1..=2) || (version == 0 && !read_only),
            "unknown supervisor database schema"
        );
        if version < 2 && !read_only {
            let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
            sqlx::raw_sql(include_str!("002_delivery.sql"))
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
        }
        Ok(Self(conn, !read_only || version == 2))
    }

    pub async fn event(
        &mut self,
        key: &str,
        kind: &str,
        task: Option<&str>,
        actor: Option<u32>,
        reason: Option<&str>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO event(identity,generation,at,kind,task,actor,reason)
            SELECT identity,generation,?,?,?,?,? FROM issue WHERE identity=?",
        )
        .bind(now())
        .bind(kind)
        .bind(task)
        .bind(actor)
        .bind(reason)
        .bind(key)
        .execute(&mut self.0)
        .await?;
        sqlx::query(
            "DELETE FROM event WHERE identity=? AND id <=
            (SELECT id FROM event WHERE identity=? ORDER BY id DESC LIMIT 1 OFFSET 1000)",
        )
        .bind(key)
        .bind(key)
        .execute(&mut self.0)
        .await?;
        Ok(())
    }

    pub async fn observe(&mut self, issue: &Issue, base: &str, config: &Config) -> Result<()> {
        let route = config.host.routes.get(&issue.route);
        let key = issue.key();
        let revision = issue.revision()?;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let old = sqlx::query("SELECT revision,base,contract FROM issue WHERE identity=?")
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await?;
        let changed = old.is_some_and(|r| {
            r.get::<String, _>("revision") != revision
                || r.get::<String, _>("base") != base
                || r.get::<String, _>("contract") != config.digest
        });
        if changed {
            sqlx::query("UPDATE outbox SET state='revoked' WHERE identity=?")
                .bind(&key)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE issue SET snapshot=NULL, repeats=0, last_failure=NULL, status=CASE WHEN paused OR canceled OR status='lost' THEN status ELSE 'queued' END WHERE identity=?")
                .bind(&key).execute(&mut *tx).await?;
        }
        sqlx::query("INSERT INTO issue(identity,ticket,owner,route,revision,base,contract,status,launch_limit,retry_limit)
            VALUES(?,?,?,?,?,?,?,'queued',?,?)
            ON CONFLICT(identity) DO UPDATE SET ticket=excluded.ticket, owner=excluded.owner,
            route=excluded.route,revision=excluded.revision,base=excluded.base,contract=excluded.contract,
            launch_limit=excluded.launch_limit,retry_limit=excluded.retry_limit")
            .bind(&key).bind(&issue.issue).bind(&issue.owner).bind(&issue.route).bind(revision).bind(base).bind(&config.digest)
            .bind(i64::from(route.and_then(|r| r.max_candidates).unwrap_or(3))
                + issue.delivery.as_ref().map_or(0, |j| j.spent_before_round))
            .bind(route.and_then(|r| r.max_infrastructure_retries).unwrap_or(2))
            .execute(&mut *tx).await?;
        tx.commit().await?;
        if changed {
            self.event(&key, "revision_changed", None, None, None)
                .await?;
        }
        Ok(())
    }

    pub async fn state(&mut self, key: &str, status: &str, blocker: Option<&str>) -> Result<()> {
        let change = sqlx::query("UPDATE issue SET status=?,blocker=? WHERE identity=? AND (status<>? OR blocker IS NOT ?)")
            .bind(status).bind(blocker).bind(key).bind(status).bind(blocker).execute(&mut self.0).await?;
        if change.rows_affected() != 0 {
            self.event(key, status, None, None, blocker).await?;
        }
        Ok(())
    }

    pub async fn claim(&mut self, config: &Config, issue: &Issue) -> Result<Option<i64>> {
        let key = issue.key();
        let route = &config.host.routes[&issue.route];
        let wanted = scopes(route);
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(row) = sqlx::query("SELECT generation FROM issue WHERE identity=? AND paused=0 AND canceled=0 AND
            status IN ('queued','waiting_scope','waiting_capacity','retry','ineligible') AND (retry_at IS NULL OR retry_at<=?)")
            .bind(&key).bind(now()).fetch_optional(&mut *tx).await? else { return Ok(None) };
        let generation = row.get::<i64, _>("generation") + 1;
        let reservations = sqlx::query("SELECT r.scope,i.ticket FROM reservation r JOIN execution e ON e.id=r.execution_id
            JOIN issue i ON i.identity=e.identity WHERE r.repository=? AND e.identity<>? ORDER BY i.ticket")
            .bind(&config.repository).bind(&key).fetch_all(&mut *tx).await?;
        for row in reservations {
            if wanted.iter().any(|scope| overlaps(scope, row.get("scope"))) {
                tx.rollback().await?;
                self.state(&key, "waiting_scope", Some(row.get("ticket")))
                    .await?;
                return Ok(None);
            }
        }
        let running:i64 = sqlx::query_scalar("SELECT COUNT(*) FROM execution WHERE state IN ('starting','running','stopping','lost')")
            .fetch_one(&mut *tx).await?;
        if running >= config.settings.max_active_issues as i64 {
            tx.rollback().await?;
            self.state(&key, "waiting_capacity", None).await?;
            return Ok(None);
        }
        // Transfer an old reservation only after confirmed shutdown.
        release(&mut tx, &key).await?;
        let exec =
            sqlx::query("INSERT INTO execution(identity,generation,state) VALUES(?,?,'starting')")
                .bind(&key)
                .bind(generation)
                .execute(&mut *tx)
                .await?
                .last_insert_rowid();
        for scope in wanted {
            sqlx::query("INSERT INTO reservation(repository,scope,execution_id) VALUES(?,?,?)")
                .bind(&config.repository)
                .bind(scope)
                .bind(exec)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE issue SET generation=?,status='starting',blocker=NULL,retry_at=NULL,heartbeat=?,progress=? WHERE identity=?")
            .bind(generation).bind(now()).bind(now()).bind(&key).execute(&mut *tx).await?;
        tx.commit().await?;
        self.event(&key, "starting", None, None, None).await?;
        Ok(Some(generation))
    }

    pub async fn stop(&mut self, key: &str, state: &str) -> Result<()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("UPDATE approval SET state='revoked' WHERE execution_id IN (SELECT id FROM execution WHERE identity=?) AND state='pending'")
            .bind(key).execute(&mut *tx).await?;
        if matches!(state, "canceled" | "terminal" | "finished") {
            release(&mut tx, key).await?;
        } else {
            let lifecycle = match state {
                "human_review" => "review",
                "lost" => "lost",
                _ => "holding",
            };
            sqlx::query("UPDATE execution SET state=?,pid=CASE WHEN ?='lost' THEN pid ELSE NULL END WHERE identity=? AND state<>'finished'")
                .bind(lifecycle).bind(lifecycle).bind(key).execute(&mut *tx).await?;
        }
        if state != "human_review" {
            sqlx::query("UPDATE outbox SET state='revoked' WHERE identity=?")
                .bind(key)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE issue SET snapshot=NULL WHERE identity=?")
                .bind(key)
                .execute(&mut *tx)
                .await?;
        }
        let change = sqlx::query("UPDATE issue SET status=?,blocker=NULL WHERE identity=? AND (status<>? OR blocker IS NOT NULL)")
            .bind(state).bind(key).bind(state).execute(&mut *tx).await?;
        tx.commit().await?;
        if change.rows_affected() != 0 {
            self.event(key, state, None, None, None).await?;
        }
        Ok(())
    }

    pub async fn backoff(&mut self, key: &str) -> Result<()> {
        let row = sqlx::query("SELECT retries,retry_limit,generation FROM issue WHERE identity=?")
            .bind(key)
            .fetch_one(&mut self.0)
            .await?;
        let retries: i64 = row.get("retries");
        if retries >= row.get::<i64, _>("retry_limit") {
            return self.stop(key, "retry_limit").await;
        }
        let jitter = crate::hash::hash_bytes(
            format!("{key}/{}", row.get::<i64, _>("generation")).as_bytes(),
        )
        .as_bytes()[7]
            % 3;
        let due = now() + (2_i64 << retries.min(7)) + i64::from(jitter);
        sqlx::query("UPDATE issue SET retries=retries+1,retry_at=? WHERE identity=?")
            .bind(due)
            .bind(key)
            .execute(&mut self.0)
            .await?;
        self.stop(key, "retry").await
    }

    pub async fn recover(&mut self, startup: bool) -> Result<()> {
        // A crash can land between the operator transaction and worker shutdown,
        // including a pause/cancel for an issue without a dispatcher.
        let old = sqlx::query("SELECT i.identity,e.pid,e.state,i.paused,i.canceled,i.snapshot,i.retry_at
            FROM issue i LEFT JOIN execution e ON i.identity=e.identity AND e.state<>'finished'
            WHERE e.state='lost' OR (? AND (e.state IN ('starting','running','stopping') OR i.status='stopping'))")
            .bind(startup).fetch_all(&mut self.0).await?;
        for row in old {
            let key: String = row.get("identity");
            let pid: Option<i64> = row.get("pid");
            let uncertain = pid.is_some_and(|p| {
                Path::new(&format!("/proc/{p}"))
                    .try_exists()
                    .unwrap_or(true)
            });
            if uncertain && !startup {
                continue;
            }
            let state = if uncertain {
                "lost"
            } else if row.get::<bool, _>("canceled") {
                "canceled"
            } else if row.get::<bool, _>("paused") {
                "paused"
            } else if row.get::<Option<String>, _>("snapshot").is_some() {
                "human_review"
            } else if row.get::<Option<i64>, _>("retry_at").is_some() {
                "retry"
            } else {
                "queued"
            };
            self.stop(&key, state).await?;
            self.event(&key, "reconciled", None, None, Some(state))
                .await?;
        }
        Ok(())
    }

    pub async fn identity(&mut self, ticket: &str) -> Result<String> {
        sqlx::query_scalar("SELECT identity FROM issue WHERE ticket=?")
            .bind(ticket)
            .fetch_optional(&mut self.0)
            .await?
            .context("unknown issue")
    }

    pub async fn events(&mut self, key: &str, after: i64) -> Result<Value> {
        let rows = sqlx::query("SELECT * FROM event WHERE identity=? AND id>? ORDER BY id")
            .bind(key)
            .bind(after)
            .fetch_all(&mut self.0)
            .await?;
        let events:Vec<_> = rows.iter().map(|row| json!({
            "id":row.get::<i64,_>("id"), "generation":row.get::<i64,_>("generation"),
            "at":row.get::<i64,_>("at"), "event":row.get::<String,_>("kind"),
            "task":row.get::<Option<String>,_>("task"),"actor":row.get::<Option<i64>,_>("actor"),
            "reason":row.get::<Option<String>,_>("reason"),
        })).collect();
        Ok(json!(events))
    }
}

async fn release(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, key: &str) -> Result<()> {
    sqlx::query(
        "DELETE FROM reservation WHERE execution_id IN (SELECT id FROM execution WHERE identity=?)",
    )
    .bind(key)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE execution SET state='finished',pid=NULL WHERE identity=? AND state<>'finished'",
    )
    .bind(key)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
