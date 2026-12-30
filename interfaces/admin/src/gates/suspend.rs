//! One owner report per Binder endpoint. Only the broker knows the set
//! of distinct blockers. A PID, worker mark or UI action cannot replace it.
use super::{Session, State};
use serde_json::Value;
use std::collections::BTreeMap;

pub const SUSPEND_ID: &str = crate::gate_keys::SUSPEND_ID;
const RESOURCE: &str = crate::gate_keys::SUSPEND_RESOURCE;
const POLICY: &str = crate::gate_keys::POLICY;

/// Last report in an endpoint's verified prefix. For an incomplete series
/// this is historical evidence only. Closing an endpoint ends the series,
/// unlike releasing the last blocker while the endpoint remains open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuspendEndpoint {
    pub launch: u64,
    pub endpoint: u32,
    pub pid: i32,
    pub sequence: u64,
    pub monotonic_ns: u64,
    pub generation: u64,
    pub consumers: u64,
    pub resources: u64,
    pub state: State,
    pub reason: &'static str,
    pub closed: bool,
    pub complete: bool,
}

impl SuspendEndpoint {
    pub(crate) fn parse(v: &Value, line: &str, monotonic_ns: u64) -> Option<Self> {
        // Value collapses duplicate keys. This flat schema has only integers
        // and closed literals, so every colon must separate a key and value.
        if !line.ends_with('\n')
            || v.as_object()?.len() != 15
            || line.matches(':').count() != 15
            || v["event"] != "qgk.snapshot"
            || v["schema"].as_u64()? != 2
            || v["gate"] != SUSPEND_ID
            || v["policy"] != POLICY
            || v["resource"] != RESOURCE
        {
            return None;
        }
        let launch = v["launch"].as_u64()?;
        let endpoint = u32::try_from(v["endpoint"].as_u64()?).ok()?;
        let sequence = v["sequence"].as_u64()?;
        let pid = i32::try_from(v["pid"].as_u64()?).ok()?;
        if launch == 0 || endpoint == 0 || sequence == 0 || pid <= 0 {
            return None;
        }
        let generation = v["generation"].as_u64()?;
        let consumers = v["consumers"].as_u64()?;
        let resources = v["resources"].as_u64()?;
        let (state, reason, closed) = match (v["state"].as_str()?, generation, consumers, resources)
        {
            ("dormant", 0, 0, 0) => (State::Dormant, "never_requested", false),
            ("active", 1.., 1..=64, 1) => (State::Acquired, "live_blockers", false),
            ("released", 1.., 0, 0) => (State::Released, "last_consumer_left", false),
            ("closed", _, 0, 0) => (State::Released, "endpoint_closed", true),
            _ => return None,
        };
        (v["reason"] == reason).then_some(Self {
            launch,
            endpoint,
            pid,
            sequence,
            monotonic_ns,
            generation,
            consumers,
            resources,
            state,
            reason,
            closed,
            complete: true,
        })
    }

    pub(crate) fn trace_text(&self) -> String {
        format!(
            "qgk.snapshot schema=2 gate={SUSPEND_ID} monotonic_ns={} pid={} launch={} endpoint={} sequence={} generation={} state={} consumers={} resources={} policy={POLICY} resource={RESOURCE} reason={}",
            self.monotonic_ns,
            self.pid,
            self.launch,
            self.endpoint,
            self.sequence,
            self.generation,
            self.wire_state(),
            self.consumers,
            self.resources,
            self.reason
        )
    }

    fn wire_state(&self) -> &'static str {
        if self.closed {
            "closed"
        } else if self.state == State::Dormant {
            "dormant"
        } else if self.state == State::Acquired {
            "active"
        } else {
            "released"
        }
    }

    /// Closed schema literals validated by parse for every endpoint.
    pub fn policy(&self) -> &'static str {
        POLICY
    }

    pub fn resource(&self) -> &'static str {
        RESOURCE
    }

    fn follows(&self, last: &Self) -> bool {
        if last.closed
            || last.pid != self.pid
            || self.monotonic_ns < last.monotonic_ns
            || last.sequence.checked_add(1) != Some(self.sequence)
        {
            return false;
        }
        if self.closed {
            return self.generation == last.generation;
        }
        if self.state == State::Dormant || self.consumers.abs_diff(last.consumers) != 1 {
            return false;
        }
        if last.consumers == 0 {
            last.generation.checked_add(1) == Some(self.generation)
        } else {
            self.generation == last.generation
        }
    }
}

/// Counters sum complete endpoint series only. Never infer a current
/// assertion from these observations or use the journal to control power.
pub struct SuspendSummary {
    pub state: State,
    pub endpoints: Vec<SuspendEndpoint>,
    pub activations: usize,
    pub consumers: u64,
    pub resources: u64,
    pub partial: bool,
}

/// Count complete series during validation, before the optional detail
/// consumes each endpoint. Unknown totals must not look like zero usage.
pub(super) struct Totals {
    pub(super) state: State,
    pub(super) activations: usize,
    consumers: u64,
    resources: u64,
    observed: usize,
    complete: usize,
    closed: usize,
}

impl Totals {
    fn partial(&self) -> bool {
        self.complete != self.observed
    }

    pub(super) fn summary(self, endpoints: Vec<SuspendEndpoint>) -> SuspendSummary {
        SuspendSummary {
            state: self.state,
            activations: self.activations,
            consumers: self.consumers,
            resources: self.resources,
            partial: self.partial(),
            endpoints,
        }
    }
}

/// Inspector also feeds this accumulator from the ordinary gate traversal.
/// It allocates only when a typed broker event appears in this session.
#[derive(Default)]
pub(super) struct Series {
    endpoints: BTreeMap<(u64, u32), SuspendEndpoint>,
    launches: BTreeMap<u64, i32>,
}

impl Series {
    fn read(session: &Session) -> Self {
        let mut series = Self::default();
        for report in session.events.iter().filter_map(|e| e.suspend.as_deref()) {
            series.observe(report);
        }
        series
    }

    pub(super) fn observe(&mut self, report: &SuspendEndpoint) {
        // PID zero cannot occur on the wire. A collision poisons all
        // endpoints of this launch, including ones seen before the conflict.
        let pid = self.launches.entry(report.launch).or_insert(report.pid);
        if *pid != report.pid {
            *pid = 0;
        }
        self.endpoints
            .entry((report.launch, report.endpoint))
            .and_modify(|last| {
                if last.complete && report.follows(last) {
                    *last = *report;
                } else {
                    last.complete = false;
                }
            })
            .or_insert_with(|| SuspendEndpoint {
                complete: report.sequence == 1 && report.state == State::Dormant,
                ..*report
            });
    }

    pub(super) fn finish(
        self,
        session: &Session,
        mut detail: Option<&mut Vec<SuspendEndpoint>>,
    ) -> Totals {
        let Self {
            endpoints,
            launches,
        } = self;
        let live = session.is_live();
        let cut = session.events.last().is_some_and(|e| e.journal_cut);
        if let Some(rows) = &mut detail {
            rows.reserve(endpoints.len());
        }
        let mut result = Totals {
            state: State::NotObserved,
            observed: endpoints.len(),
            complete: 0,
            closed: 0,
            activations: 0,
            consumers: 0,
            resources: 0,
        };
        let mut dormant = false;
        let mut released = false;
        for mut last in endpoints.into_values() {
            last.complete &= !cut && launches[&last.launch] == last.pid && (live || last.closed);
            if last.complete {
                result.complete += 1;
                result.closed += usize::from(last.closed);
                // A complete prefix starts at generation zero and advances
                // once per activation, bounded by the session's event limit.
                result.activations += last.generation as usize;
                result.consumers += last.consumers;
                result.resources += last.resources;
                if !last.closed {
                    dormant |= last.state == State::Dormant;
                    released |= last.state == State::Released;
                }
            }
            if let Some(rows) = &mut detail {
                rows.push(last);
            }
        }
        result.state = if result.partial() {
            State::Unknown
        } else if result.observed == 0 {
            State::NotObserved
        } else if result.resources > 0 {
            State::Acquired
        } else if dormant && !released {
            State::Dormant
        } else {
            State::Released
        };
        result
    }
}

pub fn suspend(session: &Session) -> SuspendSummary {
    let mut endpoints = Vec::new();
    let totals = Series::read(session).finish(session, Some(&mut endpoints));
    totals.summary(endpoints)
}

pub(super) fn explain(session: &Session) -> String {
    let totals = Series::read(session).finish(session, None);
    if totals.observed == 0 {
        return "No valid blocker report from the Binder broker.".into();
    }
    if totals.complete == 0 {
        return format!(
            "Partial journal. No complete series ({} observed). Totals unavailable.",
            totals.observed
        );
    }
    let scope = if totals.partial() {
        "Partial journal. Totals for complete series only"
    } else {
        "Last reports"
    };
    let plural = |count| if count == 1 { "" } else { "s" };
    format!(
        "{scope} · Endpoint series {} of {} complete, {} closed, {} consumer{}, {} resource{}.",
        totals.complete,
        totals.observed,
        totals.closed,
        totals.consumers,
        plural(totals.consumers),
        totals.resources,
        plural(totals.resources)
    )
}
