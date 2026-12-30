//! Own the dispatcher process and its authenticated private channel. The
//! supervisor receives lifecycle events. It never schedules individual tasks.

use {
    super::{
        Message,
        config::Config,
        tracker::Issue,
        workspace::{self, Project},
    },
    anyhow::{Context, Result, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{path::PathBuf, process::Stdio, sync::Arc},
    tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::UnixListener,
        process::Command,
        sync::{mpsc, oneshot, watch},
    },
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub generation: i64,
    pub sequence: u64,
    pub task: String,
    pub role: Option<String>,
    pub invocation: String,
    pub profile: Value,
    pub policy: String,
    pub fingerprint: String,
    pub event: String,
    pub outcome: String,
    pub defect: Option<String>,
}

pub(super) enum ResultKind {
    Review { snapshot: String, head: String },
    Stopped,
    Failed(&'static str),
    Lost,
}

struct Endpoint(PathBuf);
impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn channel(
    listener: UnixListener,
    pid: u32,
    key: &str,
    generation: i64,
    tx: &mpsc::Sender<Message>,
) -> Result<()> {
    let (stream, _) = listener.accept().await?;
    let peer = stream.peer_cred()?;
    ensure!(
        peer.uid() == rustix::process::getuid().as_raw() && peer.pid() == Some(pid as i32),
        "unknown dispatcher"
    );
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut sequence = 0;
    loop {
        let mut line = Vec::new();
        if (&mut read)
            .take(16_384)
            .read_until(b'\n', &mut line)
            .await?
            == 0
        {
            return Ok(());
        }
        ensure!(line.last() == Some(&b'\n'), "oversized event");
        let event: Event = serde_json::from_slice(&line)?;
        ensure!(
            event.generation == generation && event.sequence == sequence + 1,
            "stale dispatcher event"
        );
        sequence = event.sequence;
        let (reply, rx) = oneshot::channel();
        tx.send(Message::Event {
            key: key.to_owned(),
            event,
            reply,
        })
        .await
        .map_err(|_| anyhow::anyhow!("lost supervisor"))?;
        let reason = rx.await?;
        let response = json!({"sequence":sequence, "generation":generation, "granted":reason.is_none(), "reason":reason});
        write.write_all(format!("{response}\n").as_bytes()).await?;
    }
}

pub(super) async fn run(
    config: Arc<Config>,
    issue: Issue,
    base: String,
    generation: i64,
    tx: mpsc::Sender<Message>,
    mut cancel: watch::Receiver<bool>,
) -> Result<ResultKind> {
    let key = issue.key();
    let project = tokio::task::spawn_blocking({
        let config = config.clone();
        let issue = issue.clone();
        move || workspace::prepare(&config, &issue, &base)
    })
    .await??;
    if *cancel.borrow() {
        return Ok(ResultKind::Stopped);
    }
    let project = Arc::new(project);
    let suffix = crate::hash::hash_bytes(key.as_bytes());
    let endpoint = Endpoint(
        config
            .settings
            .state_dir
            .join(format!("d-{}", &suffix[7..17])),
    );
    if crate::source::exists(&endpoint.0)? {
        std::fs::remove_file(&endpoint.0)?;
    }
    let listener = UnixListener::bind(&endpoint.0)?;
    let command = project.dispatcher(&config)?;
    let mut child = Command::from(command)
        .kill_on_drop(true)
        .process_group(0)
        .env("RYVZ_CONTROL_SOCKET", &endpoint.0)
        .env("RYVZ_GENERATION", generation.to_string())
        .env(
            "RYVZ_HEARTBEAT_SECONDS",
            config.settings.heartbeat_seconds.to_string(),
        )
        .env(
            "RYVZ_CONTROL_TIMEOUT",
            config
                .settings
                .approval_seconds
                .saturating_add(30)
                .to_string(),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id().context("missing dispatcher pid")?;
    let mut out = child
        .stdout
        .take()
        .context("missing dispatcher output")?
        .take(1_048_577);
    let stdout = tokio::spawn(async move {
        let mut buffer = Vec::new();
        out.read_to_end(&mut buffer).await?;
        Ok::<_, std::io::Error>(buffer)
    });
    tx.send(Message::Spawned {
        key: key.clone(),
        generation,
        pid,
        project: project.clone(),
    })
    .await
    .map_err(|_| anyhow::anyhow!("supervisor unavailable"))?;
    let channel = channel(listener, pid, &key, generation, &tx);
    tokio::pin!(channel);
    let mut connected = true;
    let status = loop {
        tokio::select! {
            result=child.wait()=>break result?,
            result=&mut channel, if connected=>{
                connected=false;
                if result.is_err() {
                    if child.kill().await.is_err() {return Ok(ResultKind::Lost);}
                    return Ok(ResultKind::Failed("control_lost"));
                }
            }
            _=cancel.changed()=>{
                if child.kill().await.is_err() && child.try_wait()?.is_none() {
                    return Ok(ResultKind::Lost);
                }
                return Ok(ResultKind::Stopped);
            }
        }
    };
    let bytes = stdout.await??;
    if !status.success() || bytes.len() > 1_048_576 {
        return Ok(ResultKind::Failed("dispatcher_failed"));
    }
    let result: Value = serde_json::from_slice(&bytes)?;
    let snapshot = result["snapshot"]
        .as_str()
        .context("missing snapshot")?
        .to_owned();
    if *cancel.borrow() {
        return Ok(ResultKind::Stopped);
    }
    let prepared =
        tokio::task::spawn_blocking(move || handoff(&config, &issue, &project, snapshot)).await??;
    Ok(if *cancel.borrow() {
        ResultKind::Stopped
    } else {
        prepared
    })
}

fn handoff(
    config: &Config,
    issue: &Issue,
    project: &Project,
    snapshot: String,
) -> Result<ResultKind> {
    let head = project.candidate(config, &snapshot, issue.previous.as_deref())?;
    let current = config
        .tracker
        .read()?
        .into_iter()
        .find(|i| i.key() == issue.key())
        .context("issue missing")?;
    ensure!(
        issue.refreshed(config, current)?,
        "issue changed before handoff"
    );
    ensure!(
        workspace::base(config)? == project.base,
        "base changed after tracker refresh"
    );
    Ok(ResultKind::Review { snapshot, head })
}
