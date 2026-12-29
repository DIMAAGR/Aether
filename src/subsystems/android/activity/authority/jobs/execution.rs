use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// The ones that run are told to stop, and go when they did.
    pub(super) fn cancel_jobs(&mut self, chosen: impl Fn(&Job) -> bool) -> Result<(), Refusal> {
        let now = elapsed()?;
        let chosen = |job: &Job| !job.cancelled() && chosen(job);
        self.jobs
            .all
            .retain(|job| job.run.is_some() || !chosen(job));
        while let Some(at) = self.jobs.all.iter().position(&chosen) {
            self.stop_job(at, Stop::Cancelled, now);
        }
        Ok(())
    }

    fn stop_job(&mut self, at: usize, why: Stop, now: i64) {
        let network = self.facades.as_ref().and_then(Facades::network_id);
        let job = &mut self.jobs.all[at];
        let Some(run) = &mut job.run else { return };
        run.stopping = Some(why);
        run.until = now + STOP_TIMEOUT;
        let (id, service) = (run.id, run.service);
        let Some(service) = service else {
            // It never started, so there is nothing to stop.
            return self.end_job(id, why != Stop::Cancelled, now);
        };
        let run = job.run.as_ref().expect("it runs");
        let parameters = job.parameters(run, now, network);
        if let Err(error) = self.app.send(service, STOP_JOB, parameters) {
            eprintln!("jobs: stop: {error}");
            self.end_job(id, why != Stop::Cancelled, now);
        }
    }

    /// `closeAndCleanupJobLocked` and `onJobCompletedLocked`.
    fn end_job(&mut self, id: u64, again: bool, now: i64) {
        let Some(at) = self.jobs.running(id) else {
            return;
        };
        self.end_running_job(at, again, now);
    }

    fn end_running_job(&mut self, at: usize, again: bool, now: i64) {
        let job = &mut self.jobs.all[at];
        let run = job.run.take().expect("located active run");
        let id = run.id;
        let stop = run.stopping;
        eprintln!(
            "jobs: ended id={} again={again} stop={stop:?}",
            job.asked.id
        );
        match job.asked.period {
            _ if stop == Some(Stop::Cancelled) => drop(self.jobs.all.remove(at)),
            _ if again => job.retry(now, stop),
            Some(period) => job.next_period(now, period),
            None => drop(self.jobs.all.remove(at)),
        }
        if let Err(Refusal::Exception(_, reason)) = self.unbind_service(Holder::Job(id)) {
            eprintln!("jobs: unbind: {reason}");
        }
    }

    /// `IJobCallback`. A run that ended is heard and changes nothing.
    pub(in super::super) fn job_callback(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == PING {
            return Parcel::new(Vec::new(), Vec::new());
        }
        if call.code == INTERFACE {
            let mut name = Writer::default();
            name.string(CALLBACK);
            return Parcel::new(name.bytes, Vec::new());
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut act = || -> Result<(), Refusal> {
            (request.interface(CALLBACK)).map_err(|_| denied("interface"))?;
            let id = call.node - FIRST_JOB_NODE;
            if id >= self.jobs.issued {
                return Err(denied("unknown job"));
            }
            let job = request.i32().map_err(malformed)?;
            let running = self.jobs.running(id);
            if running.is_some_and(|at| self.jobs.all[at].asked.id != job) {
                return Err(denied("another job"));
            }
            let end = match call.code {
                ACKNOWLEDGE_START => (request.i32().map_err(malformed)? == 0).then_some(false),
                ACKNOWLEDGE_STOP | JOB_FINISHED => Some(request.i32().map_err(malformed)? != 0),
                // No work is queued.
                DEQUEUE_WORK | COMPLETE_WORK => {
                    reply.i32(0);
                    None
                }
                SET_NOTIFICATION => return Err(unanswered("notification of a job")),
                // How much was transferred, which decides nothing here.
                _ => None,
            };
            if let Some(again) = end {
                // Parsing and reading the clock cannot replace the checked
                // run. A stale callback still goes through both checks.
                let now = elapsed()?;
                if let Some(at) = running {
                    self.end_running_job(at, again, now);
                }
            }
            Ok(())
        };
        if let Err(Refusal::Exception(exception, reason)) = act() {
            eprintln!("jobs: callback code={}: {reason}", call.code);
            reply = Writer::default();
            reply.i32(exception).string(&reason).i32(0);
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    /// Start what is ready and stop what has to. When the next one is due.
    pub(in super::super) fn attend_jobs(&mut self) -> Option<Instant> {
        let empty = self.jobs.all.is_empty();
        if empty {
            self.jobs.news.borrow_mut().clear();
        }
        if empty || !self.bound() || self.drain.as_ref().is_some_and(|d| d.deadline.is_some()) {
            if let Some(facades) = &mut self.facades {
                facades.follow_network(false);
            }
            return None;
        }
        let now = Now::read().ok()?.elapsed;
        self.start_bound_jobs(now);
        let needs_network =
            |job: &Job| job.asked.network.is_some() && (job.run.is_some() || job.earliest <= now);
        let wanted = self.jobs.all.iter().any(needs_network);
        if let Some(facades) = &mut self.facades {
            facades.follow_network(wanted);
        }
        loop {
            let has = |asked: &Capabilities| {
                (self.facades.as_ref()).is_some_and(|f| f.network_has(asked))
            };
            let late = |job: &Job| {
                let run = job.run.as_ref()?;
                if run.until <= now {
                    return Some(Stop::Timeout);
                }
                let lost = job.asked.network.as_ref().is_some_and(|asked| !has(asked));
                // One that its deadline started never had the network.
                (lost && run.stopping.is_none() && !job.expired(now)).then_some(Stop::Network)
            };
            let Some((at, why)) = (self.jobs.all.iter().enumerate())
                .find_map(|(at, job)| late(job).map(|why| (at, why)))
            else {
                break;
            };
            match self.jobs.all[at].run.as_ref().expect("it runs") {
                run if run.stopping.is_some() => {
                    let id = run.id;
                    eprintln!("jobs: did not stop in time");
                    self.end_job(id, true, now);
                }
                _ => self.stop_job(at, why, now),
            }
        }
        while self.jobs.all.iter().filter(|job| job.run.is_some()).count() < MAX_RUNNING {
            let has = |asked: &Capabilities| {
                (self.facades.as_ref()).is_some_and(|f| f.network_has(asked))
            };
            let all = &self.jobs.all;
            let ready = |job: &Job| {
                let twin = |other: &Job| {
                    other.run.is_some() && other.is(job.namespace.as_deref(), job.asked.id)
                };
                job.run.is_none() && job.waits(now, has).is_none() && !all.iter().any(twin)
            };
            // Expedited ones first, then the oldest.
            let Some(at) = (0..all.len())
                .filter(|&at| ready(&all[at]))
                .min_by_key(|&at| (all[at].asked.flags & FLAG_EXPEDITED == 0, all[at].earliest))
            else {
                break;
            };
            self.bind_job(at, now);
        }
        self.start_bound_jobs(now);
        // A failed bind or timeout may have deferred the last interested
        // job. Check the surviving demand while finding the next deadline.
        let mut remaining = false;
        let next = (self.jobs.all.iter())
            .flat_map(|job| {
                remaining = remaining || needs_network(job);
                match &job.run {
                    Some(run) => [Some(run.until), None],
                    None => [
                        Some(job.earliest),
                        job.latest.filter(|_| job.asked.period.is_none()),
                    ],
                }
            })
            .flatten()
            .filter(|at| *at > now)
            .min();
        if remaining != wanted
            && let Some(facades) = &mut self.facades
        {
            facades.follow_network(remaining);
        }
        let next = next?;
        let left = Duration::from_millis((next - now).min(86_400_000) as u64);
        Instant::now().checked_add(left)
    }

    fn bind_job(&mut self, at: usize, now: i64) {
        let id = self.jobs.issued;
        self.jobs.issued += 1;
        let job = &mut self.jobs.all[at];
        job.run = Some(Run {
            id,
            service: None,
            until: now + MAX_RUN,
            stopping: None,
        });
        eprintln!("jobs: run id={}", job.asked.id);
        let intent = Intent {
            component: Some(job.asked.component.clone()),
            content_user_hint: -2,
            ..Default::default()
        };
        match self.bind_own(intent, Holder::Job(id), services::BIND_AUTO_CREATE) {
            Ok(true) => {}
            failed => {
                if let Err(Refusal::Exception(_, reason)) = failed {
                    eprintln!("jobs: service: {reason}");
                }
                self.end_job(id, true, now);
            }
        }
    }

    /// Give each service that came up its job.
    fn start_bound_jobs(&mut self, now: i64) {
        let network = self.facades.as_ref().and_then(Facades::network_id);
        loop {
            let news = std::mem::take(&mut *self.jobs.news.borrow_mut());
            if news.is_empty() {
                return;
            }
            for (id, service) in news {
                let Some(at) = self.jobs.running(id) else {
                    continue;
                };
                let Some(service) = service else {
                    eprintln!("jobs: its service is gone");
                    self.end_job(id, true, now);
                    continue;
                };
                let job = &mut self.jobs.all[at];
                let run = job.run.as_mut().expect("it runs");
                run.service = Some(service);
                let run = job.run.as_ref().expect("it runs");
                let parameters = job.parameters(run, now, network);
                if let Err(error) = self.app.send(service, START_JOB, parameters) {
                    eprintln!("jobs: start: {error}");
                    self.end_job(id, true, now);
                }
            }
        }
    }
}
