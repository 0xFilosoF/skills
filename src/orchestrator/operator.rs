//! Peer credentials come from the Unix socket. Never trust an actor in the payload.

use {
    super::{Message, WorkCommand, cli},
    anyhow::{Context, Result, bail, ensure},
    serde::{Deserialize, Serialize},
    serde_json::{Value, json},
    std::{path::Path, time::Duration},
    tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::UnixStream,
        sync::{mpsc, oneshot},
    },
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    command: WorkCommand,
    after: i64,
}

fn authenticate(socket: &UnixStream) -> Result<u32> {
    let uid = socket.peer_cred()?.uid();
    ensure!(
        uid == rustix::process::getuid().as_raw(),
        "unknown operator"
    );
    Ok(uid)
}

async fn read(socket: &mut UnixStream, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    BufReader::new(socket.take(limit))
        .read_until(b'\n', &mut bytes)
        .await?;
    ensure!(
        bytes.last() == Some(&b'\n'),
        "missing or oversized control message"
    );
    Ok(bytes)
}

pub(super) async fn handle(
    mut stream: UnixStream,
    tx: mpsc::Sender<Message>,
    config: std::sync::Arc<super::config::Config>,
) -> Result<()> {
    let actor = authenticate(&stream)?;
    let Request { command, after } = serde_json::from_slice(&read(&mut stream, 8192).await?)?;
    // Resolve fresh host-side intent before forwarding an operator grant.
    // The operator cannot provide the revision or attest to eligibility.
    let refreshed = match &command {
        WorkCommand::Approve { issue, .. } | WorkCommand::Resume { issue, .. } => {
            let ticket = issue.clone();
            tokio::task::spawn_blocking(move || {
                let latest = config
                    .tracker
                    .read()
                    .ok()?
                    .into_iter()
                    .find(|row| row.issue == ticket)?;
                Some(Box::new((super::workspace::base(&config).ok()?, latest)))
            })
            .await?
        }
        _ => None,
    };
    let (reply, rx) = oneshot::channel();
    tx.send(Message::Operator {
        command,
        refreshed,
        after,
        actor,
        reply,
    })
    .await
    .map_err(|_| anyhow::anyhow!("service unavailable"))?;
    let result = match rx.await? {
        Ok(value) => json!({"ok":value}),
        Err(reason) => json!({"error":reason}),
    };
    stream.write_all(format!("{result}\n").as_bytes()).await?;
    Ok(())
}

async fn send(socket: &Path, request: &Request) -> Result<Value> {
    let mut stream = UnixStream::connect(socket)
        .await
        .context("service unavailable")?;
    authenticate(&stream)?;
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    stream.write_all(&line).await?;
    let mut result: Value = serde_json::from_slice(&read(&mut stream, 8 * 1024 * 1024).await?)?;
    if let Some(reason) = result["error"].as_str() {
        bail!("{reason}");
    }
    ensure!(result.get("ok").is_some(), "invalid control response");
    Ok(result["ok"].take())
}

fn display(value: &Value) -> Result<()> {
    let get = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    cli::write_line(format_args!(
        "{}  {}  {}  {}/{} candidates  {}",
        get(&value["issue"]),
        get(&value["owner"]),
        get(&value["state"]),
        value["candidate"],
        value["candidate_limit"],
        get(&value["next"])
    ))?;
    if let Some(blocker) = value["blocked_by"].as_str() {
        cli::write_line(format_args!("  Blocked by {blocker}"))?;
    }
    if let Some(age) = value["seconds_since_progress"].as_i64() {
        cli::write_line(format_args!("  Last progress {age}s ago"))?;
    }
    if let Some(steps) = value["active_steps"].as_array() {
        for step in steps {
            cli::write_line(format_args!(
                "  {}  {} {}  {}  deadline {}",
                get(&step["task"]),
                get(&step["agent"]),
                get(&step["version"]),
                get(&step["mode"]),
                step["deadline"]
            ))?;
        }
    }
    if !value["approval"].is_null() {
        cli::write_line(&value["approval"])?;
    }
    if let Some(head) = value["review_head"].as_str() {
        cli::write_line(format_args!("  Review commit {head}"))?;
    }
    if let Some(phase) = value["delivery"]["phase"].as_str() {
        cli::write_line(format_args!(
            "  Delivery {phase}  {}",
            get(&value["delivery"]["pull_request"])
        ))?;
    }
    Ok(())
}

pub(super) async fn client(socket: &Path, command: WorkCommand) -> Result<()> {
    let mut request = Request { command, after: 0 };
    loop {
        let value = tokio::time::timeout(Duration::from_secs(25), send(socket, &request)).await??;
        match &request.command {
            WorkCommand::List { json: false } => {
                for row in value.as_array().context("invalid list")? {
                    display(row)?;
                }
            }
            WorkCommand::Show { json: false, .. } => display(&value)?,
            WorkCommand::Events { follow, .. } => {
                for entry in value.as_array().context("invalid events")? {
                    cli::write_line(entry)?;
                    request.after = entry["id"].as_i64().context("invalid event")?;
                }
                if *follow {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            }
            _ => cli::write_line(serde_json::to_string_pretty(&value)?)?,
        }
        return Ok(());
    }
}
