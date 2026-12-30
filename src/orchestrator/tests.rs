//! Exercise the real SQLite constraints without Git, a live tracker or a sandbox.

use super::{
    job::Event,
    tracker::{Intake, Issue},
    *,
};

fn service(root: &Path) -> Result<Config> {
    let path = root.join("service.toml");
    let checkout = root.join("application");
    fs::create_dir(&checkout)?;
    fs::write(
        &path,
        format!(
            r#"
schema = 1
[project]
repository = "demo/web"
checkout = "{0}/application"
trusted_ref = "refs/heads/main"
[service]
state_dir = "{0}/private"
[tracker]
kind = "file"
file = "{0}/data.json"
[routes.one]
plan = "plan.toml"
paths = ["src/chart/**"]
write_scopes = ["app/chart"]
implementation_task = "code"
[routes.nested]
plan = "plan.toml"
paths = ["src/chart/format.js"]
write_scopes = ["app/ui"]
implementation_task = "code"
[routes.other]
plan = "plan.toml"
paths = ["src/pricing/**"]
write_scopes = ["app/price"]
implementation_task = "code"
"#,
            root.display()
        ),
    )?;
    Config::load(path)
}

fn issue(n: u32, route: &str) -> Issue {
    serde_json::from_value(json!({
        "issue":format!("EX-{n}"),"tenant":"demo","uuid":format!("uuid-{n}"),"owner":"team",
        "route":route,"state":"Todo","approved":true,"report":"Approved assignment","labels":["ryvz-ready"],
    })).unwrap()
}

#[tokio::test]
async fn competing_writers_and_nested_paths() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let intake = Intake::default();
    let mut first = Db::open(root.path(), false).await?;
    let mut other = Db::open(root.path(), false).await?;
    let chart = issue(1, "one");
    let nested = issue(2, "nested");
    let pricing = issue(3, "other");
    for row in [&chart, &nested, &pricing] {
        first.observe(row, "base", &config).await?;
    }
    let (a, b) = tokio::join!(first.claim(&config, &chart), other.claim(&config, &chart));
    assert_eq!(a?.into_iter().chain(b?).collect::<Vec<_>>(), [1]);
    assert!(other.claim(&config, &nested).await?.is_none());
    assert_eq!(
        other.list(Some("EX-2"), 5, &intake).await?[0]["blocked_by"],
        "EX-1"
    );
    assert_eq!(other.claim(&config, &pricing).await?, Some(1));
    first.stop(&chart.key(), "human_review").await?;
    assert!(other.claim(&config, &nested).await?.is_none());
    first.stop(&chart.key(), "terminal").await?;
    assert_eq!(other.claim(&config, &nested).await?, Some(1));
    Ok(())
}

#[tokio::test]
async fn replay_uses_one_debit_and_checks_every_reservation() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let intake = Intake::default();
    let mut db = Db::open(root.path(), false).await?;
    let chart = issue(1, "one");
    let key = chart.key();
    db.observe(&chart, "base", &config).await?;
    assert_eq!(db.claim(&config, &chart).await?, Some(1));
    db.dispatcher(&key, 1, std::process::id()).await?;
    let fingerprint = crate::hash::hash_bytes(b"input");
    let mut event = Event {
        generation: 1,
        sequence: 1,
        task: "code".into(),
        role: Some("engineering".into()),
        invocation: "code-1".into(),
        policy: crate::hash::hash_bytes(b"policy"),
        profile: json!({"agent":"team","version":"fixture","mode":"unattended","profile_digest":fingerprint}),
        event: "request_start".into(),
        fingerprint,
        outcome: String::new(),
        defect: None,
    };
    for _ in 0..2 {
        assert_eq!(db.grant(&config, &key, &event, None).await?, None);
    }
    event.fingerprint.push('f');
    assert!(db.grant(&config, &key, &event, None).await.is_err());
    event.fingerprint.pop();
    event.event = "started".into();
    db.record(&key, &event, 30).await?;
    assert!(db.grant(&config, &key, &event, None).await.is_err());
    assert_eq!(db.list(Some("EX-1"), 60, &intake).await?[0]["candidate"], 1);
    // A restart while a recorded PID is still alive must not reassign the scope.
    db.recover(true).await?;
    assert_eq!(
        db.list(Some("EX-1"), 60, &intake).await?[0]["state"],
        "lost"
    );
    assert!(db.claim(&config, &chart).await?.is_none());
    assert!(db.grant(&config, &key, &event, None).await.is_err());
    sqlx::query("UPDATE execution SET pid=NULL")
        .execute(&mut db.0)
        .await?;
    db.recover(false).await?;
    assert_eq!(db.claim(&config, &chart).await?, Some(2));
    db.dispatcher(&key, 2, std::process::id()).await?;
    assert!(db.grant(&config, &key, &event, None).await.is_err());
    event.generation = 2;
    sqlx::query("DELETE FROM reservation WHERE scope='path/src/chart'")
        .execute(&mut db.0)
        .await?;
    assert!(db.grant(&config, &key, &event, None).await.is_err());
    assert_eq!(db.list(Some("EX-1"), 60, &intake).await?[0]["candidate"], 1);
    Ok(())
}

#[tokio::test]
async fn review_requires_a_current_tracker_assignment_and_base() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let mut db = Db::open(root.path(), false).await?;
    let mut chart = issue(1, "one");
    let key = chart.key();
    db.observe(&chart, "base", &config).await?;
    let generation = db.claim(&config, &chart).await?.unwrap();
    db.review(&key, generation, "snapshot", "head").await?;
    let current = Intake::new(&config, "base", std::slice::from_ref(&chart))?;
    let moved = Intake::new(&config, "other", std::slice::from_ref(&chart))?;
    chart.owner = "new-owner".into();
    let reassigned = Intake::new(&config, "base", &[chart])?;
    for intake in [Intake::default(), moved, reassigned] {
        let row = &db.list(None, 60, &intake).await?[0];
        assert_eq!(row["state"], "awaiting_refresh");
        assert!(row["snapshot"].is_null() && row["review_head"].is_null());
    }
    let row = &db.list(None, 60, &current).await?[0];
    assert_eq!(row["state"], "human_review");
    assert_eq!(row["review_head"], "head");
    Ok(())
}

#[tokio::test]
async fn only_a_current_owner_can_prepare_review_and_cancellation_survives_interruption()
-> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let intake = Intake::default();
    let mut db = Db::open(root.path(), false).await?;
    let chart = issue(1, "one");
    let key = chart.key();
    db.observe(&chart, "base", &config).await?;
    assert_eq!(db.claim(&config, &chart).await?, Some(1));
    assert!(db.review(&key, 0, "snapshot", "head").await.is_err());
    db.control(&key, "cancel", 123, "operator request").await?;
    assert!(db.review(&key, 1, "snapshot", "head").await.is_err());
    db.recover(true).await?;
    let item = &db.list(Some("EX-1"), 60, &intake).await?[0];
    assert_eq!(item["state"], "canceled");
    assert!(item["snapshot"].is_null());
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reservation")
        .fetch_one(&mut db.0)
        .await?;
    assert_eq!(count, 0);
    Ok(())
}

#[tokio::test]
async fn queue_migration_preserves_review_and_preview_is_read_only() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let chart = issue(1, "one");
    let key = chart.key();
    let mut db = Db::open(root.path(), false).await?;
    db.observe(&chart, "base", &config).await?;
    let generation = db.claim(&config, &chart).await?.unwrap();
    db.review(&key, generation, "snapshot", "head").await?;
    sqlx::raw_sql("DROP TABLE delivery; PRAGMA user_version=1;")
        .execute(&mut db.0)
        .await?;
    drop(db);
    let intake = Intake::new(&config, "base", &[chart])?;
    for (read_only, expected) in [(true, 1), (false, 2), (true, 2)] {
        let mut db = Db::open(root.path(), read_only).await?;
        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&mut db.0)
            .await?;
        assert_eq!(version, expected);
        let row = &db.list(None, 60, &intake).await?[0];
        assert_eq!(row["review_head"], "head");
        assert!(row["delivery"].is_null());
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM reservation")
            .fetch_one(&mut db.0)
            .await?;
        assert_eq!(count, 2);
    }
    Ok(())
}

#[test]
fn operator_submit_is_idempotent_and_preserves_a_revocation() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = service(root.path())?;
    let submit = |report: &str| config.tracker.submit("EX-1", "web", "one", report);
    let ticket = submit("Check the chart")?;
    assert_eq!(ticket, submit("Check the chart\n")?);
    assert!(submit("Replace the chart").is_err());
    let mut rows = config.tracker.read()?;
    assert_eq!(rows.len(), 1);
    rows[0].approved = false;
    fs::write(root.path().join("data.json"), serde_json::to_string(&rows)?)?;
    assert!(submit("Check the chart").is_err());
    assert!(!config.tracker.read()?[0].approved);
    assert!(!ticket.to_string().contains("Check the chart"));
    Ok(())
}

#[test]
fn board_status_selects_operational_fields_only() -> Result<()> {
    let row = json!({"issue":"EX-1","route":"one","state":"approval_required",
        "active_steps":[{"role":"engineering","task":"code","agent":"private-agent"}],
        "approval":{"task":"qa","request":"private-request"},"owner":"private-owner",
        "next":"Decide whether to start the checker"});
    let note = status::note(&row).unwrap();
    assert!(note.contains("engineering") && note.contains("code") && note.contains("qa"));
    assert!(!note.contains("private-"));
    Ok(())
}
