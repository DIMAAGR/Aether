"""AET-165. Build only a named, synthetic journal test against the Admin library."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from .selecao import ROOT


CASES = r"""
use aether_admin::{
    gates::{self, Gate, State},
    records, sessions::{self, Session, State as Run},
};
use serde_json::{json, Value};

const ID: &str = "power.suspend.blockers";
const HEALTH: &str = "power.health.notifications";

fn snap(ep: u32, seq: u64, generation: u64, count: u64, tag: &str) -> Value {
    let reason = match tag {
        "dormant" => "never_requested",
        "active" => "live_blockers",
        "released" => "last_consumer_left",
        "closed" => "endpoint_closed",
        _ => unreachable!(),
    };
    json!({"event":"qgk.snapshot","schema":2,"monotonic_ns":1000,"pid":17,
        "gate":ID,"state":tag,"consumers":count,"generation":generation,
        "policy":"last_consumer","resource":"idle_sleep_assertion","reason":reason,
        "resources":u64::from(count>0),"launch":73,"endpoint":ep,"sequence":seq})
}
fn dormant(ep: u32) -> Value { snap(ep, 1, 0, 0, "dormant") }
fn active(ep: u32, seq: u64, count: u64) -> Value { snap(ep, seq, 1, count, "active") }
fn health() -> Value {
    json!({"event":"qgk.snapshot","schema":1,"monotonic_ns":1000,"pid":17,
        "gate":HEALTH,"state":"active","consumers":2,"generation":1,
        "policy":"last_consumer","resource":"power_notification",
        "reason":"live_callbacks","resources":1})
}
fn wire(rows: &[Value]) -> String {
    rows.iter().map(|v| format!("{v}\n")).collect()
}
fn load(raw: &str, state: Run) -> Session {
    let (events, workers) = sessions::parse(raw);
    let origin_ns = events.first().map_or(0, |e| e.monotonic_ns);
    Session { events, workers, origin_ns, state,
        path: std::path::PathBuf::from("empty-private-session"), ..Session::default() }
}
fn gate(s: &Session, id: &str) -> Gate {
    gates::tree(s).into_iter().find(|g| g.definition.id == id).expect("missing gate definition")
}
fn check(rows: &[Value], state: State, activations: usize) -> String {
    let s = load(&wire(rows), Run::Live);
    let g = gate(&s, ID);
    assert_eq!(g.definition.parent, Some("runtime.managed"));
    assert!(g.snapshot.is_none() && g.marks.is_empty() && g.pid.is_none());
    assert_eq!((g.state, g.activations), (state, activations));
    gates::explain(&g, &s)
}

#[test]
fn independent_endpoints() {
    check(&[health()], State::NotObserved, 0);
    let mut chain = vec![dormant(1), dormant(2), health()];
    check(&chain, State::Dormant, 0);
    chain.extend([active(1,2,1), active(2,2,1), active(1,3,2)]);
    let why = check(&chain, State::Acquired, 2);
    assert!(why.contains("3 consumers") && why.contains("2 resources"), "{why}");
    chain.extend([active(1,4,1), snap(1,5,1,0,"released"), snap(2,3,1,0,"closed")]);
    check(&chain, State::Released, 2);
    chain.push(snap(1,6,2,1,"active"));
    let why = check(&chain, State::Acquired, 3);
    assert!(why.contains("1 consumer") && why.contains("1 resource"), "{why}");
    chain.push(snap(1,7,2,0,"closed"));
    let mut other = dormant(1);
    other["launch"] = json!(74);
    chain.push(other);
    check(&chain, State::Dormant, 3);
    let mut end = snap(1,2,0,0,"closed");
    end["launch"] = json!(74);
    chain.push(end);
    let why = check(&chain, State::Released, 3);
    assert!(why.contains("3 closed"), "{why}");
    let s = load(&wire(&chain), Run::Ended);
    assert_eq!(gate(&s, ID).state, State::Released);
    let owner = gate(&s, HEALTH).snapshot.unwrap();
    assert_eq!((owner.consumers, owner.resources, owner.generation), (2,1,1));
}

#[test]
fn strict_journal() {
    let d = dormant(2);
    let a = active(2,2,1);
    let end = snap(2,3,1,0,"closed");
    let mut valid = vec![d.clone(), a.clone()];
    for (k,v) in [("schema",json!(1)),("pid",json!(0)),("pid",json!(2147483648_u64)),
        ("launch",json!(0)),("endpoint",json!(4294967296_u64)),("endpoint",json!(0)),
        ("sequence",json!(0)),("consumers",json!(65)),("consumers",json!(1.5)),
        ("resources",json!(2)),("reason",json!("private")),("policy",json!("untrusted")),
        ("resource",json!("none")),("state",json!("closed")),("unexpected",json!(1)),
        ("generation",json!(0)),("gate",json!(HEALTH))] {
        let mut bad = a.clone();
        bad[k] = v;
        assert!(load(&wire(&[bad]),Run::Live).events.is_empty(), "{k}");
    }
    let duplicate = format!("{{\"pid\":17,{}\n", &d.to_string()[1..]);
    assert!(load(&duplicate, Run::Live).events.is_empty());
    assert!(load(&d.to_string(),Run::Live).events.is_empty());
    assert_eq!(gate(&load(&wire(&valid),Run::Ended), ID).state, State::Unknown);
    let mut regressed = active(2,3,2);
    regressed["monotonic_ns"] = json!(999);
    let mut pid = active(2,3,2);
    pid["pid"] = json!(18);
    for bad in [pid, regressed, d.clone(), active(2,3,1), active(2,4,2), active(2,3,3),
                snap(2,3,2,2,"active"), snap(2,3,2,0,"closed")] {
        let mut rows = valid.clone();
        rows.push(bad);
        assert_eq!(gate(&load(&wire(&rows),Run::Live),ID).state,State::Unknown);
    }
    let cut = wire(&[d.clone(), a.clone(), end.clone()]) + "{";
    assert_eq!(gate(&load(&cut,Run::Live),ID).state,State::Unknown);
    valid.extend([end, snap(2,4,2,1,"active")]);
    assert_eq!(gate(&load(&wire(&valid),Run::Live),ID).state,State::Unknown);
    let mut full = vec![d.clone()];
    for count in 1..=64 { full.push(active(2,count+1,count)); }
    check(&full, State::Acquired, 1);
    let many = (1..=4096).map(dormant).collect::<Vec<_>>();
    let raw = wire(&many);
    let s = load(&raw, Run::Live);
    assert_eq!(s.events.len(),4096);
    assert_eq!(gate(&s,ID).state,State::Dormant);
    assert_eq!(gate(&load(&(raw.clone()+"{}\n"),Run::Live),ID).state,State::Unknown);
    println!("journal bytes={} events={} event bytes={}",raw.len(),s.events.len(),
             std::mem::size_of::<sessions::Event>());
}

#[test]
fn merged_records() {
    let mut closed = snap(1,3,1,0,"closed");
    closed["monotonic_ns"] = json!(u64::MAX);
    let raw = wire(&[dormant(1), json!({"event":"irrelevant","monotonic_ns":999}),
                     health(), active(1,2,1), closed]);
    let session = load(&raw,Run::Live);
    assert!(records::session(&session,0).is_empty());
    let records = records::session(&session,3);
    assert_eq!(records.iter().map(|r| r.number).collect::<Vec<_>>(), [3,4,5]);
    assert_eq!(records[0].gate(), Some(HEALTH));
    assert!(records[0].text.contains("schema=1"));
    assert_eq!(records[1].gate(),Some(ID));
    assert_eq!(records[2].gate(),Some(ID));
    assert_eq!(records[2].scope,ID);
    for token in ["schema=2","monotonic_ns=18446744073709551615","pid=17","launch=73",
                  "endpoint=1","sequence=3","generation=1","state=closed","consumers=0",
                  "resources=0","resource=idle_sleep_assertion","policy=last_consumer",
                  "reason=endpoint_closed"] {
        assert!(records[2].text.contains(token), "{token}");
    }
    assert_eq!(records::session(&session,1),records[2..]);
}
"""


CASES += r"""
#[test]
fn corrupt_append() {
    let prefix = wire(&[dormant(2), active(2,2,1), health()]);
    let app = json!({"event":"activity.spawn", "monotonic_ns":1010, "pid":74});
    let intact = load(&(prefix.clone()+&wire(&[app.clone()])), Run::Live);
    assert_eq!(gate(&intact,ID).state,State::Acquired);
    assert_eq!(gate(&intact,HEALTH).state,State::Acquired);
    for bad in ["{\"event\":\"qgk.snap".to_owned()+&health().to_string(),
                "{\"event\":\"qgk.snapshot\",\"monotonic_ns\":1001,\"schema\":2}".into()] {
        let failed=load(&(prefix.clone()+&bad+"\n"+&wire(&[app.clone()])), Run::Live);
        assert_eq!(failed.events.len(),4);
        assert_eq!(failed.events.last().unwrap().name,"activity.spawn");
        assert_eq!(gate(&failed,ID).state,State::Unknown);
        assert_eq!(gate(&failed,HEALTH).state,State::Unknown);
        let summary=gates::suspend(&failed);
        assert!(summary.partial);
        assert_eq!(summary.resources,0);
    }
}
"""


class BrokerReader(unittest.TestCase):
    def run_case(self, name, cases=CASES):
        admin = ROOT / "interfaces/admin"
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            manifest = (admin / "Cargo.toml").read_text()
            library = json.dumps(str(admin / "src/lib.rs"))
            manifest += f'\n[lib]\npath = {library}\n\n[[test]]\nname = "broker_reader"\npath = "probe.rs"\n'
            (directory / "Cargo.toml").write_text(manifest)
            shutil.copyfile(admin / "Cargo.lock", directory / "Cargo.lock")
            (directory / "probe.rs").write_text(cases)
            env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"))
            run = subprocess.run(["cargo", "test", "--offline", "--locked", "-j1", "--test",
                                  "broker_reader", name, "--", "--exact", "--nocapture"],
                                 cwd=directory, env=env, stdout=subprocess.PIPE, text=True)
            print(run.stdout, end="")
            run.check_returncode()
            self.assertIn("test result: ok. 1 passed", run.stdout)

    def test_independent_endpoints(self):
        self.run_case("independent_endpoints")

    def test_strict_journal(self):
        self.run_case("strict_journal")

    def test_merged_records(self):
        self.run_case("merged_records")

    def test_corrupt_append(self):
        self.run_case("corrupt_append")
