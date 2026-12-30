//! A single owner serializes decisions. The poller, operators and dispatchers
//! report over bounded channels and never receive a database handle.

use {
    super::{
        Decision, Message, WorkCommand,
        config::Config,
        db::Db,
        job::{self, Event, ResultKind},
        now, operator,
        tracker::Issue,
        workspace::{self, Project},
    },
    anyhow::{Context, Result, ensure},
    serde_json::{Value, json},
    std::{collections::BTreeMap, sync::Arc, time::Duration},
    tokio::{
        net::UnixListener,
        signal::unix::{SignalKind, signal},
        sync::{Semaphore, mpsc, watch},
        time::{MissedTickBehavior, interval, timeout},
    },
    tracing::Instrument,
};

struct Approval {
    id: String,
    expires: i64,
    event: Event,
    reply: Decision,
}

struct Live {
    generation: i64,
    issue: Issue,
    base: String,
    project: Option<Arc<Project>>,
    cancel: watch::Sender<bool>,
    stopping: Option<&'static str>,
    failure: Option<&'static str>,
    held: bool,
    approval: Option<Approval>,
    last_contact: i64,
}

struct Supervisor {
    db: Db,
    config: Arc<Config>,
    tx: mpsc::Sender<Message>,
    active: BTreeMap<String, Live>,
    online: bool,
    eligible: std::collections::BTreeSet<String>,
}

async fn refresh(config: Arc<Config>) -> Result<(String, Vec<Issue>)> {
    tokio::task::spawn_blocking(move || {
        let issues = config.tracker.read()?;
        Ok((workspace::base(&config)?, issues))
    })
    .await?
}

pub(super) async fn run(config: Arc<Config>, db: Db, listener: UnixListener) -> Result<()> {
    let (tx, mut rx) = mpsc::channel(128);
    let mut supervisor = Supervisor {
        config: config.clone(),
        db,
        tx: tx.clone(),
        active: BTreeMap::new(),
        online: false,
        eligible: Default::default(),
    };
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut poll = interval(Duration::from_secs(config.settings.poll_seconds));
    let mut timer = interval(Duration::from_secs(1));
    poll.set_missed_tick_behavior(MissedTickBehavior::Skip);
    timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let (send, mut snapshots) = mpsc::channel(1);
    let capacity = Arc::new(Semaphore::new(32));
    let mut refreshing = false;
    tracing::info!("supervisor ready");
    loop {
        tokio::select! {
            _=term.recv()=>break,
            _=interrupt.recv()=>break,
            _=poll.tick(),if !refreshing=>{
                refreshing=true;
                let send=send.clone();
                let config=config.clone();
                tokio::spawn(async move {let _=send.send(refresh(config).await).await;});
            }
            Some(snapshot)=snapshots.recv()=>{
                refreshing=false;
                match snapshot {
                    Ok((base,issues))=>supervisor.reconcile(&base,issues).await?,
                    Err(_)=>{
                        tracing::warn!("tracker or trusted base unavailable, admissions suspended");
                        supervisor.suspend("queued").await?;
                    }
                }
            }
            _=timer.tick()=>supervisor.tick().await?,
            Some(message)=rx.recv()=>supervisor.handle(message).await?,
            socket=listener.accept()=>{
                let (stream,_)=socket?;
                if let Ok(permit)=capacity.clone().try_acquire_owned() {
                    let tx=tx.clone();
                    let config=config.clone();
                    tokio::spawn(async move {
                        let _permit=permit;
                        let _=timeout(Duration::from_secs(24),operator::handle(stream,tx,config)).await;
                    });
                }
            }
        }
    }
    drop(listener);
    tracing::info!("stopping admissions and draining dispatchers");
    supervisor.suspend("queued").await?;
    let grace = Duration::from_secs(config.settings.shutdown_grace_seconds);
    let drain = async {
        while !supervisor.active.is_empty() {
            supervisor
                .handle(rx.recv().await.context("lost dispatch channel")?)
                .await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    match timeout(grace, drain).await {
        Ok(result) => result?,
        Err(_) => {
            for key in supervisor.active.keys() {
                supervisor.db.stop(key, "lost").await?;
            }
        }
    }
    Ok(())
}

impl Supervisor {
    async fn suspend(&mut self, state: &'static str) -> Result<()> {
        self.online = false;
        self.eligible.clear();
        for key in self.active.keys().cloned().collect::<Vec<_>>() {
            self.stop(&key, state).await?;
        }
        Ok(())
    }

    async fn stop(&mut self, key: &str, state: &'static str) -> Result<()> {
        let Some(live) = self.active.get_mut(key) else {
            return self.db.stop(key, state).await;
        };
        if live.stopping.is_none() {
            live.stopping = Some(state);
            self.db.state(key, "stopping", Some(state)).await?;
            if let Some(approval) = live.approval.take() {
                let _ = approval.reply.send(Some(state));
            }
            let _ = live.cancel.send(true);
        }
        Ok(())
    }

    async fn tick(&mut self) -> Result<()> {
        for key in self.active.keys().cloned().collect::<Vec<_>>() {
            let live = &self.active[&key];
            if live.stopping.is_some() {
                continue;
            }
            if let Some(approval) = &live.approval {
                if approval.expires <= now() {
                    self.db.reject(&key, &approval.id, None).await?;
                    self.stop(&key, "paused").await?;
                }
            } else if now() - live.last_contact > self.config.settings.lost_contact_seconds as i64 {
                self.stop(&key, "contact_lost").await?;
            }
        }
        Ok(())
    }

    async fn reconcile(&mut self, base: &str, issues: Vec<Issue>) -> Result<()> {
        self.db.recover(false).await?;
        self.online = true;
        self.eligible.clear();
        let latest: BTreeMap<_, _> = issues.iter().map(|issue| (issue.key(), issue)).collect();
        for key in self.active.keys().cloned().collect::<Vec<_>>() {
            let live = &self.active[&key];
            if latest.get(&key).is_none_or(|issue| {
                !issue.same_assignment(&live.issue)
                    || base != live.base
                    || self.config.exclusion(issue).is_some()
            }) {
                self.stop(&key, "queued").await?;
            }
        }
        self.db.missing(&issues).await?;
        // Release confirmed terminal reservations before considering new work.
        for issue in &issues {
            let key = issue.key();
            let excluded = self.config.exclusion(issue);
            if excluded.is_none() {
                self.eligible.insert(key.clone());
            }
            if self.active.contains_key(&key) {
                continue;
            }
            self.db.observe(issue, base, &self.config).await?;
            if let Some(reason) = excluded
                && self.db.available(&key).await?
            {
                self.db.exclude(&key, reason).await?;
            }
        }
        for issue in issues {
            let key = issue.key();
            if !self.eligible.contains(&key) || self.active.contains_key(&key) {
                continue;
            }
            if let Some(generation) = self.db.claim(&self.config, &issue).await? {
                self.start(issue, base.into(), generation);
            }
        }
        Ok(())
    }

    fn start(&mut self, issue: Issue, base: String, generation: i64) {
        let key = issue.key();
        let (cancel, rx) = watch::channel(false);
        self.active.insert(
            key.clone(),
            Live {
                generation,
                issue: issue.clone(),
                base: base.clone(),
                project: None,
                cancel,
                stopping: None,
                failure: None,
                held: false,
                approval: None,
                last_contact: now(),
            },
        );
        let config = self.config.clone();
        let tx = self.tx.clone();
        let span = tracing::info_span!("dispatch",issue=%issue.issue,generation);
        tokio::spawn(
            async move {
                let result = job::run(config, issue, base, generation, tx.clone(), rx)
                    .await
                    .unwrap_or_else(|_| {
                        tracing::warn!("configuration, workspace or handoff failed");
                        ResultKind::Failed("validation_failed")
                    });
                let _ = tx
                    .send(Message::Finished {
                        key,
                        generation,
                        result,
                    })
                    .await;
            }
            .instrument(span),
        );
    }

    async fn handle(&mut self, message: Message) -> Result<()> {
        match message {
            Message::Spawned {
                key,
                generation,
                pid,
                project,
            } => {
                if let Some(live) = self.active.get_mut(&key)
                    && live.generation == generation
                {
                    self.db.dispatcher(&key, generation, pid).await?;
                    live.project = Some(project);
                    live.last_contact = now();
                }
            }
            Message::Event { key, event, reply } => {
                if self.event(&key, event, reply).await.is_err() {
                    tracing::warn!("invalid or revoked dispatcher event");
                    self.stop(&key, "control_lost").await?;
                }
            }
            Message::Finished {
                key,
                generation,
                result,
            } => {
                if self
                    .active
                    .get(&key)
                    .is_some_and(|job| job.generation == generation)
                {
                    self.finish(&key, result).await?;
                }
            }
            Message::Operator {
                command,
                refreshed,
                after,
                actor,
                reply,
            } => {
                let result=self.command(command,after,actor,refreshed).await
                    .map_err(|_|"unknown issue or unavailable action. Check work show and the current request");
                let _ = reply.send(result);
            }
        }
        Ok(())
    }

    async fn finish(&mut self, key: &str, result: ResultKind) -> Result<()> {
        let job = self.active.remove(key).context("unknown worker")?;
        if matches!(result, ResultKind::Lost) {
            return self.db.stop(key, "lost").await;
        }
        if let Some(state) = job.stopping {
            return self.db.stop(key, state).await;
        }
        if job.held {
            return self.db.stop(key, "held").await;
        }
        if let Some(reason) = job.failure {
            if reason == "transient" && matches!(result, ResultKind::Failed("dispatcher_failed")) {
                return self.db.backoff(key).await;
            }
            return self.db.stop(key, reason).await;
        }
        match result {
            ResultKind::Review { snapshot, head }
                if self.online && self.eligible.contains(key) && self.config.confirm().is_ok() =>
            {
                self.db.review(key, job.generation, &snapshot, &head).await
            }
            ResultKind::Failed(reason) => self.db.stop(key, reason).await,
            _ => self.db.stop(key, "queued").await,
        }
    }

    async fn event(&mut self, key: &str, event: Event, reply: Decision) -> Result<()> {
        let Some(job) = self.active.get_mut(key) else {
            return Ok(());
        };
        if job.generation != event.generation || job.stopping.is_some() {
            let _ = reply.send(Some("revoked"));
            return Ok(());
        }
        let project = job.project.as_ref().context("missing project")?;
        event.validate(project)?;
        tracing::debug!(generation=job.generation,task=%event.task,invocation=%event.invocation,event=%event.event,"dispatcher event");
        job.last_contact = now();
        if event.event == "request_start" {
            ensure!(
                self.online && self.eligible.contains(key) && job.approval.is_none(),
                "grant suspended"
            );
            self.config.confirm()?;
            if let Some(reason) = job.failure {
                let _ = reply.send(Some(reason));
                return Ok(());
            }
            let route = &self.config.host.routes[&job.issue.route];
            if route.approval_tasks.contains(&event.task) {
                let seconds = self
                    .config
                    .settings
                    .approval_seconds
                    .min(self.config.settings.timeout_seconds.into());
                let expires = now() + seconds as i64;
                let id = self.db.request(key, &event, expires).await?;
                job.approval = Some(Approval {
                    id,
                    expires,
                    reply,
                    event,
                });
                return Ok(());
            }
            let denial = self.db.grant(&self.config, key, &event, None).await?;
            job.failure = denial;
            let _ = reply.send(denial);
        } else {
            // A denied launch never had a started event. Keep the durable reason.
            if event.event != "failed" || job.failure.is_none() {
                self.db
                    .record(key, &event, self.config.settings.timeout_seconds)
                    .await?;
                if event.outcome == "held" {
                    job.held = true;
                }
                if event.event == "failed" {
                    job.failure = Some(match event.outcome.as_str() {
                        "transient" => "transient",
                        _ => "contract",
                    });
                }
            }
            let _ = reply.send(None);
        }
        Ok(())
    }

    async fn command(
        &mut self,
        command: WorkCommand,
        after: i64,
        actor: u32,
        refreshed: Option<(String, Issue)>,
    ) -> Result<Value> {
        use WorkCommand::*;
        let stall = self.config.settings.no_progress_seconds;
        let name = match &command {
            List { .. } => return self.db.list(None, stall).await,
            Show { issue, .. }
            | Events { issue, .. }
            | Pause { issue, .. }
            | Resume { issue, .. }
            | Cancel { issue, .. }
            | Approve { issue, .. }
            | Reject { issue, .. } => issue.clone(),
        };
        let key = self.db.identity(&name).await?;
        if matches!(command, Approve { .. } | Resume { .. }) {
            let (base, issue) = refreshed.context("no fresh tracker authorization")?;
            ensure!(issue.key() == key, "identity changed");
            if let Some(live) = self.active.get(&key) {
                ensure!(
                    live.base == base && live.issue.same_assignment(&issue),
                    "approval superseded"
                );
            }
        }
        match command {
            Events { .. } => return self.db.events(&key, after).await,
            Show { .. } => return Ok(self.db.list(Some(&name), stall).await?[0].take()),
            Approve { request, .. } => self.approval(&key, actor, &request, true).await?,
            Reject { request, .. } => self.approval(&key, actor, &request, false).await?,
            Pause { ref reason, .. } | Resume { ref reason, .. } | Cancel { ref reason, .. } => {
                ensure!(
                    !reason.trim().is_empty()
                        && reason.len() <= 256
                        && !reason.chars().any(char::is_control),
                    "invalid reason"
                );
                crate::rules::files::scan(reason)?;
                let action = match command {
                    Resume { .. } => {
                        ensure!(
                            self.online
                                && self.eligible.contains(&key)
                                && !self.active.contains_key(&key),
                            "issue is not eligible"
                        );
                        "resume"
                    }
                    Pause { .. } => "pause",
                    _ => "cancel",
                };
                self.db.control(&key, action, actor, reason).await?;
                if action != "resume" {
                    self.stop(
                        &key,
                        if action == "pause" {
                            "paused"
                        } else {
                            "canceled"
                        },
                    )
                    .await?;
                }
            }
            List { .. } => unreachable!(),
        }
        Ok(json!({"issue":name,"acknowledged":true}))
    }

    async fn approval(&mut self, key: &str, actor: u32, request: &str, allow: bool) -> Result<()> {
        let live = self.active.get_mut(key).context("no worker")?;
        let approval = live.approval.as_ref().context("no pending request")?;
        ensure!(
            approval.id == request && approval.expires > now() && live.stopping.is_none(),
            "stale approval"
        );
        if !allow {
            self.db.reject(key, request, Some(actor)).await?;
            return self.stop(key, "paused").await;
        }
        ensure!(
            self.online && self.eligible.contains(key),
            "issue unavailable"
        );
        self.config.confirm()?;
        let denial = self
            .db
            .grant(&self.config, key, &approval.event, Some((request, actor)))
            .await?;
        self.db.resume_grants(key).await?;
        let approval = live.approval.take().context("request disappeared")?;
        live.failure = denial;
        live.last_contact = now();
        let _ = approval.reply.send(denial);
        Ok(())
    }
}
