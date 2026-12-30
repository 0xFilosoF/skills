//! Private dispatcher channel. It carries no prompt, input value, file body or finding.
//! The parent can withhold a launch. Only the Flow store can commit a reply.

use {
    super::{Ticket, state::digest},
    anyhow::{Result, ensure},
    serde_json::{Value, json},
    std::time::Duration,
};

#[cfg(all(feature = "orchestrator", target_os = "linux"))]
mod channel {
    use {
        anyhow::{Context, Result, bail, ensure},
        serde_json::{Value, json},
        std::{
            io::{BufRead, BufReader, Read, Write},
            os::unix::net::UnixStream,
            sync::Mutex,
            time::Duration,
        },
    };

    pub(super) struct Channel {
        generation: u64,
        inner: Mutex<(UnixStream, u64)>,
    }

    impl Channel {
        pub fn open(path: std::ffi::OsString) -> Result<Self> {
            let stream =
                UnixStream::connect(path).context("cannot reach managed control socket")?;
            stream.set_read_timeout(Some(Duration::from_secs(
                std::env::var("RYVZ_CONTROL_TIMEOUT")?
                    .parse::<u64>()?
                    .clamp(20, 86430),
            )))?;
            stream.set_write_timeout(Some(Duration::from_secs(5)))?;
            let generation = std::env::var("RYVZ_GENERATION")?.parse()?;
            Ok(Self {
                generation,
                inner: Mutex::new((stream, 0)),
            })
        }

        pub fn send(&self, mut event: Value) -> Result<()> {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| anyhow::anyhow!("lost control channel"))?;
            let (socket, sequence) = &mut *guard;
            *sequence += 1;
            event["generation"] = json!(self.generation);
            event["sequence"] = json!(sequence);
            serde_json::to_writer(&mut *socket, &event)?;
            socket.write_all(b"\n")?;
            let mut line = Vec::new();
            BufReader::new(socket.take(4096)).read_until(b'\n', &mut line)?;
            ensure!(line.last() == Some(&b'\n'), "lost control channel");
            let reply: Value = serde_json::from_slice(&line)?;
            ensure!(
                reply["sequence"] == *sequence && reply["generation"] == self.generation,
                "stale parent response"
            );
            if reply["granted"] != true {
                bail!(
                    "managed launch stopped ({})",
                    reply["reason"].as_str().unwrap_or("denied")
                );
            }
            Ok(())
        }
    }
}

pub(super) struct Control {
    #[cfg(all(feature = "orchestrator", target_os = "linux"))]
    channel: Option<channel::Channel>,
    pub heartbeat: Duration,
    pub managed: bool,
}

impl Control {
    pub fn connect(configured: bool) -> Result<Self> {
        let path = std::env::var_os("RYVZ_CONTROL_SOCKET");
        ensure!(
            path.is_none()
                || (configured && cfg!(all(feature = "orchestrator", target_os = "linux"))),
            "managed dispatch requires an isolated Linux team build"
        );
        let seconds = if path.is_some() {
            std::env::var("RYVZ_HEARTBEAT_SECONDS")?
                .parse::<u64>()?
                .clamp(1, 3600)
        } else {
            3600
        };
        Ok(Self {
            managed: path.is_some(),
            #[cfg(all(feature = "orchestrator", target_os = "linux"))]
            channel: path.map(channel::Channel::open).transpose()?,
            heartbeat: Duration::from_secs(seconds),
        })
    }

    fn send(&self, build: impl FnOnce() -> Result<Value>) -> Result<()> {
        #[cfg(all(feature = "orchestrator", target_os = "linux"))]
        if let Some(channel) = &self.channel {
            return channel.send(build()?);
        }
        let _ = build;
        Ok(())
    }

    pub fn event(
        &self,
        ticket: &Ticket,
        attempt: u8,
        event: &str,
        outcome: &str,
        defect: Option<&str>,
    ) -> Result<()> {
        self.send(|| {
            let packet = &ticket.packet;
            let profile = ticket.profile.as_ref().map(|driver| driver.describe()).unwrap_or_else(|| {
                json!({"agent":"checker","version":"flow-json.v1","mode":"unattended",
                    "backend":crate::execution::isolation::BACKEND,"profile_digest":packet["basis"]["checker"]})
            });
            Ok(json!({
                "event":event, "task":ticket.task, "invocation":format!("{}-{attempt}",ticket.task),
                "role":packet["role"], "profile":profile, "policy":packet["basis"]["policy"],
                "fingerprint":digest(&ticket.receipt)?, "outcome":outcome, "defect":defect,
            }))
        })
    }
}
