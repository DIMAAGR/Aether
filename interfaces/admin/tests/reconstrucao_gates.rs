//! R165-ADM. Session journals only. No probe, host observation or signal.
use aether_admin::{
    gates::{Gate, explain, tree},
    sessions::{self, Session, State},
};
use serde_json::{Value, json};

const ID: &str = "power.health.notifications";

fn snapshot(pid: i32, ns: u64, generation: u64, consumers: u64) -> Value {
    let (state, reason) = match (generation, consumers) {
        (0, _) => ("dormant", "never_requested"),
        (_, 0) => ("released", "last_consumer_left"),
        _ => ("active", "live_callbacks"),
    };
    json!({
        "event":"qgk.snapshot", "schema":1, "monotonic_ns":ns, "pid":pid,
        "gate":ID, "state":state, "consumers":consumers, "generation":generation,
        "policy":"last_consumer", "resource":"power_notification", "reason":reason,
        "resources":u64::from(consumers > 0)
    })
}

fn worker(pid: i32, ns: u64, step: &str) -> Value {
    json!({"event":format!("worker.health.{step}"), "monotonic_ns":ns, "pid":pid})
}

fn read(text: &str, state: State) -> (Gate, Session) {
    let (events, workers) = sessions::parse(text);
    let session = Session {
        events,
        workers,
        state,
        ..Session::default()
    };
    let gate = tree(&session)
        .into_iter()
        .find(|g| g.definition.id == ID)
        .expect("owner notification gate in Inspector");
    (gate, session)
}

fn journal(records: &[Value]) -> String {
    records.iter().map(|v| format!("{v}\n")).collect()
}

#[test]
fn owner_reports_dormancy_use_release_and_reacquisition() {
    let mut rows = vec![snapshot(7, 1, 0, 0), worker(7, 2, "started")];
    let (g, s) = read(&journal(&rows), State::Live);
    assert_eq!(g.definition.parent, Some("power.health"));
    assert_eq!((g.state.name(), g.activations), ("Dormant", 0));
    assert!(explain(&g, &s).contains("never_requested"));
    rows.extend([snapshot(7, 3, 1, 1), snapshot(7, 4, 1, 2)]);
    let (g, s) = read(&journal(&rows), State::Live);
    assert_eq!(
        (g.state.name(), g.pid, g.activations),
        ("Acquired", Some(7), 1)
    );
    let why = explain(&g, &s);
    for word in [
        "live_callbacks",
        "2 consumers",
        "generation 1",
        "last_consumer",
        "power_notification",
    ] {
        assert!(why.contains(word), "{why}");
    }
    rows.push(snapshot(7, 5, 1, 0));
    let (g, s) = read(&journal(&rows), State::Ended);
    assert_eq!(g.state.name(), "Released");
    assert!(explain(&g, &s).contains("last_consumer_left"));
    rows.push(snapshot(7, 6, 2, 1));
    let (g, _) = read(&journal(&rows), State::Live);
    assert_eq!((g.state.name(), g.activations), ("Acquired", 2));
    assert!(g.marks.is_empty() && g.held(99.).is_none());
}

#[test]
fn owner_rejects_invalid_schema_counts_and_partial_records() {
    let good = snapshot(7, 1, 1, 1);
    for (field, bad) in [
        ("schema", json!(2)),
        ("pid", json!(0)),
        ("pid", json!(4294967303u64)),
        ("generation", json!(0)),
        ("monotonic_ns", json!(-1)),
        ("consumers", json!("1")),
        ("resources", json!(2)),
        ("state", json!("released")),
        ("reason", json!("never_requested")),
        ("policy", json!("manual")),
        ("gate", json!("power.health")),
        ("resource", json!("worker")),
        ("unexpected", json!(true)),
    ] {
        let mut v = good.clone();
        v[field] = bad;
        assert_eq!(
            read(&journal(&[v]), State::Live).0.state.name(),
            "Not observed",
            "{field}"
        );
    }
    for text in [
        good.to_string(),
        format!("{{\"pid\":1,{}\n", &good.to_string()[1..]),
        "{\"event\":\"qgk.snapshot\"".into(),
    ] {
        assert_eq!(read(&text, State::Live).0.state.name(), "Not observed");
    }
    for (generation, consumers, expected) in
        [(0, 0, "Dormant"), (1, 1, "Acquired"), (1, 0, "Released")]
    {
        let text = format!(
            "{}\n{{\"event\":\"qgk.snapshot\"",
            snapshot(7, 1, generation, consumers)
        );
        let gate = read(&text, State::Live).0;
        assert_eq!(gate.state.name(), "Unknown");
        assert_eq!(gate.snapshot.unwrap().state.name(), expected);
    }
}

#[test]
fn owner_isolates_processes_generations_and_monotonic_time() {
    let mut rows = vec![
        worker(7, 9, "started"),
        snapshot(7, 10, 1, 1),
        snapshot(7, 11, 1, 0),
        snapshot(7, 12, 1, 1),
        snapshot(8, 13, 2, 2),
    ];
    assert_eq!(
        read(&journal(&rows), State::Live).0.state.name(),
        "Released"
    );
    rows.extend([
        snapshot(7, 15, 2, 2),
        snapshot(7, 14, 2, 0),
        snapshot(7, 16, 1, 0),
    ]);
    assert_eq!(
        read(&journal(&rows), State::Live).0.state.name(),
        "Acquired"
    );
    rows.push(worker(8, 20, "started"));
    assert_eq!(
        read(&journal(&rows), State::Live).0.state.name(),
        "Not observed"
    );
    rows.extend([snapshot(8, 21, 1, 1), snapshot(7, 22, 2, 0)]);
    let (g, _) = read(&journal(&rows), State::Live);
    assert_eq!(
        (g.state.name(), g.pid, g.activations),
        ("Acquired", Some(8), 1)
    );
    // Another owner can publish before the parent records its spawn.
    rows.extend([
        worker(8, 23, "already_exited.reaped"),
        snapshot(9, 24, 0, 0),
        worker(9, 25, "started"),
    ]);
    let (g, _) = read(&journal(&rows), State::Live);
    assert_eq!(
        (g.state.name(), g.pid, g.activations),
        ("Dormant", Some(9), 0)
    );
    assert_eq!(g.snapshot.unwrap().monotonic_ns, 24);
    rows.push(worker(9, 26, "started"));
    assert!(read(&journal(&rows), State::Live).0.snapshot.is_none());
}

#[test]
fn worker_events_never_lease_or_free_notifications() {
    let mut rows = vec![
        worker(7, 1, "started"),
        worker(7, 3, "already_exited.reaped"),
        json!({"event":"session.core.collected","monotonic_ns":4}),
    ];
    let (g, s) = read(&journal(&rows), State::Ended);
    assert_eq!((g.state.name(), g.activations), ("Not observed", 0));
    assert_eq!(
        tree(&s)
            .into_iter()
            .find(|g| g.definition.id == "power.health")
            .unwrap()
            .state
            .name(),
        "Released"
    );
    rows.insert(1, snapshot(7, 2, 1, 1));
    let (g, _) = read(&journal(&rows), State::Ended);
    assert_eq!(g.state.name(), "Unknown");
    assert!(g.marks.is_empty());
}

#[test]
fn owner_reads_health_worker_receipt() {
    // Emitted by the real owner and Core encoder in R165-TRACE1. Only the
    // clock and PID are fixed so the two crates can check identical bytes.
    let text = include_str!("../../../tests/reconstrucao/fixtures/health.jsonl");
    let mut prefix = String::new();
    let expected = [
        ("Dormant", 0, 0),
        ("Acquired", 1, 1),
        ("Acquired", 2, 1),
        ("Acquired", 1, 1),
        ("Released", 0, 1),
        ("Acquired", 1, 2),
        ("Released", 0, 2),
    ];
    assert_eq!(text.lines().count(), expected.len());
    for (line, (state, consumers, generation)) in text.split_inclusive('\n').zip(expected) {
        prefix.push_str(line);
        let (gate, _) = read(&prefix, State::Live);
        let snapshot = gate.snapshot.expect("owner record");
        assert_eq!(gate.state.name(), state);
        assert_eq!(snapshot.generation, generation);
        assert_eq!(gate.activations as u64, generation);
        assert_eq!(snapshot.consumers, consumers);
        assert_eq!(snapshot.resources, u64::from(consumers > 0));
    }
}

// Session::load expects a path relative to the laboratory root. No runtime
// process is started. Own only the directory created by this invocation.
struct Journal(std::path::PathBuf);

impl Journal {
    fn create(text: &str) -> Self {
        use std::os::unix::fs::DirBuilderExt;
        let root = std::path::Path::new("target/differential");
        std::fs::create_dir_all(root).unwrap();
        let name = format!(
            "activity-gate-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        let path = root.join(name);
        std::fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let journal = Journal(path);
        std::fs::write(journal.0.join("activation.jsonl"), text).unwrap();
        journal
    }
}

impl Drop for Journal {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn owner_records_relay_typed_snapshots() {
    use aether_admin::records::{self, Severity, Source};
    let wire = include_str!("../../../tests/reconstrucao/fixtures/health.jsonl");
    let dir = Journal::create(wire);
    let session = Session::load(&dir.0).unwrap();
    // A log refresh must project this exact session, never reopen its journal.
    std::fs::write(dir.0.join("activation.jsonl"), b"").unwrap();
    let rows = records::collect(&[&session], &[], &[]);
    assert_eq!(rows.len(), 7);
    for (i, (row, event)) in rows.iter().zip(&session.events).enumerate() {
        let report = event.snapshot.unwrap();
        assert_eq!(row.gate(), Some(ID));
        assert_eq!(row.source, Source::Runtime);
        assert_eq!(row.severity, Severity::Info);
        assert_eq!(row.session.as_ref(), Some(&session.id));
        assert_eq!(row.file, dir.0.join("activation.jsonl"));
        assert_eq!(row.number, i + 1);
        assert_eq!(row.pid, "42");
        assert!(row.matches(ID) && row.matches("qgk.snapshot"));
        let line = row.line();
        for value in [
            ID.to_owned(),
            "qgk.snapshot".into(),
            format!("monotonic_ns={}", report.monotonic_ns),
            format!("generation={}", report.generation),
            format!("consumers={}", report.consumers),
            format!("resources={}", report.resources),
            format!("state={}", report.state.name()),
            "pid=42".into(),
            report.policy.into(),
            report.resource.into(),
            report.reason.into(),
        ] {
            assert!(line.contains(&value), "{line}");
        }
        assert!(!line.contains('\n'));
    }
    assert_eq!(records::session(&session, 2), rows[5..]);
    assert!(records::session(&session, 0).is_empty());
}

#[test]
fn owner_records_reject_textual_impostors() {
    use aether_admin::records;
    let mut invalid = snapshot(42, 1, 1, 1);
    invalid["extra"] = json!("PRIVATE_MARKER");
    let report = snapshot(42, 3, 0, 0);
    let wire = format!(
        "{invalid}\n{}\n{report}\n{report}",
        worker(42, 2, "started")
    );
    let dir = Journal::create(&wire);
    std::fs::write(dir.0.join("health.stdout"), format!("{report}\n")).unwrap();
    let session = Session::load(&dir.0).unwrap();
    let rows = records::session(&session, 12);
    let selected: Vec<_> = rows.iter().filter(|r| r.gate() == Some(ID)).collect();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].number, 3);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|r| r.gate() == Some("power.health")));
    assert!(!rows.iter().any(|r| r.line().contains("PRIVATE_MARKER")));
    let gates = tree(&session);
    let owner = gates.iter().find(|g| g.definition.id == ID).unwrap();
    assert_eq!(owner.state.name(), "Unknown");
}

#[test]
fn owner_session_uses_first_accepted_clock() {
    let mut invalid = snapshot(42, 1, 1, 1);
    invalid["schema"] = json!(0);
    let wire = journal(&[
        invalid,
        snapshot(42, 5_000_000_007, 0, 0),
        snapshot(42, 6_000_000_008, 1, 1),
    ]);
    let dir = Journal::create(&wire);
    let session = Session::load(&dir.0).unwrap();
    assert_eq!(session.origin_ns, 5_000_000_007);
    assert_eq!(session.events[0].ms, 0.);
    let rows = aether_admin::records::session(&session, 10);
    assert_eq!(rows[0].at, session.started);
    assert_eq!(rows[1].at, session.started + 1);
    assert!(rows[1].line().contains("monotonic_ns=6000000008"));
}
