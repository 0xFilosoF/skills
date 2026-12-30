//! Persist operator intent before notifying a worker. Reservations belong to
//! an execution until confirmed shutdown, even if the requestor disconnects.

use {
    super::{db::Db, tracker::Issue},
    anyhow::{Result, ensure},
    sqlx::{Connection, Row},
};

impl Db {
    pub async fn control(
        &mut self,
        key: &str,
        action: &str,
        actor: u32,
        reason: &str,
    ) -> Result<()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let row = sqlx::query("SELECT status,paused,canceled FROM issue WHERE identity=?")
            .bind(key)
            .fetch_one(&mut *tx)
            .await?;
        let status = row.get::<&str, _>("status");
        ensure!(
            !row.get::<bool, _>("canceled") && !matches!(status, "terminal" | "lost" | "stopping"),
            "cannot change an inactive or uncertain issue"
        );
        match action {
            "pause" => ensure!(!row.get::<bool, _>("paused"), "already paused"),
            "cancel" => {}
            "resume" => ensure!(row.get::<bool, _>("paused"), "issue is not paused"),
            _ => anyhow::bail!("unknown action"),
        }
        let status = if action == "resume" {
            "queued"
        } else {
            "stopping"
        };
        sqlx::query("UPDATE issue SET paused=?,canceled=?,status=?,blocker=NULL,snapshot=NULL WHERE identity=?")
            .bind(action=="pause").bind(action=="cancel").bind(status).bind(key).execute(&mut *tx).await?;
        sqlx::query("UPDATE outbox SET state='revoked' WHERE identity=?")
            .bind(key)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE approval SET state='revoked' WHERE state='pending' AND execution_id IN (SELECT id FROM execution WHERE identity=?)")
            .bind(key).execute(&mut *tx).await?;
        sqlx::query(
            "INSERT INTO event(identity,generation,at,kind,actor,reason)
            SELECT identity,generation,?,?,?,? FROM issue WHERE identity=?",
        )
        .bind(super::now())
        .bind(action)
        .bind(actor)
        .bind(reason)
        .bind(key)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn reject(&mut self, key: &str, id: &str, actor: Option<u32>) -> Result<()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let state = if actor.is_some() {
            "rejected"
        } else {
            "expired"
        };
        let row = sqlx::query(
            "UPDATE approval SET state=?,actor=? WHERE request=? AND state='pending'
            AND execution_id IN (SELECT id FROM execution WHERE identity=? AND state='running')",
        )
        .bind(state)
        .bind(actor)
        .bind(id)
        .bind(key)
        .execute(&mut *tx)
        .await?;
        ensure!(row.rows_affected() == 1, "stale request");
        sqlx::query("UPDATE issue SET paused=1 WHERE identity=?")
            .bind(key)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.event(key, state, None, actor, Some("approval_required"))
            .await
    }

    pub async fn available(&mut self, key: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT NOT(paused OR canceled OR status='lost') FROM issue WHERE identity=?",
        )
        .bind(key)
        .fetch_one(&mut self.0)
        .await?)
    }

    pub async fn missing(&mut self, issues: &[Issue]) -> Result<()> {
        let known=sqlx::query_scalar::<_,String>("SELECT identity FROM issue WHERE paused=0 AND canceled=0
            AND status NOT IN ('terminal','lost','stopping','running','starting','approval_required','ineligible')")
            .fetch_all(&mut self.0).await?;
        let refreshed: std::collections::BTreeSet<_> = issues.iter().map(Issue::key).collect();
        for key in known {
            if !refreshed.contains(&key) {
                self.exclude(&key, "missing_issue").await?;
            }
        }
        Ok(())
    }

    pub async fn exclude(&mut self, key: &str, reason: &str) -> Result<()> {
        if reason == "terminal" {
            return self.stop(key, "terminal").await;
        }
        let revoked =
            sqlx::query("UPDATE outbox SET state='revoked' WHERE identity=? AND state='review'")
                .bind(key)
                .execute(&mut self.0)
                .await?;
        if revoked.rows_affected() > 0 {
            self.stop(key, "ineligible").await?;
        }
        self.state(key, "ineligible", Some(reason)).await
    }

    pub async fn review(
        &mut self,
        key: &str,
        generation: i64,
        snapshot: &str,
        head: &str,
    ) -> Result<()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let result = sqlx::query(
            "INSERT INTO outbox(identity,generation,snapshot,base,head,state)
            SELECT identity,generation,?,base,?,'review' FROM issue
            WHERE identity=? AND generation=? AND canceled=0 AND paused=0
            AND status IN ('running','starting') ON CONFLICT(identity,head,snapshot)
            DO UPDATE SET state='review', generation=excluded.generation",
        )
        .bind(snapshot)
        .bind(head)
        .bind(key)
        .bind(generation)
        .execute(&mut *tx)
        .await?;
        ensure!(result.rows_affected() == 1, "stale candidate");
        sqlx::query(
            "UPDATE issue SET snapshot=?,status='human_review',blocker=NULL WHERE identity=?",
        )
        .bind(snapshot)
        .bind(key)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE execution SET state='review',pid=NULL WHERE identity=? AND generation=?",
        )
        .bind(key)
        .bind(generation)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.event(key, "human_review", None, None, None).await
    }
}
