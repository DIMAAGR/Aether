//! QGK lifecycle derived from the session journal.
//!
//! Health notifications and suspend blockers have separate owners. Other
//! gates retain their lifecycle evidence. A worker cannot prove resource use.
use crate::sessions::{Event, Sample, Session, worker_step};
mod owner;
mod suspend;
pub use owner::Snapshot;
pub use suspend::{SUSPEND_ID, SuspendEndpoint, SuspendSummary, suspend};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    In,
    Await,
    Couple,
    Execute,
    Out,
    Free,
}
impl Step {
    pub const ALL: [Self; 6] = [
        Self::In,
        Self::Await,
        Self::Couple,
        Self::Execute,
        Self::Out,
        Self::Free,
    ];
    pub fn name(self) -> &'static str {
        ["IN", "Await", "Couple", "Execute", "OUT", "Free"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    NotObserved,
    /// The owner explicitly attested zero use since startup.
    Dormant,
    Preparing,
    Acquired,
    /// OUT was recorded for the consumer while the provider is still up.
    Retained,
    Draining,
    Released,
    /// Evidence is incomplete, regardless of the last reported state.
    Unknown,
}
impl From<crate::gate_snapshot::Snapshot> for State {
    fn from(snapshot: crate::gate_snapshot::Snapshot) -> Self {
        use crate::gate_snapshot::Snapshot;
        match snapshot {
            Snapshot::Dormant => Self::Dormant,
            Snapshot::Callbacks | Snapshot::Blockers => Self::Acquired,
            Snapshot::Released | Snapshot::Closed => Self::Released,
        }
    }
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::NotObserved => "Not observed",
            Self::Dormant => "Dormant",
            Self::Preparing => "Preparing",
            Self::Acquired => "Acquired",
            Self::Retained => "Retained",
            Self::Draining => "Draining",
            Self::Released => "Released",
            Self::Unknown => "Unknown",
        }
    }
}

pub struct Definition {
    pub id: &'static str,
    pub parent: Option<&'static str>,
    pub worker: Option<&'static str>,
    pub provider: &'static str,
    pub scope: &'static str,
    pub resource: &'static str,
    /// Events that prove each step. Workers add their own start and reap.
    steps: &'static [(Step, &'static str)],
}

const fn gate(
    id: &'static str,
    parent: Option<&'static str>,
    worker: Option<&'static str>,
    provider: &'static str,
    scope: &'static str,
    resource: &'static str,
    steps: &'static [(Step, &'static str)],
) -> Definition {
    Definition {
        id,
        parent,
        worker,
        provider,
        scope,
        resource,
        steps,
    }
}

use Step::*;
/// Parents follow the order the session composes and withdraws.
pub const GATES: &[Definition] = &[
    gate(
        "session.environment",
        None,
        None,
        "QuickCore",
        "per environment",
        "Exclusive volume lease",
        &[
            (In, "session.prepare"),
            (Couple, "environment.admitted"),
            (Out, "session.stop.requested"),
            (Free, "session.readiness.withdrawn"),
        ],
    ),
    gate(
        "binder.authority",
        Some("session.environment"),
        Some("authority"),
        "Binder broker",
        "per session",
        "Private Binder domain",
        &[
            (Couple, "manager.ready"),
            (Execute, "authority.before_launch"),
            (Out, "authority.before_stop"),
        ],
    ),
    gate(
        "binder.names",
        Some("binder.authority"),
        Some("manager"),
        "servicemanager",
        "per session",
        "Service directory",
        &[(Couple, "manager.ready"), (Out, "manager.before_stop")],
    ),
    gate(
        "storage.volume",
        Some("session.environment"),
        Some("vold"),
        "vold (Rust)",
        "per environment",
        "Private volume",
        &[
            (Await, "storage.dispatch.available"),
            (Couple, "storage.admitted"),
            (Out, "storage.revoked"),
        ],
    ),
    gate(
        "package.catalog",
        Some("storage.volume"),
        Some("installd"),
        "installd (Rust)",
        "per environment",
        "Installed code and data",
        &[
            (Await, "package.offers.observed"),
            (Couple, "package.binder.acquired"),
            (Out, "package.drained"),
        ],
    ),
    gate(
        "keystore.custody",
        Some("storage.volume"),
        Some("keystore"),
        "Keystore · CryptoKit",
        "per environment",
        "Protected keys",
        &[],
    ),
    gate(
        "keystore.gatekeeper",
        Some("keystore.custody"),
        Some("gatekeeper"),
        "Gatekeeper",
        "per environment",
        "Credential check",
        &[],
    ),
    gate(
        "runtime.managed",
        Some("binder.names"),
        Some("managed"),
        "SystemServer (upstream)",
        "per session",
        "ART heap and services",
        &[
            (In, "managed.prepare"),
            (Couple, "managed.spawn"),
            (Execute, "activity.idle.confirmed"),
            (Out, "session.stop.requested"),
        ],
    ),
    gate(
        "power.health",
        Some("runtime.managed"),
        Some("health"),
        "Battery HAL (Rust)",
        "per session",
        "Host power state",
        &[(Out, "health.before_stop")],
    ),
    gate(
        owner::ID,
        Some("power.health"),
        None,
        "Battery HAL (Rust)",
        "per callback set",
        "Host power notification",
        &[],
    ),
    gate(
        SUSPEND_ID,
        Some("runtime.managed"),
        None,
        "Binder broker",
        "per SystemServer endpoint",
        "Idle sleep assertion",
        &[],
    ),
    gate(
        "memory.pressure",
        Some("runtime.managed"),
        Some("lmkd"),
        "lmkd (Rust)",
        "per session",
        "Process priorities",
        &[(Out, "lmkd.before_stop")],
    ),
    gate(
        "network.control",
        Some("runtime.managed"),
        Some("netd"),
        "netd (Rust)",
        "per session",
        "Private network policy",
        &[(Out, "netd.before_stop")],
    ),
    gate(
        "content.provider",
        Some("runtime.managed"),
        Some("provider"),
        "Content provider host",
        "per session",
        "Settings and fonts",
        &[],
    ),
    gate(
        "audio.policy",
        Some("runtime.managed"),
        Some("audio"),
        "Audio policy (Rust)",
        "per consumer",
        "Logical output, no device",
        &[
            (In, "audio.prepare"),
            (Couple, "audio.registered"),
            (Out, "audio.before_shutdown"),
        ],
    ),
    gate(
        "display.authority",
        Some("session.environment"),
        None,
        "QuickCore",
        "per app",
        "Window and input scene",
        &[
            (In, "core.visual.planned"),
            (Await, "core.visual.dispatch"),
            (Couple, "core.visual.attached"),
            (Out, "core.visual.finish"),
            (Free, "core.visual.destroyed"),
        ],
    ),
    gate(
        "display.buffers",
        Some("display.authority"),
        Some("graphics-allocator"),
        "Allocator · IOSurface",
        "per app",
        "Shared drawables",
        &[
            (Couple, "allocator.ready"),
            (Execute, "core.visual.attached"),
            (Out, "allocator.before_stop"),
        ],
    ),
    gate(
        "display.presenter",
        Some("display.authority"),
        Some("preview"),
        "Metal presenter",
        "per window",
        "AppKit window",
        &[],
    ),
    gate(
        "app.process",
        Some("display.authority"),
        Some("activity-probe"),
        "ART app process",
        "per app",
        "Application heap",
        &[
            (In, "activity.authorized"),
            (Couple, "activity.spawn"),
            (Execute, "core.visual.attached"),
            (Out, "visual.preview.closed"),
        ],
    ),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub step: Step,
    pub ms: f64,
    pub event: String,
}

#[derive(Clone)]
pub struct Gate {
    pub definition: &'static Definition,
    /// Last valid owner report. A partial journal may leave state Unknown.
    pub snapshot: Option<Snapshot>,
    pub state: State,
    /// Every proven mark, in time order.
    pub marks: Vec<Mark>,
    pub activations: usize,
    pub last: Option<Sample>,
    pub pid: Option<i32>,
}

impl Gate {
    pub fn at(&self, step: Step) -> Option<f64> {
        self.marks.iter().find(|m| m.step == step).map(|m| m.ms)
    }
    /// IN until the capability could be used.
    pub fn preparation(&self) -> Option<f64> {
        Some(self.at(Couple)? - self.at(In)?)
    }
    /// OUT until the release was confirmed.
    pub fn retention(&self) -> Option<f64> {
        Some((self.at(Free)? - self.at(Out)?).max(0.))
    }
    pub fn held(&self, end: f64) -> Option<f64> {
        Some(self.at(Free).unwrap_or(end) - self.at(In)?)
    }
    pub fn depth(&self) -> usize {
        let mut depth = 0;
        let mut parent = self.definition.parent;
        while let Some(id) = parent {
            depth += 1;
            parent = GATES.iter().find(|g| g.id == id).and_then(|g| g.parent);
        }
        depth
    }
}

impl Definition {
    fn has(&self, step: Step) -> bool {
        self.steps.iter().any(|(s, _)| *s == step)
    }
}

impl Gate {
    fn mark(&mut self, step: Step, e: &Event) {
        self.activations += usize::from(step == In);
        self.marks.push(Mark {
            step,
            ms: e.ms,
            event: e.name.clone(),
        });
    }

    fn observe(&mut self, e: &Event, worker: Option<(&str, &str)>) {
        let definition = self.definition;
        for (step, name) in definition.steps {
            if e.name == *name {
                self.mark(*step, e);
            }
        }
        if let (Some((worker, step)), Some(own)) = (worker, definition.worker)
            && worker == own
        {
            match step {
                "started" => {
                    if !definition.has(In) {
                        self.mark(In, e);
                    }
                    self.pid = e.pid;
                }
                "before_cleanup" if !definition.has(Out) => self.mark(Out, e),
                s if s.ends_with("reaped") => self.mark(Free, e),
                _ => (),
            }
        }
        if self.pid.is_some() && e.pid == self.pid && e.sample.is_some() {
            self.last = e.sample.clone();
        }
    }

    fn finish(&mut self, collected: Option<&Event>, consumer_gone: bool, live: bool) {
        // Collection follows the last reap. Only fill a missing release
        // after seeing all explicit marks, even if the journal arrived late.
        self.state = if self.at(In).is_none() {
            State::NotObserved
        } else if self.at(Free).is_some() {
            State::Released
        } else if let Some(e) = collected {
            self.mark(Free, e);
            State::Released
        } else if !live {
            State::Unknown
        } else if self.at(Out).is_some() {
            State::Draining
        } else if consumer_gone {
            State::Retained
        } else if self.definition.has(Couple) && self.at(Couple).is_none() {
            State::Preparing
        } else {
            State::Acquired
        };
        self.marks.sort_by(|a, b| a.ms.total_cmp(&b.ms));
    }
}

/// Parents first, children directly below them.
pub fn tree(session: &Session) -> Vec<Gate> {
    project(session, None).0
}

/// Inspector uses the same projection for the tree and endpoint detail.
pub fn tree_with_suspend(session: &Session) -> (Vec<Gate>, SuspendSummary) {
    let mut endpoints = Vec::new();
    let (rows, totals) = project(session, Some(&mut endpoints));
    (rows, totals.summary(endpoints))
}

// Both views need the same validated counts. Only the selected broker
// detail needs to retain the individual histories after this traversal.
fn project(
    session: &Session,
    detail: Option<&mut Vec<SuspendEndpoint>>,
) -> (Vec<Gate>, suspend::Totals) {
    fn add(parent: Option<&str>, rows: &mut Vec<Gate>) {
        for definition in GATES.iter().filter(|d| d.parent == parent) {
            rows.push(Gate {
                definition,
                snapshot: None,
                state: State::NotObserved,
                marks: Vec::new(),
                activations: 0,
                last: None,
                pid: None,
            });
            add(Some(definition.id), rows);
        }
    }
    let mut rows = Vec::with_capacity(GATES.len());
    add(None, &mut rows);
    let mut collected = None;
    let mut consumer_gone = false;
    let mut blockers = suspend::Series::default();
    // Share one historical traversal. The first collected event is chosen
    // in journal order, independently of the timestamps used to display marks.
    for event in &session.events {
        // Owner snapshots contain no lifecycle marks or worker samples.
        // Keep Health's process epochs separate from Binder endpoints.
        if let Some(report) = event.suspend.as_deref() {
            blockers.observe(report);
            continue;
        }
        if event.snapshot.is_some() {
            continue;
        }
        if collected.is_none() && event.name == "session.core.collected" {
            collected = Some(event);
        }
        consumer_gone = consumer_gone || event.name == "visual.preview.closed";
        let worker = worker_step(&event.name);
        for gate in &mut rows {
            gate.observe(event, worker);
        }
    }
    let live = session.is_live();
    let totals = blockers.finish(session, detail);
    for gate in &mut rows {
        if gate.definition.id == owner::ID {
            // The subscription has no worker or historical marks. Its
            // dedicated epoch reader alone can establish ownership.
            *gate = owner::derive(gate.definition, session);
        } else if gate.definition.id == SUSPEND_ID {
            gate.state = totals.state;
            gate.activations = totals.activations;
        } else {
            gate.finish(collected, consumer_gone, live);
        }
    }
    (rows, totals)
}

/// Answers "why is this still available?" with recorded facts only.
pub fn explain(gate: &Gate, session: &Session) -> String {
    if gate.definition.id == SUSPEND_ID {
        return suspend::explain(session);
    }
    if gate.definition.id == owner::ID {
        return owner::explain(gate);
    }
    let closed = session.at("visual.preview.closed");
    let app = session.app();
    let ms = crate::format::millis;
    match gate.state {
        State::Dormant => "The owner reported no requests.".into(),
        State::NotObserved => format!(
            "No event of this session mentions {}. It was not needed, or its provider does not publish gate steps.",
            gate.definition.id
        ),
        State::Preparing => "It was requested and has not confirmed readiness yet.".into(),
        State::Acquired => format!("{app} is still open in session {}, and this capability belongs to it.", session.short()),
        State::Retained => format!(
            "The window of {app} closed at {}. The provider is still running, so the session has not released it yet.",
            ms(closed.unwrap_or(0.))
        ),
        State::Draining => "Release was requested. The provider has not been reaped yet.".into(),
        State::Unknown => "The journal ends before a release. The session was interrupted or its record is partial.".into(),
        State::Released => {
            let free = gate.at(Free).unwrap_or(0.);
            match closed.filter(|c| *c < free) {
                Some(c) => format!(
                    "It is not. {app} closed at {}, and the release was confirmed {} later by {}.",
                    ms(c),
                    ms(free - c),
                    gate.marks.iter().rfind(|m| m.step == Free).map_or("", |m| &m.event)
                ),
                None => format!("It is not. The release was confirmed at {}.", ms(free)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::{self, State as Run};

    fn session(text: &str, state: Run) -> Session {
        let (events, workers) = sessions::parse(text);
        Session {
            id: "0123456789".into(),
            package: "dev.aether.probes.counter".into(),
            duration: events.last().map_or(0., |e| e.ms),
            events,
            workers,
            state,
            ..Default::default()
        }
    }
    fn find(s: &Session, id: &str) -> Gate {
        tree(s).into_iter().find(|g| g.definition.id == id).unwrap()
    }

    const OPEN: &str = r#"{"event":"session.prepare","monotonic_ns":0}
{"event":"worker.graphics-allocator.started","monotonic_ns":1000000,"pid":9}
{"event":"allocator.ready","monotonic_ns":3000000,"pid":9}
"#;

    #[test]
    fn lifecycle_advances_only_with_evidence() {
        let mut s = session(OPEN, Run::Live);
        let g = find(&s, "display.buffers");
        assert_eq!(
            (g.state, g.preparation(), g.activations),
            (State::Acquired, Some(2.), 1)
        );
        assert_eq!(find(&s, "audio.policy").state, State::NotObserved);
        assert_eq!(find(&s, "session.environment").state, State::Preparing);
        s = session(
            &format!(
                "{OPEN}{}",
                "{\"event\":\"visual.preview.closed\",\"monotonic_ns\":5000000}\n"
            ),
            Run::Live,
        );
        assert_eq!(find(&s, "display.buffers").state, State::Retained);
        s.state = Run::Interrupted;
        assert_eq!(find(&s, "display.buffers").state, State::Unknown);
    }

    #[test]
    fn release_reports_how_long_it_outlived_the_window() {
        let text = format!(
            "{OPEN}{}{}{}",
            "{\"event\":\"visual.preview.closed\",\"monotonic_ns\":5000000}\n",
            "{\"event\":\"allocator.before_stop\",\"monotonic_ns\":7000000,\"pid\":9}\n",
            "{\"event\":\"worker.graphics-allocator.already_exited.reaped\",\"monotonic_ns\":9000000,\"pid\":9,\"returncode\":-15}\n"
        );
        let s = session(&text, Run::Ended);
        let g = find(&s, "display.buffers");
        assert_eq!((g.state, g.retention()), (State::Released, Some(2.)));
        assert!(explain(&g, &s).contains("4.0 ms later"));
    }

    #[test]
    fn a_collected_core_leaves_nothing_held() {
        let text = format!(
            "{OPEN}{}",
            "{\"event\":\"session.core.collected\",\"monotonic_ns\":9000000}\n"
        );
        let s = session(&text, Run::Ended);
        let g = find(&s, "display.buffers");
        assert_eq!(g.state, State::Released);
        assert_eq!(g.marks.last().unwrap().event, "session.core.collected");
        // It proves nothing about a capability this session never acquired.
        assert_eq!(find(&s, "audio.policy").state, State::NotObserved);
    }

    #[test]
    fn every_parent_exists_and_the_graph_is_acyclic() {
        for d in GATES {
            if let Some(p) = d.parent {
                assert!(GATES.iter().any(|g| g.id == p), "{p}");
            }
        }
        let s = session(OPEN, Run::Live);
        assert_eq!(tree(&s).len(), GATES.len());
        assert_eq!(find(&s, "display.buffers").depth(), 2);
    }
}
