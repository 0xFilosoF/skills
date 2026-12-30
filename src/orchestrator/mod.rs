//! Optional single-host supervisor. Flow is the sole owner of its graph and accepted values.

mod config;
mod db;
mod delivery;
mod grants;
mod job;
mod lifecycle;
mod operator;
mod status;
mod supervisor;
mod tracker;
mod workspace;

use {
    crate::{
        cli::{self, WorkCommand},
        execution::isolation,
        source,
    },
    anyhow::{Context, Result, ensure},
    config::{Config, Settings},
    db::Db,
    serde_json::{Value, json},
    std::{
        fs,
        os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
        path::{Path, PathBuf},
        sync::Arc,
        time::{SystemTime, UNIX_EPOCH},
    },
    tokio::{
        net::UnixListener,
        runtime::{Builder, Runtime},
        sync::oneshot,
    },
};

type Decision = oneshot::Sender<Option<&'static str>>;

enum Message {
    Spawned {
        key: String,
        generation: i64,
        pid: u32,
        project: Arc<workspace::Project>,
    },
    Event {
        key: String,
        event: job::Event,
        reply: Decision,
    },
    Finished {
        key: String,
        generation: i64,
        result: job::ResultKind,
    },
    Delivered {
        key: String,
        journal: Option<Box<delivery::Journal>>,
    },
    Reported {
        key: String,
        stamp: Option<String>,
    },
    Operator {
        command: WorkCommand,
        refreshed: Option<Box<(String, tracker::Issue)>>,
        after: i64,
        actor: u32,
        reply: oneshot::Sender<Result<Value, &'static str>>,
    },
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn runtime() -> Result<Runtime> {
    Ok(Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .max_blocking_threads(24)
        .build()?)
}

fn check_directory(root: &Path) -> Result<()> {
    let metadata = root.symlink_metadata()?;
    ensure!(
        metadata.is_dir()
            && root.canonicalize()? == root
            && metadata.mode() & 0o077 == 0
            && metadata.uid() == rustix::process::getuid().as_raw(),
        "state_dir must be a private directory owned by this user (0700)"
    );
    Ok(())
}

pub(crate) fn work(file: PathBuf, command: WorkCommand) -> Result<()> {
    if let WorkCommand::Submit {
        id,
        owner,
        route,
        file: brief,
    } = command
    {
        let config = Config::load(file)?;
        ensure!(config.host.routes.contains_key(&route), "unknown route");
        let ticket = config
            .tracker
            .submit(&id, &owner, &route, &source::text(&brief)?)?;
        return Ok(cli::write_line(serde_json::to_string_pretty(&ticket)?)?);
    }
    let socket = Settings::socket(&file)?;
    check_directory(socket.parent().context("missing service directory")?)
        .context("service unavailable")?;
    runtime()?.block_on(operator::client(&socket, command))
}

pub(crate) fn serve(file: PathBuf, dry_run: bool) -> Result<()> {
    let config = Config::load(file)?;
    if dry_run {
        return runtime()?.block_on(inspect(&config));
    }
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
    let root = &config.settings.state_dir.clone();
    if !source::exists(root)? {
        fs::DirBuilder::new().mode(0o700).create(root)?;
    }
    check_directory(root)?;
    let guard = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(root.join("service.lock"))?;
    guard
        .try_lock()
        .context("another supervisor owns this state directory")?;
    isolation::probe()?;
    let socket = root.join("control.sock");
    if source::exists(&socket)? {
        ensure!(
            socket.symlink_metadata()?.file_type().is_socket(),
            "refuse to overwrite non-socket control path"
        );
        fs::remove_file(&socket)?;
    }
    let runtime = runtime()?;
    let result = runtime.block_on(async {
        let mut db = Db::open(root, false).await?;
        db.recover(true).await?;
        let listener = UnixListener::bind(&socket)?;
        supervisor::run(Arc::new(config), db, listener).await
    });
    runtime.shutdown_timeout(std::time::Duration::from_secs(2));
    let _ = fs::remove_file(&socket);
    result
}

async fn inspect(config: &Config) -> Result<()> {
    let base = workspace::base(config)?;
    let mut routes = serde_json::Map::new();
    for (name, route) in &config.host.routes {
        let plan = workspace::inspect(config, &config.checkout, name, &base)?;
        routes.insert(name.clone(),json!({
            "plan":route.plan, "plan_digest":plan.graph["plan_digest"], "lock":plan.lock, "policy":plan.policy,
            "graph":plan.graph["graph"], "drivers":plan.graph["drivers"], "checker":plan.checker,
            "scopes":db::scopes(route), "approval_tasks":route.approval_tasks,
            "required_policies":route.required_policies,
        }));
    }
    let mut issues = config.tracker.read()?;
    let root = &config.settings.state_dir;
    let ownership = if check_directory(root).is_ok() && root.join("state.sqlite3").is_file() {
        match Db::open(root, true).await {
            Ok(mut db) => {
                db.attach(config, &base, &mut issues).await?;
                let intake = tracker::Intake::new(config, &base, &issues)?;
                db.list(None, config.settings.no_progress_seconds, &intake)
                    .await
                    .ok()
            }
            Err(_) => None,
        }
    } else {
        None
    };
    let mut candidates = Vec::new();
    for issue in issues {
        let exclusion = config.exclusion(&issue);
        candidates.push(json!({"identity":issue.key(),"issue":issue.issue,"owner":issue.owner,"route":issue.route,
            "revision":issue.revision()?,"eligible":exclusion.is_none(),"exclusion":exclusion,"blocked_by":issue.blocked_by}));
    }
    cli::write_line(serde_json::to_string_pretty(&json!({
        "schema":"work.preview.v1","repository":config.repository,"base":base,
        "routes":routes,"issues":candidates,"ownership":ownership.unwrap_or_else(||json!("unknown")),
        "delivery":config.delivery.as_ref().map(delivery::Settings::preview),
        "isolation":isolation::BACKEND,"isolation_probed":false,
    }))?)?;
    Ok(())
}

#[cfg(test)]
mod tests;
