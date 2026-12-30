//! The health owner reports its subscription, independently of its worker.
//! Keep the vocabulary closed so neither Inspector nor Traces renders
//! untrusted journal text as a policy or an explanation.
use super::{Definition, Gate, Session, State, worker_step};
use serde_json::Value;

pub(super) const ID: &str = crate::gate_keys::HEALTH_ID;
const POLICY: &str = crate::gate_keys::POLICY;
const RESOURCE: &str = crate::gate_keys::HEALTH_RESOURCE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub pid: i32,
    pub monotonic_ns: u64,
    pub generation: u64,
    pub consumers: u64,
    pub resources: u64,
    pub state: State,
    pub policy: &'static str,
    pub resource: &'static str,
    pub reason: &'static str,
}

impl Snapshot {
    pub(crate) fn gate_id(&self) -> &'static str {
        ID
    }

    pub(crate) fn parse(v: &Value, line: &str, monotonic_ns: u64) -> Option<Self> {
        // Schema 1 is flat and no valid string contains a colon. Check the
        // source as well because Value collapses duplicate object keys.
        if !line.ends_with('\n')
            || v.as_object()?.len() != 12
            || line.matches(':').count() != 12
            || v["event"] != "qgk.snapshot"
            || v["schema"].as_u64()? != 1
            || v["gate"] != ID
            || v["policy"] != POLICY
            || v["resource"] != RESOURCE
        {
            return None;
        }
        let pid = i32::try_from(v["pid"].as_u64()?).ok().filter(|p| *p > 0)?;
        let generation = v["generation"].as_u64()?;
        let consumers = v["consumers"].as_u64()?;
        let resources = v["resources"].as_u64()?;
        let (state, reason) = match (v["state"].as_str()?, generation, consumers, resources) {
            ("dormant", 0, 0, 0) => (State::Dormant, "never_requested"),
            ("active", 1.., 1.., 1) => (State::Acquired, "live_callbacks"),
            ("released", 1.., 0, 0) => (State::Released, "last_consumer_left"),
            _ => return None,
        };
        (v["reason"] == reason).then_some(Self {
            pid,
            monotonic_ns,
            generation,
            consumers,
            resources,
            state,
            reason,
            policy: POLICY,
            resource: RESOURCE,
        })
    }
}

/// One owner lifetime. A new listener in an active generation changes
/// counts, while a released generation cannot become active again.
#[derive(Default)]
struct Epoch {
    last: Option<Snapshot>,
    activations: usize,
}

impl Epoch {
    fn observe(&mut self, report: Snapshot) {
        if let Some(last) = self.last
            && (report.pid != last.pid
                || report.monotonic_ns <= last.monotonic_ns
                || report.generation < last.generation
                || (report.generation == last.generation && last.state == State::Released))
        {
            return;
        }
        if report.state == State::Acquired
            && self.last.is_none_or(|s| s.generation != report.generation)
        {
            self.activations += 1;
        }
        self.last = Some(report);
    }

    fn pid(&self) -> Option<i32> {
        self.last.map(|s| s.pid)
    }
}

pub(super) fn derive(definition: &'static Definition, session: &Session) -> Gate {
    let mut current = Epoch::default();
    let mut pending = Epoch::default();
    let mut worker = None;
    let mut ended = false;
    let mut boundary = None;
    for event in &session.events {
        if boundary.is_some_and(|ns| ns >= event.monotonic_ns) {
            continue;
        }
        if let Some(report) = event.snapshot {
            if ended {
                // A child may publish before its parent's first sample.
                // After a reap, wait for the parent to confirm the new PID.
                if worker.or(current.pid()) != Some(report.pid) {
                    pending.observe(report);
                }
            } else if worker.is_none_or(|pid| pid == report.pid) {
                current.observe(report);
            }
            continue;
        }
        let (Some(("health", step)), Some(pid)) = (worker_step(&event.name), event.pid) else {
            continue;
        };
        if pid <= 0
            || current
                .last
                .is_some_and(|s| s.monotonic_ns >= event.monotonic_ns)
        {
            continue;
        }
        if step == "started" {
            // A repeated start opens a new epoch even on PID reuse.
            if worker.is_some() || current.pid().is_some_and(|p| p != pid) {
                current = if pending
                    .last
                    .is_some_and(|s| s.pid == pid && s.monotonic_ns <= event.monotonic_ns)
                {
                    pending
                } else {
                    Epoch::default()
                };
            }
            pending = Epoch::default();
            worker = Some(pid);
            ended = false;
            boundary = Some(event.monotonic_ns);
        } else if step.ends_with("reaped") && worker.or(current.pid()) == Some(pid) {
            ended = true;
            boundary = Some(event.monotonic_ns);
        }
    }
    let cut = session.events.last().is_some_and(|e| e.journal_cut);
    let state = match current.last {
        None => State::NotObserved,
        Some(_) if cut => State::Unknown,
        Some(s) if s.state == State::Acquired && (ended || !session.is_live()) => State::Unknown,
        Some(s) => s.state,
    };
    Gate {
        definition,
        state,
        snapshot: current.last,
        pid: current.pid(),
        activations: current.activations,
        marks: Vec::new(),
        last: None,
    }
}

pub(super) fn explain(gate: &Gate) -> String {
    let Some(s) = gate.snapshot else {
        return "No valid notification snapshot from the owner. Worker events do not establish a subscription.".into();
    };
    let fact = match gate.state {
        State::Dormant => "No callback has requested a subscription.",
        State::Acquired => "Live callbacks share one notification resource.",
        State::Released => "The last callback left and the owner confirmed release.",
        _ => "The journal is incomplete or the owner stopped. Only the last report is known.",
    };
    format!(
        "{fact} PID {}, generation {}, {} consumers, {} resources. Policy {}, resource {}, reason {}.",
        s.pid, s.generation, s.consumers, s.resources, s.policy, s.resource, s.reason
    )
}
