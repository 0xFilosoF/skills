//! A single owner serializes decisions. The poller, operators and dispatchers
//! report over bounded channels and never receive a database handle.

use {
    super::{
        Decision, Message, WorkCommand,
        config::Config,
        db::Db,
        job::{self, Event, ResultKind},
        now, operator,
        tracker::{Intake, Issue},
        workspace::{self, Project},
    },
    anyhow::{Context, Result, ensure},
    serde_json::{Value, json},
    std::{
        collections::BTreeMap,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    },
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
    delivering: BTreeMap<String, Arc<AtomicBool>>,
    reported: BTreeMap<String, String>,
    publishers: Arc<Semaphore>,
    intake: Intake,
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
        delivering: BTreeMap::new(),
        reported: BTreeMap::new(),
        publishers: Arc::new(Semaphore::new(config.settings.max_active_issues)),
        intake: Intake::default(),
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
        while !supervisor.active.is_empty() || !supervisor.delivering.is_empty() {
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
        self.intake = Intake::default();
        for cancel in self.delivering.values() {
            cancel.store(true, Ordering::Release);
        }
        for key in self.active.keys().cloned().collect::<Vec<_>>() {
            self.stop(&key, state).await?;
        }
        Ok(())
    }

    async fn stop(&mut self, key: &str, state: &'static str) -> Result<()> {
        if let Some(cancel) = self.delivering.get(key) {
            cancel.store(true, Ordering::Release);
        }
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

    async fn reconcile(&mut self, base: &str, mut issues: Vec<Issue>) -> Result<()> {
        self.db.recover(false).await?;
        self.db.attach(&self.config, base, &mut issues).await?;
        self.intake = Intake::new(&self.config, base, &issues)?;
        for (key, cancel) in &self.delivering {
            if !self.intake.contains(key) {
                cancel.store(true, Ordering::Release);
            }
        }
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
            if self.active.contains_key(&key) || self.delivering.contains_key(&key) {
                continue;
            }
            self.db.observe(issue, base, &self.config).await?;
            if let Some(reason) = excluded
                && self.db.available(&key).await?
            {
                // A tracker may link our PR and park the issue before GitHub's
                // create response arrives. Permit discovery only. No grant,
                // tracker update or remote mutation can use this snapshot.
                if matches!(reason, "existing_pr" | "ineligible_state")
                    && issue.delivery.as_ref().is_some_and(|j| j.discover())
                    && let Some(task) = self.db.delivery_task(&self.config, issue, base).await?
                {
                    self.publish(key, task);
                    continue;
                }
                self.db.exclude(&key, reason).await?;
            }
        }
        for issue in &issues {
            let key = issue.key();
            if !self.intake.contains(&key)
                || self.active.contains_key(&key)
                || self.delivering.contains_key(&key)
            {
                continue;
            }
            if let Some(task) = self.db.delivery_task(&self.config, issue, base).await? {
                self.publish(key, task);
            } else if let Some(generation) = self.db.claim(&self.config, issue).await? {
                self.start(issue.clone(), base.into(), generation);
            }
        }
        if self.config.tracker.reports_progress() {
            self.report(base, issues).await?;
        }
        Ok(())
    }

    async fn report(&mut self, base: &str, issues: Vec<Issue>) -> Result<()> {
        let stall = self.config.settings.no_progress_seconds;
        self.reported.retain(|key, _| self.intake.contains(key));
        for issue in issues {
            let key = issue.key();
            if !self.intake.contains(&key) || self.delivering.contains_key(&key) {
                continue;
            }
            let row = &self
                .db
                .list(Some(&issue.issue), stall, &self.intake)
                .await?[0];
            let Some(note) = super::status::note(row) else {
                continue;
            };
            let stamp = crate::hash::hash_bytes(note.as_bytes());
            if self.reported.get(&key) == Some(&stamp) {
                continue;
            }
            let started = row["generation"].as_i64().is_some_and(|n| n > 0);
            let cancel = Arc::new(AtomicBool::new(false));
            self.delivering.insert(key.clone(), cancel.clone());
            let capacity = self.publishers.clone();
            let config = self.config.clone();
            let base = base.to_owned();
            let tx = self.tx.clone();
            tokio::spawn(async move {
                let _permit = capacity.acquire().await;
                let result = tokio::task::spawn_blocking(move || -> Result<String> {
                    ensure!(!cancel.load(Ordering::Acquire), "report canceled");
                    let fresh = config
                        .tracker
                        .read()?
                        .into_iter()
                        .find(|row| row.key() == issue.key())
                        .context("ticket missing")?;
                    ensure!(
                        issue.refreshed(&config, fresh.clone())?
                            && workspace::base(&config)? == base
                            && !cancel.load(Ordering::Acquire),
                        "report superseded"
                    );
                    config.tracker.progress(&fresh, &note, started)?;
                    Ok(stamp)
                })
                .await;
                let _ = tx
                    .send(Message::Reported {
                        key,
                        stamp: result.ok().and_then(Result::ok),
                    })
                    .await;
            });
        }
        Ok(())
    }

    fn publish(&mut self, key: String, task: super::delivery::Task) {
        self.reported.remove(&key);
        let cancel = Arc::new(AtomicBool::new(false));
        self.delivering.insert(key.clone(), cancel.clone());
        let capacity = self.publishers.clone();
        let config = self.config.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let _permit = capacity.acquire().await;
            let journal = if cancel.load(Ordering::Acquire) {
                None
            } else {
                tokio::task::spawn_blocking(move || Box::new(task.run(&config, &cancel)))
                    .await
                    .ok()
            };
            let _ = tx.send(Message::Delivered { key, journal }).await;
        });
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
            Message::Reported { key, stamp } => {
                self.delivering.remove(&key);
                if let Some(value) = stamp {
                    self.reported.insert(key, value);
                } else {
                    tracing::warn!("tracker progress update deferred");
                }
            }
            Message::Delivered { key, journal } => {
                self.delivering.remove(&key);
                if let Some(journal) = journal {
                    self.db.save_delivery(&key, &journal).await?;
                }
            }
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
                let result=self.command(command,after,actor,refreshed.map(|value| *value)).await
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
                if self.intake.contains(key) && self.config.confirm().is_ok() =>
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
                self.intake.contains(key) && job.approval.is_none(),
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
            Submit { .. } => anyhow::bail!("submission is a host operation"),
            List { .. } => return self.db.list(None, stall, &self.intake).await,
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
            let (base, mut issue) = refreshed.context("no fresh tracker authorization")?;
            self.db
                .attach(&self.config, &base, std::slice::from_mut(&mut issue))
                .await?;
            ensure!(
                issue.key() == key && self.config.exclusion(&issue).is_none(),
                "identity or eligibility changed"
            );
            if let Some(live) = self.active.get(&key) {
                ensure!(
                    live.base == base && live.issue.same_assignment(&issue),
                    "approval superseded"
                );
            }
        }
        match command {
            Events { .. } => return self.db.events(&key, after).await,
            Show { .. } => {
                return Ok(self.db.list(Some(&name), stall, &self.intake).await?[0].take());
            }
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
                            self.intake.contains(&key) && !self.active.contains_key(&key),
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
            List { .. } | Submit { .. } => unreachable!(),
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
        ensure!(self.intake.contains(key), "issue unavailable");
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
