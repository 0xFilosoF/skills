//! Public views expose progress and reason codes. No brief, adapter output or credential.

use {
    super::{db::Db, now, tracker::Intake},
    anyhow::Result,
    serde_json::{Value, json},
    sqlx::Row,
};

fn next(state: &str) -> &'static str {
    match state {
        "running" => "Wait for the current step",
        "starting" => "Verify the controlling worktree",
        "queued" | "waiting_capacity" | "waiting_scope" => "Wait for capacity or a scope release",
        "paused" => "Resume when the issue is eligible",
        "stalled" | "lost" => "Inspect the existing worker before recovery",
        "approval_required" => "Approve or reject the pending invocation",
        "human_review" => "Review the local commit and run project CI",
        "awaiting_refresh" => "Verify the tracker, host settings and trusted base before review",
        "terminal" | "canceled" => "No active work",
        "retry" => "Wait for the saved retry deadline",
        "candidate_limit" | "retry_limit" => "Review the issue budget",
        "ineligible" => "Resolve the tracker exclusion",
        "repeated_failure" => "Supply new evidence for the recurring defect",
        "held" => "Review the controlling Flow for missing input or a repair limit",
        "stopping" => "Wait for confirmed shutdown",
        _ => "Inspect the problem before explicit resume",
    }
}

impl Db {
    pub async fn list(
        &mut self,
        ticket: Option<&str>,
        stall: u64,
        intake: &Intake,
    ) -> Result<Value> {
        let rows=sqlx::query("SELECT i.*, e.id AS exec,e.pid FROM issue i LEFT JOIN execution e
            ON i.identity=e.identity AND e.state<>'finished' WHERE ? IS NULL OR i.ticket=? ORDER BY i.ticket")
            .bind(ticket).bind(ticket).fetch_all(&mut self.0).await?;
        let mut issues = Vec::new();
        for row in rows {
            let id: Option<i64> = row.get("exec");
            let identity: String = row.get("identity");
            let name: String = row.get("ticket");
            let active=sqlx::query("SELECT task,role,agent,version,mode,started,deadline FROM invocation WHERE execution_id=?
                AND started IS NOT NULL AND outcome IS NULL AND decision='granted' ORDER BY task")
                .bind(id).fetch_all(&mut self.0).await?;
            let state: String = row.get("status");
            let live = matches!(
                state.as_str(),
                "starting" | "running" | "stopping" | "approval_required"
            );
            let active:Vec<_>=active.iter().filter(|_|live).map(|item|json!({
                "task":item.get::<String,_>("task"), "role":item.get::<Option<String>,_>("role"),
                "agent":item.get::<String,_>("agent"), "version":item.get::<String,_>("version"),
                "mode":item.get::<String,_>("mode"), "started_at":item.get::<i64,_>("started"),
                "deadline":item.get::<i64,_>("deadline"),"usage":Value::Null,
            })).collect();
            let pending=sqlx::query("SELECT request,task,expires FROM approval WHERE execution_id=? AND state='pending'")
                .bind(id).fetch_optional(&mut self.0).await?.map(|item|json!({
                    "request":item.get::<String,_>("request"),"task":item.get::<String,_>("task"),
                    "expires":item.get::<i64,_>("expires"), "action":"launch","rule":"host.approval_tasks",
                    "actor":"service owner",
                }));
            let mut snapshot: Option<String> = row.get("snapshot");
            let mut head: Option<String> = None;
            if state == "human_review"
                && intake.current(
                    &identity,
                    row.get("revision"),
                    row.get("base"),
                    row.get("contract"),
                )
            {
                head = sqlx::query_scalar(
                    "SELECT head FROM outbox WHERE identity=? AND generation=? AND snapshot=? AND state='review'",
                )
                .bind(&identity)
                .bind(row.get::<i64, _>("generation"))
                .bind(&snapshot)
                .fetch_optional(&mut self.0)
                .await?;
            }
            let blocks:Vec<String>=sqlx::query_scalar("SELECT ticket FROM issue WHERE blocker=? AND status='waiting_scope' ORDER BY ticket")
                .bind(&name).fetch_all(&mut self.0).await?;
            let last=sqlx::query("SELECT task,outcome,finished FROM invocation WHERE execution_id=?
                AND outcome IS NOT NULL ORDER BY finished DESC,rowid DESC LIMIT 1")
                .bind(id).fetch_optional(&mut self.0).await?.map(|v|json!({
                    "task":v.get::<String,_>("task"),"outcome":v.get::<String,_>("outcome"),"at":v.get::<i64,_>("finished"),
                }));
            let progress: Option<i64> = row.get("progress");
            let heartbeat: Option<i64> = row.get("heartbeat");
            let state = if state == "human_review" && head.is_none() {
                snapshot = None;
                "awaiting_refresh"
            } else if state == "running" && progress.is_some_and(|t| now() - t >= stall as i64) {
                "stalled"
            } else {
                &state
            };
            issues.push(json!({
                "schema":"work.status.v1", "issue":name, "owner":row.get::<String,_>("owner"),
                "route":row.get::<String,_>("route"), "state":state,
                "generation":row.get::<i64,_>("generation"),"worker":row.get::<Option<i64>,_>("pid"),
                "candidate":row.get::<i64,_>("launches"),"candidate_limit":row.get::<i64,_>("launch_limit"),
                "infrastructure_retries":row.get::<i64,_>("retries"), "retry_at":row.get::<Option<i64>,_>("retry_at"),
                "active_steps":active,"approval":pending,"last_heartbeat_at":heartbeat,
                "last_progress_at":progress,"last_result":last,"seconds_since_progress":progress.map(|t|(now()-t).max(0)),
                "blocked_by":row.get::<Option<String>,_>("blocker"),"blocks":blocks,"next":next(state),
                "revision":row.get::<String,_>("revision"),"base":row.get::<String,_>("base"),
                "snapshot":snapshot,"review_head":head,
            }));
        }
        Ok(Value::Array(issues))
    }
}
