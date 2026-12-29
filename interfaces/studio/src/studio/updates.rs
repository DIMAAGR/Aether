//! One acquisition owns its feed order, timer and event subscription.
use super::*;

impl Studio {
    fn want(&self) -> Want {
        Want {
            page: self.page,
            batch: self.view.batch.clone(),
            threads: if self.page == Page::Runtime || self.page == Page::Qgk {
                self.view
                    .open
                    .iter()
                    .filter_map(|k| k.strip_prefix("pid:")?.parse().ok())
                    .collect()
            } else {
                vec![]
            },
            scope: self.view.scope.clone(),
            session: match self.page {
                Page::Qgk => self.view.gate_session.clone(),
                Page::Performance if self.view.perf == 4 => {
                    Some(SessionChoice::FrameChart(self.view.startup.clone()))
                }
                _ => self.view.session.clone().map(SessionChoice::Query),
            },
            github: self.prefs.github,
            epoch: self.epoch,
            turn: self.turn,
            held: self.data.loaded.keys().copied().collect(),
        }
    }
    pub fn feeds(&self) -> Vec<crate::collect::Feed> {
        self.want().feeds()
    }

    /// Replaces the collector task. Dropping the old one releases its timer,
    /// its kernel queue and the records only that page used.
    pub fn acquire(&mut self, cx: &mut Context<Self>) {
        self.turn += 1;
        let mut want = self.want();
        self.data.release(&want);
        if self.page != Page::Logs {
            self.shown_logs = None;
        }
        // release can evict feeds but cannot add them. Retain exactly the
        // surviving set so the collector will reload anything just evicted.
        want.held.retain(|feed| self.data.loaded.contains_key(feed));
        self.pump = None;
        // Scope changes keep the page mounted. Retire the previous view
        // before its replacement arrives, even if the window is hidden.
        if self.page == Page::Logs && !self.data.seen.contains(&Feed::Logs) {
            self.shown_logs = None;
            self.view.paused = None;
            self.view.record = None;
            self.tail = 0;
        }
        self.feeding = false;
        // A new turn can point to a different origin even with the same ID.
        self.data.frames = None;
        self.data.offer_report = Default::default();
        if self.root.is_none() || !self.visible {
            return;
        }
        self.feeding = true;
        let collector = self.collector.clone();
        self.pump = Some(cx.spawn(async move |this, cx| {
            let _ = pump(this, cx, collector, want).await;
        }));
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.epoch += 1;
        self.acquire(cx);
        cx.notify();
    }

    /// Announces what changed since the last look, never what was already there.
    fn announce(&mut self, cx: &mut Context<Self>) {
        let live: HashSet<String> = self.data.live().map(|s| s.id.clone()).collect();
        let batch = (!self.data.batch.name.is_empty())
            .then(|| (self.data.batch.name.clone(), self.data.batch.exit.is_some()));
        let Some((mut before, last)) = self.known.replace((live, batch)) else {
            return;
        };
        if self.prefs.notify_sessions
            && let Some((live, _)) = &self.known
        {
            // Reduce the retired set in place. Notifications need mutable
            // access to Studio, so they cannot borrow the new snapshot.
            before.retain(|id| !live.contains(id));
            for id in before.iter() {
                let Some(s) = self.data.session(id) else {
                    continue;
                };
                let (tone, what) = match s.state {
                    State::Interrupted => (Severity::Warn, "was interrupted"),
                    _ => (Severity::Info, "closed"),
                };
                let title = format!("{} {what}", s.app());
                let detail = format!(
                    "session {} · {}",
                    s.short(),
                    format::seconds(s.duration / 1000.)
                );
                self.notify(tone, title, detail, None, cx);
            }
        }
        if self.prefs.notify_tests
            && let Some((_, Some((name, true)))) = &self.known
            && last.as_ref().is_some_and(|(n, done)| n == name && !done)
        {
            let b = self.data.batch.clone();
            let failed = b.count("FAILED");
            let tone = if failed > 0 {
                Severity::Fail
            } else {
                Severity::Pass
            };
            let title = format!("Batch {} finished", aether_admin::history::short(name));
            let detail = format!("{} approved · {failed} failed", b.count("APPROVED"));
            self.notify(tone, title, detail, None, cx);
        }
    }
}

// A timer on an incomplete watch has to rediscover directories as well.
// Keep a faster page clock and return to event-only waiting once covered.
fn watch_timer(period: Option<Duration>, incomplete: bool) -> (Option<Duration>, bool) {
    if incomplete {
        (period.or(Some(Duration::from_secs(5))), false)
    } else {
        (period, true)
    }
}

async fn pump(
    this: WeakEntity<Studio>,
    cx: &mut AsyncApp,
    collector: Arc<Mutex<Collector>>,
    mut want: Want,
) -> gpui::Result<()> {
    let (wake, woken) = async_channel::bounded::<()>(1);
    let mut watch: Option<aether_admin::watch::Watch> = None;
    let mut beat = false;
    // Only page and github select feeds. Pinning a session changes its source,
    // never this turn's order. Re-evaluate cadence on every wake.
    let feeds = want.feeds();
    loop {
        for feed in feeds.iter().copied().filter(|f| !beat || f.beats()) {
            let (c, w) = (collector.clone(), want.clone());
            let change = cx
                .background_executor()
                .spawn(async move {
                    c.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .step(feed, &w, beat)
                })
                .await;
            this.update(cx, |this, cx| {
                if this.turn != want.turn {
                    return;
                }
                this.data.loaded.insert(feed, now());
                this.data.seen.insert(feed);
                this.updated = now();
                if let Some(change) = change {
                    change(&mut this.data);
                    if feed == Feed::Logs {
                        // release clears the binding on a scope change.
                        // An ordinary beat can keep the original path.
                        this.data
                            .log_scope
                            .get_or_insert_with(|| want.scope.clone());
                    }
                    // Sessions precede Focus in this acquisition. Resolve a CLI
                    // prefix against the published list before either reader.
                    if feed == Feed::Sessions && want.page == Page::Qgk
                        && let Some(target @ SessionChoice::Query(_)) = &mut this.view.gate_session
                    {
                        target.pin(&this.data.sessions);
                        want.session = Some(target.clone());
                    }
                    cx.notify();
                }
            })?;
        }
        this.update(cx, |this, cx| {
            if this.turn != want.turn {
                return;
            }
            this.announce(cx);
            cx.notify();
        })?;
        let (c, w) = (collector.clone(), want.clone());
        let ((paths, incomplete), period) = cx
            .background_executor()
            .spawn(async move {
                let c = c.lock().unwrap_or_else(|e| e.into_inner());
                (c.watched(&w), c.period(&w))
            })
            .await;
        if watch.as_ref().is_some_and(|w| w.failed()) {
            watch = None;
        } else if watch.as_ref().is_none_or(|w| !w.covers(&paths)) {
            let signal = wake.clone();
            watch = aether_admin::watch::Watch::new(&paths, move || {
                // One pending wakeup is enough, whatever the burst.
                let _ = signal.try_send(());
            })
            .ok();
            if watch.is_some() {
                // Compensate for changes between reading and registration.
                // A rejected watch must not wake its own next attempt.
                let _ = wake.try_send(());
            }
        }
        let count = watch.as_ref().map_or(0, |w| w.files());
        this.update(cx, |this, _| {
            if this.turn == want.turn {
                this.data.watched = count;
            }
        })?;
        if watch.is_none() {
            // A retired listener may still have a pending signal. Only the
            // timer paces recovery, followed by a full rediscovery.
            cx.background_executor()
                .timer(period.unwrap_or(Duration::from_secs(5)))
                .await;
            beat = false;
            continue;
        }
        let (period, ordinary) = watch_timer(period, incomplete);
        let timed = match period {
            Some(p) => {
                let timer = cx.background_executor().timer(p);
                matches!(
                    select(Box::pin(woken.recv()), Box::pin(timer)).await,
                    Either::Right(_)
                )
            }
            None => {
                let _ = woken.recv().await;
                false
            }
        };
        beat = timed && ordinary;
    }
}
