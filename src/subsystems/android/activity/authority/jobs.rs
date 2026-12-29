//! `JobSchedulerService` for the app of a session with a window (ADR 118).
//!
//! A job runs while the app is open, when its delay, deadline, network and
//! charge allow it. It ends with the session, as r1 ends it with a force
//! stop. Nothing here polls: the session wakes for the next time a job names
//! and for a change of the network.
use super::services::Holder;
use super::*;
use crate::android::{
    binder::bundle::PrivateExtras,
    facades::{Capabilities, Now},
};
use std::{cell::RefCell, time::Duration};

/// One `IJobCallback` for each run, never used again.
pub(super) const FIRST_JOB_NODE: u64 = 1 << 38;
const LAST_JOB_NODE: u64 = 1 << 39;

const EX_NULL_POINTER: i32 = -4;
const DESCRIPTOR: &str = "android.app.job.IJobScheduler";
const SCHEDULE: u32 = 1;
const ENQUEUE: u32 = 2;
const CANCEL: u32 = 4;
const CANCEL_ALL: u32 = 5;
const CANCEL_ALL_IN_NAMESPACE: u32 = 6;
const GET_ALL_PENDING: u32 = 7;
const GET_ALL_PENDING_IN_NAMESPACE: u32 = 8;
const GET_PENDING: u32 = 9;
const GET_PENDING_REASON: u32 = 10;
const CAN_RUN_USER_INITIATED: u32 = 11;

const RESULT_FAILURE: i32 = 0;
const RESULT_SUCCESS: i32 = 1;
const REASON_EXECUTING: i32 = -1;
const REASON_INVALID_JOB_ID: i32 = -2;
const REASON_UNDEFINED: i32 = 0;
const REASON_CONNECTIVITY: i32 = 6;
const REASON_DEVICE_IDLE: i32 = 8;
const REASON_MINIMUM_LATENCY: i32 = 9;

const JOB_INFO: &str = "android.app.job.JobInfo";
const COMPONENT: &str = "android.content.ComponentName";
const BIND_JOB_SERVICE: &str = "android.permission.BIND_JOB_SERVICE";
const BOOT_COMPLETED: &str = "android.permission.RECEIVE_BOOT_COMPLETED";
const NETWORK_STATE: &str = "android.permission.ACCESS_NETWORK_STATE";
const UPSIDE_DOWN_CAKE: i32 = 34;

const CONSTRAINT_DEVICE_IDLE: i32 = 1 << 2;
const FLAG_EXPEDITED: i32 = 1 << 4;
const FLAG_USER_INITIATED: i32 = 1 << 5;
const BACKOFF_LINEAR: i32 = 0;

/// `JobSchedulerService.MAX_JOBS_PER_APP`.
const MAX_JOBS: usize = 150;
/// `JobConcurrencyManager` on a device with this much memory.
const MAX_RUNNING: usize = 16;
const MINUTE: i64 = 60_000;
/// `JobInfo.MIN_BACKOFF_MILLIS` and `MAX_BACKOFF_DELAY_MILLIS`.
const BACKOFF: std::ops::RangeInclusive<i64> = 10_000..=5 * 60 * MINUTE;
const MIN_PERIOD: i64 = 15 * MINUTE;
const MIN_FLEX: i64 = 5 * MINUTE;
/// `RUNTIME_FREE_QUOTA_MAX_LIMIT_MS`, then `OP_TIMEOUT_MILLIS` to stop.
const MAX_RUN: i64 = 30 * MINUTE;
const STOP_TIMEOUT: i64 = 8_000;

const SERVICE: &str = "android.app.job.IJobService";
const START_JOB: u32 = 1;
const STOP_JOB: u32 = 2;

const CALLBACK: &str = "android.app.job.IJobCallback";
const ACKNOWLEDGE_START: u32 = 3;
const ACKNOWLEDGE_STOP: u32 = 4;
const DEQUEUE_WORK: u32 = 5;
const COMPLETE_WORK: u32 = 6;
const JOB_FINISHED: u32 = 7;
const SET_NOTIFICATION: u32 = 10;

/// `JobParameters.STOP_REASON_*` with its `INTERNAL_STOP_REASON_*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Cancelled,
    Timeout,
    Network,
}

impl Stop {
    fn reasons(self) -> (i32, i32, &'static str) {
        match self {
            Self::Cancelled => (1, 0, "cancelled by the app"),
            Self::Timeout => (3, 3, "timeout"),
            Self::Network => (7, 1, "connectivity"),
        }
    }
}

struct Run {
    id: u64,
    /// The `IJobService`, once the service gave it.
    service: Option<u32>,
    /// When it has run for too long, or did not stop.
    until: i64,
    stopping: Option<Stop>,
}

/// What the app asked, as it wrote it and as it is read.
#[derive(Default)]
struct Asked {
    parcel: Vec<u8>,
    id: i32,
    extras: PrivateExtras,
    transient: PrivateExtras,
    component: (String, String),
    constraints: i32,
    network: Option<Capabilities>,
    latency: i64,
    deadline: Option<i64>,
    /// The interval and how much of its end the job may use.
    period: Option<(i64, i64)>,
    persisted: bool,
    backoff: (i64, i32),
    flags: i32,
}

struct Job {
    namespace: Option<String>,
    asked: Asked,
    /// In `SystemClock.elapsedRealtime`.
    earliest: i64,
    latest: Option<i64>,
    failures: u32,
    run: Option<Run>,
}

#[derive(Default)]
pub(super) struct Jobs {
    all: Vec<Job>,
    issued: u64,
    /// What the services told of the connections of these runs.
    news: RefCell<Vec<(u64, Option<u32>)>>,
}

pub(super) fn owns(node: u64) -> bool {
    (FIRST_JOB_NODE..LAST_JOB_NODE).contains(&node)
}

pub(super) fn known(code: u32) -> bool {
    matches!(code, 1..=SET_NOTIFICATION | PING | INTERFACE)
}

impl Asked {
    /// `JobInfo(Parcel)`. `None` for a job that this session cannot keep, and
    /// why.
    fn read(call: &Call<'_>, r: &mut Reader<'_>) -> io::Result<Result<Self, &'static str>> {
        let start = r.position() as usize;
        let id = r.i32()?;
        let extras = PrivateExtras::read(r)?.unwrap_or_default();
        let transient = PrivateExtras::read(r)?.unwrap_or_default();
        if !call.objects.is_empty() {
            return Ok(Err("extras with objects"));
        }
        if r.i32()? != 0 {
            return Ok(Err("clip data"));
        }
        if r.nullable_string()?.as_deref() != Some(COMPONENT) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let component = (r.string()?, r.string()?);
        let constraints = r.i32()?;
        if r.i32()? > 0 {
            return Ok(Err("content trigger"));
        }
        let _content_delays = [r.i64()?, r.i64()?];
        let network = match r.i32()? {
            0 => None,
            _ => match Capabilities::read(r) {
                Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                    return Ok(Err("network request"));
                }
                read => {
                    let network = read?;
                    // Legacy type, request id and its kind.
                    let _ = (r.i32()?, r.i32()?, r.string()?);
                    Some(network)
                }
            },
        };
        let _bytes = [r.i64()?, r.i64()?, r.i64()?];
        let [latency, delay] = [r.i64()?, r.i64()?];
        let [periodic, persisted] = [r.i32()? == 1, r.i32()? == 1];
        let [interval, flex] = [r.i64()?, r.i64()?];
        let backoff = (r.i64()?, r.i32()?);
        let [_early, late] = [r.i32()? == 1, r.i32()? == 1];
        let _bias = r.i32()?;
        let _priority = r.i32()?;
        let flags = r.i32()?;
        let tags = r.i32()?;
        if !(0..=32).contains(&tags) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        for _ in 0..tags {
            r.string()?;
        }
        r.nullable_string()?;
        if flags & FLAG_USER_INITIATED != 0 {
            return Ok(Err("started by the user"));
        }
        // `JobInfo.getIntervalMillis` and `getFlexMillis`.
        let period = periodic.then(|| {
            let interval = interval.max(MIN_PERIOD);
            let flex = flex.max(interval / 20).max(MIN_FLEX).min(interval);
            (interval, flex)
        });
        Ok(Ok(Self {
            parcel: call.parcel[start..r.position() as usize].to_vec(),
            id,
            extras,
            transient,
            component,
            constraints,
            network,
            latency: latency.max(0),
            deadline: (late && !periodic).then_some(delay.max(0)),
            period,
            persisted,
            backoff,
            flags,
        }))
    }
}

impl Job {
    /// `JobStatus.createFromJobInfo`.
    fn new(namespace: Option<String>, asked: Asked, now: i64) -> Self {
        let (earliest, latest) = match asked.period {
            Some((interval, flex)) => (now + interval - flex, Some(now + interval)),
            None => (
                now.saturating_add(asked.latency),
                asked.deadline.map(|delay| now.saturating_add(delay)),
            ),
        };
        Self {
            namespace,
            asked,
            earliest,
            latest,
            failures: 0,
            run: None,
        }
    }

    fn is(&self, namespace: Option<&str>, id: i32) -> bool {
        self.asked.id == id && self.namespace.as_deref() == namespace
    }

    /// An old run of a job that the app cancelled or replaced.
    fn cancelled(&self) -> bool {
        (self.run.as_ref()).is_some_and(|run| run.stopping == Some(Stop::Cancelled))
    }

    /// The deadline stands above the rest, but not the one of a period.
    fn expired(&self, now: i64) -> bool {
        self.asked.period.is_none() && self.latest.is_some_and(|latest| latest <= now)
    }

    /// What it waits for, as `PENDING_JOB_REASON_*`. The app is told that the
    /// Mac is charged and has room, and that it is never idle.
    fn waits(&self, now: i64, network: impl Fn(&Capabilities) -> bool) -> Option<i32> {
        if self.expired(now) {
            None
        } else if self.earliest > now {
            Some(REASON_MINIMUM_LATENCY)
        } else if self.asked.constraints & CONSTRAINT_DEVICE_IDLE != 0 {
            Some(REASON_DEVICE_IDLE)
        } else if self.asked.network.as_ref().is_some_and(|asked| !network(asked)) {
            Some(REASON_CONNECTIVITY)
        } else {
            None
        }
    }

    /// `getRescheduleJobForFailureLocked`.
    fn retry(&mut self, now: i64, stop: Option<Stop>) {
        self.latest = None;
        // The system stopped it, which costs the job nothing.
        if stop == Some(Stop::Network) {
            self.earliest = now;
            return;
        }
        self.failures += 1;
        let (initial, policy) = self.asked.backoff;
        let initial = initial.max(*BACKOFF.start());
        let delay = match policy {
            BACKOFF_LINEAR => initial.saturating_mul(self.failures.into()),
            _ => initial.saturating_mul(1 << (self.failures - 1).min(30)),
        };
        self.earliest = now + delay.min(*BACKOFF.end());
    }

    /// `getRescheduleJobForPeriodic`: the end of the next period.
    fn next_period(&mut self, now: i64, (interval, flex): (i64, i64)) {
        let latest = self.latest.unwrap_or(now);
        let missed = (now - latest).max(0) / interval;
        let latest = latest + (missed + 1) * interval;
        self.latest = Some(latest);
        self.earliest = latest - flex;
        self.failures = 0;
    }

    /// `JobParameters.writeToParcel`.
    fn parameters(&self, run: &Run, now: i64, network: Option<i32>) -> Parcel {
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(SERVICE).i32(1).i32(self.asked.id);
        write_optional(&mut w, self.namespace.as_deref());
        self.asked.extras.write(&mut w);
        self.asked.transient.write(&mut w);
        w.i32(0); // clip data
        push_binder(&mut w, &mut objects, FIRST_JOB_NODE + run.id);
        w.i32(self.expired(now).into());
        w.i32((self.asked.flags & FLAG_EXPEDITED != 0).into()).i32(0);
        w.i32(-1).i32(-1); // what triggered it
        match network.filter(|_| self.asked.network.is_some()) {
            Some(id) => w.i32(1).i32(id),
            None => w.i32(0),
        };
        match run.stopping.map(Stop::reasons) {
            Some((reason, internal, text)) => w.i32(reason).i32(internal).string(text),
            None => w.i32(0).i32(-1).i32(-1),
        };
        Parcel::new(w.bytes, objects)
    }
}

fn write_optional(w: &mut Writer, text: Option<&str>) {
    match text {
        Some(text) => w.string(text),
        None => w.i32(-1),
    };
}

/// A `ParceledListSlice<JobInfo>`, whole.
fn write_jobs(w: &mut Writer, jobs: &[&Job]) {
    w.i32(1).i32(jobs.len() as i32);
    if !jobs.is_empty() {
        w.string(JOB_INFO);
    }
    for job in jobs {
        w.i32(1).bytes.extend_from_slice(&job.asked.parcel);
    }
}

impl Jobs {
    pub(super) fn tell(&self, id: u64, service: Option<u32>) {
        self.news.borrow_mut().push((id, service));
    }

    /// `getPendingJobs`: with the ones that run, without the replaced ones.
    fn pending(&self) -> impl Iterator<Item = &Job> {
        self.all.iter().filter(|job| !job.cancelled())
    }

    fn running(&self, id: u64) -> Option<usize> {
        let same = |job: &Job| job.run.as_ref().is_some_and(|run| run.id == id);
        self.all.iter().position(same)
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn job_call(&mut self, call: &Call<'_>) -> Parcel {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        reply.i32(0);
        if let Err(Refusal::Exception(exception, reason)) =
            self.job_request(call, &mut request, &mut reply)
        {
            eprintln!("jobs: code={}: {reason}", call.code);
            reply = Writer::default();
            reply.i32(exception).string(&reason).i32(0);
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn job_request(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        (request.interface(DESCRIPTOR)).map_err(|_| denied("interface"))?;
        let namespace = match call.code {
            CANCEL_ALL | GET_ALL_PENDING => None,
            _ => request.nullable_string().map_err(malformed)?,
        };
        if matches!(call.code, SCHEDULE | ENQUEUE) {
            if request.i32().map_err(malformed)? != 1 {
                return Err(Refusal::Exception(EX_NULL_POINTER, "null job".into()));
            }
            let result = self.schedule_job(call, namespace, request)?;
            reply.i32(result);
            return Ok(());
        }
        let id = match call.code {
            CANCEL | GET_PENDING | GET_PENDING_REASON => request.i32().map_err(malformed)?,
            _ => 0,
        };
        if !request.is_empty() || !call.objects.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let namespace = namespace.as_deref();
        match call.code {
            CANCEL => self.cancel_jobs(|job| job.is(namespace, id))?,
            CANCEL_ALL => self.cancel_jobs(|_| true)?,
            CANCEL_ALL_IN_NAMESPACE => {
                self.cancel_jobs(|job| job.namespace.as_deref() == namespace)?;
            }
            GET_ALL_PENDING => {
                let mut spaces: Vec<Option<&str>> = Vec::new();
                for job in self.jobs.pending() {
                    if !spaces.contains(&job.namespace.as_deref()) {
                        spaces.push(job.namespace.as_deref());
                    }
                }
                reply.i32(spaces.len() as i32);
                // Keep first-seen namespace order and reuse one scratch list
                // of borrowed jobs across all slices of the same reply.
                let mut group = Vec::new();
                for space in spaces {
                    write_optional(reply, space);
                    group.clear();
                    let inside = |job: &&Job| job.namespace.as_deref() == space;
                    group.extend(self.jobs.pending().filter(inside));
                    write_jobs(reply, &group);
                }
            }
            GET_ALL_PENDING_IN_NAMESPACE => {
                let inside = |job: &&Job| job.namespace.as_deref() == namespace;
                write_jobs(reply, &self.jobs.pending().filter(inside).collect::<Vec<_>>());
            }
            GET_PENDING => match self.jobs.pending().find(|job| job.is(namespace, id)) {
                Some(job) => reply.i32(1).bytes.extend_from_slice(&job.asked.parcel),
                None => {
                    reply.i32(0);
                }
            },
            GET_PENDING_REASON => {
                let now = elapsed()?;
                let met = |asked: &Capabilities| {
                    (self.facades.as_ref()).is_some_and(|f| f.network_has(asked))
                };
                let job = self.jobs.pending().find(|job| job.is(namespace, id));
                reply.i32(match job {
                    None => REASON_INVALID_JOB_ID,
                    Some(job) if job.run.is_some() => REASON_EXECUTING,
                    Some(job) => job.waits(now, met).unwrap_or(REASON_UNDEFINED),
                });
            }
            CAN_RUN_USER_INITIATED => {
                if namespace != Some(self.start.bind.package_name.as_str()) {
                    return Err(denied("job package outside session"));
                }
                reply.i32(0);
            }
            code => return Err(unanswered(format!("job scheduler code {code}"))),
        }
        Ok(())
    }

    fn schedule_job(
        &mut self,
        call: &Call<'_>,
        namespace: Option<String>,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        let illegal = |reason: String| Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason);
        let refused = |why: &str| {
            eprintln!("jobs: not scheduled: {why}");
            Ok(RESULT_FAILURE)
        };
        if self.start.background {
            return refused("no window");
        }
        if call.code == ENQUEUE {
            return refused("a queue of work");
        }
        let asked = match Asked::read(call, request).map_err(malformed)? {
            Ok(asked) => asked,
            Err(why) => return refused(why),
        };
        if !request.is_empty() {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        // `enforceValidJobRequest`.
        let (package, class) = &asked.component;
        let service = Intent {
            component: Some(asked.component.clone()),
            ..Default::default()
        };
        let Some((_, info)) = self.service_info(&service)? else {
            return Err(illegal(format!("No such service {package}/{class}")));
        };
        if info.permission.as_deref() != Some(BIND_JOB_SERVICE) {
            return Err(illegal(format!(
                "Scheduled service {package}/{class} does not require {BIND_JOB_SERVICE} permission"
            )));
        }
        if asked.persisted && !self.job_permission(BOOT_COMPLETED)? {
            return Err(illegal(format!(
                "Requested job cannot be persisted without holding {BOOT_COMPLETED} permission"
            )));
        }
        if asked.network.is_some()
            && self.start.bind.info.target_sdk_version >= UPSIDE_DOWN_CAKE
            && !self.job_permission(NETWORK_STATE)?
        {
            return Err(denied(&format!(
                "{NETWORK_STATE} required for jobs with a connectivity constraint"
            )));
        }
        let same = |job: &Job| job.is(namespace.as_deref(), asked.id);
        if !self.jobs.pending().any(same) && self.jobs.pending().count() >= MAX_JOBS {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                format!("Apps may not schedule more than {MAX_JOBS} distinct jobs"),
            ));
        }
        let now = elapsed()?;
        self.cancel_jobs(same)?;
        self.jobs.all.push(Job::new(namespace, asked, now));
        Ok(RESULT_SUCCESS)
    }

    fn job_permission(&self, name: &str) -> Result<bool, Refusal> {
        let uid = self.start.uid;
        let answer = self.start.permissions.check(Some(name), uid, 0, uid);
        Ok(answer.map_err(|error| unanswered(error.to_string()))? == 0)
    }

    /// The ones that run are told to stop, and go when they did.
    fn cancel_jobs(&mut self, chosen: impl Fn(&Job) -> bool) -> Result<(), Refusal> {
        let now = elapsed()?;
        let chosen = |job: &Job| !job.cancelled() && chosen(job);
        self.jobs.all.retain(|job| job.run.is_some() || !chosen(job));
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
        eprintln!("jobs: ended id={} again={again} stop={stop:?}", job.asked.id);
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
    pub(super) fn job_callback(&mut self, call: &Call<'_>) -> Parcel {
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
    pub(super) fn attend_jobs(&mut self) -> Option<Instant> {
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
            let Some(at) = (0..all.len()).filter(|&at| ready(&all[at])).min_by_key(|&at| {
                (all[at].asked.flags & FLAG_EXPEDITED == 0, all[at].earliest)
            }) else {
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

fn denied(reason: &str) -> Refusal {
    Refusal::Exception(EX_SECURITY, reason.into())
}

fn elapsed() -> Result<i64, Refusal> {
    let now = Now::read().map_err(|error| unanswered(error.to_string()))?;
    Ok(now.elapsed)
}
