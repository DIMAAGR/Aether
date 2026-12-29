"""AET-241. Private scratch ownership and teardown, isolated from the host's runs."""
import unittest

from .broker_reader import BrokerReader
from .session_cache import CASES as CACHE


# Share the private root and journal writers only, never another selector.
CASES = "#![allow(unused_imports, dead_code)]\n" + CACHE.split("#[test]", 1)[0] + r"""
use aether_admin::runs::Process;
const WORKER: &str = r#"{"event":"worker.activity-probe.started","monotonic_ns":5,"pid":2147483647,"start_ticks":51}
"#;
fn owner(hidden: bool, start: u64) -> Run {
    Run { pid: 7, start: 8, at: 2, private: hidden, regime: Regime::QuickCore, bench: false,
        target: String::new(), processes: vec![
            Process {name:"aether".into(), pid:7, start:8},
            Process {name:"activity-probe".into(), pid:i32::MAX, start},
        ] }
}
fn temporary() -> PathBuf {
    let file = put("temp.scratch/session", &format!("{WORKER}{END}"));
    fs::write(file.with_file_name("activity-probe.stdout"), "observing org.example\n").unwrap();
    file
}

#[test]
fn terminal_privacy() {
    let mut sessions = fresh();
    let file = temporary();
    put("kept", END);
    sessions.scan = Scan(|| vec![owner(true,51)]);
    assert!(sessions.refresh(8));
    assert_eq!(sessions.items.len(),1,"private withdrawal shown");
    assert_eq!(sessions.items[0].id,"kept");
    fs::write(&file, WORKER).unwrap();
    sessions.beat(8);
    assert_eq!(sessions.items.len(),1,"private interruption shown");
    sessions.scan = Scan(Vec::new);
    sessions.beat(8);
    assert_eq!(sessions.items.len(),1,"disappearance is not permission");
    fs::write(&file, END).unwrap();
    sessions.beat(8);
    assert_eq!(sessions.items.len(),1,"terminal record alone is not permission");
    fs::remove_file(file).unwrap();
    sessions.beat(8);
    assert_eq!(sessions.items[0].id,"kept");
}

#[test]
fn ownership() {
    let mut s = fresh();
    let file = temporary();
    s.scan = Scan(|| vec![owner(false,51)]);
    assert!(s.refresh(8));
    assert_eq!(s.items[0].state, State::Ended);
    assert_eq!(s.items[0].workers.len(),1,"adopted a live process after withdrawal");
    assert_eq!(s.items[0].package,"org.example");
    s.scan = Scan(|| vec![owner(false,51),owner(true,51)]);
    assert!(s.beat(8));
    assert!(s.items.is_empty(),"ambiguous owner exposed");
    s.scan = Scan(|| vec![owner(true,51),owner(false,51)]);
    s.beat(8);
    assert!(s.items.is_empty());
    s.scan = Scan(|| vec![owner(false,52)]);
    s.beat(8);
    assert!(s.items.is_empty(),"reused PID accepted");
    s.scan = Scan(|| vec![owner(false,51),owner(false,51)]);
    s.beat(8);
    assert!(s.items.is_empty(),"multiple matches accepted");
    fs::write(&file,WORKER.replace("51","0")).unwrap();
    s.scan = Scan(|| vec![owner(false,0)]);
    s.beat(8);
    assert!(s.items.is_empty(),"missing start accepted");
    fs::write(&file,WORKER).unwrap();
    s.scan = Scan(|| vec![owner(false,51),owner(true,52)]);
    s.beat(8);
    assert_eq!(s.items[0].state,State::Interrupted);
}

#[test]
fn direct_load() {
    let _sessions = fresh();
    let file = temporary();
    let dir = file.parent().unwrap();
    assert!(Session::load(dir).is_none(),"no ownership context");
    let alias = Path::new(ROOT).join("activity-alias");
    symlink(dir.canonicalize().unwrap(),&alias).unwrap();
    assert!(Session::load(&alias).is_none(),"directory alias");
    let kept = put("public",END);
    assert_eq!(Session::load(kept.parent().unwrap()).unwrap().id,"public");
}
"""


class ScratchPrivacy(unittest.TestCase):
    def test_terminal_privacy(self):
        BrokerReader.run_case(self, "terminal_privacy", CASES)

    def test_ownership(self):
        BrokerReader.run_case(self, "ownership", CASES)

    def test_direct_load(self):
        BrokerReader.run_case(self, "direct_load", CASES)
