//! Startup stages and the chain that decided how long a session took.
use crate::sessions::{Event, Session};

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub name: &'static str,
    /// Nested stages are part of the one above them.
    pub nested: bool,
    pub start: f64,
    pub end: f64,
    /// Last to finish before the next one began. Inferred from times only.
    pub critical: bool,
}
impl Stage {
    pub fn length(&self) -> f64 {
        self.end - self.start
    }
}

/// Name, nesting, first event that opens it and the event that closes it.
const STAGES: [(&str, bool, &str, &str); 15] = [
    (
        "Plan and Binder domain",
        false,
        "session.prepare",
        "manager.ready",
    ),
    ("Core services", false, "manager.ready", "managed.prepare"),
    (
        "System server",
        false,
        "managed.spawn",
        "environment.admitted",
    ),
    (
        "ART and package scan",
        true,
        "managed.spawn",
        "package.offers.observed",
    ),
    (
        "Package binding",
        true,
        "package.offers.observed",
        "package.binder.acquired",
    ),
    (
        "Keystore",
        true,
        "worker.gatekeeper.started",
        "package.binder.acquired",
    ),
    ("Audio policy", true, "audio.prepare", "audio.registered"),
    (
        "Services to storage",
        true,
        "package.binder.acquired",
        "storage.dispatch.available",
    ),
    (
        "Storage ready",
        true,
        "direct.request",
        "storage.handler.ready",
    ),
    (
        "Activity manager idle",
        true,
        "storage.handler.ready",
        "activity.idle.confirmed",
    ),
    (
        "User unlock",
        true,
        "activity.idle.confirmed",
        "user.unlock.observed",
    ),
    (
        "Admission",
        true,
        "user.unlock.observed",
        "environment.admitted",
    ),
    (
        "Display authority",
        false,
        "core.visual.dispatch",
        "core.visual.attached",
    ),
    (
        "Buffers",
        true,
        "worker.graphics-allocator.started",
        "allocator.ready",
    ),
    (
        "Application and presenter",
        false,
        "activity.spawn",
        "worker.preview.started",
    ),
];

fn find<'a>(events: &'a [Event], name: &str) -> Option<&'a Event> {
    events.iter().find(|e| e.name == name)
}

/// Stages whose two ends were published. `first_frame` comes from the
/// presenter, which measures it from its own start.
pub fn stages(session: &Session, first_frame: Option<f64>) -> Vec<Stage> {
    let mut list: Vec<_> = STAGES
        .iter()
        .filter_map(|(name, nested, open, close)| {
            let start = find(&session.events, open)?.ms;
            let end = find(&session.events, close)?.ms;
            (end >= start).then_some(Stage {
                name,
                nested: *nested,
                start,
                end,
                critical: false,
            })
        })
        .collect();
    if let (Some(frame), Some(shown)) = (
        first_frame,
        find(&session.events, "worker.preview.started").map(|e| e.ms),
    ) {
        list.push(Stage {
            name: "First frame",
            nested: false,
            start: shown,
            end: shown + frame,
            critical: false,
        });
    }
    chain(&mut list);
    list
}

/// Walks back from the end, always taking the stage that finished last
/// before the current one started. Nested stages win over their container.
fn chain(list: &mut [Stage]) {
    let leaf: Vec<bool> = list
        .iter()
        .enumerate()
        .map(|(i, s)| s.nested || !list.get(i + 1).is_some_and(|n| n.nested))
        .collect();
    let mut limit = f64::INFINITY;
    loop {
        let next = (0..list.len())
            .filter(|i| leaf[*i] && !list[*i].critical && list[*i].end <= limit + 1.)
            .max_by(|a, b| {
                (list[*a].end, list[*a].length())
                    .partial_cmp(&(list[*b].end, list[*b].length()))
                    .unwrap()
            });
        let Some(i) = next else { break };
        list[i].critical = true;
        limit = list[i].start;
    }
}

/// End of the last stage, which is the start the user perceived.
pub fn total(stages: &[Stage]) -> f64 {
    stages.iter().map(|s| s.end).fold(0., f64::max)
}

/// Critical stages by share of the whole start.
pub fn shares(stages: &[Stage]) -> Vec<(&'static str, f64)> {
    let total = total(stages).max(1.);
    let mut list: Vec<_> = stages
        .iter()
        .filter(|s| s.critical)
        .map(|s| (s.name, s.length() / total))
        .collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stage(name: &'static str, nested: bool, start: f64, end: f64) -> Stage {
        Stage {
            name,
            nested,
            start,
            end,
            critical: false,
        }
    }
    #[test]
    fn chain_prefers_the_last_finisher_and_skips_containers() {
        let mut l = vec![
            stage("a", false, 0., 100.),
            stage("system", false, 100., 900.),
            stage("scan", true, 100., 600.),
            stage("audio", true, 120., 160.),
            stage("bind", true, 600., 900.),
            stage("frame", false, 900., 1000.),
        ];
        chain(&mut l);
        let on: Vec<_> = l.iter().filter(|s| s.critical).map(|s| s.name).collect();
        assert_eq!(on, ["a", "scan", "bind", "frame"]);
        assert_eq!(total(&l), 1000.);
        assert_eq!(shares(&l)[0], ("scan", 0.5));
    }
}
