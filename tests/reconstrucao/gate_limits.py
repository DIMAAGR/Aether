"""AET-165. Bounded mixed owner history, with no GPUI or live workers."""
import unittest

from .selecao import ROOT, pilot


ADMIN = ROOT / "interfaces/admin/src"
VIEW = ROOT / "interfaces/studio/src/pages/qgk.rs"


def between(text, left, right):
    start = text.index(left)
    return text[start:text.index(right, start)]


def run(body):
    gates = (ADMIN / "gates.rs").read_text()
    suspend = (ADMIN / "gates/suspend.rs").read_text()
    owner = (ADMIN / "gates/owner.rs").read_text()
    records = (ADMIN / "records.rs").read_text()
    # Keep real metadata and conversion. Substitute only the producer inputs,
    # unrelated journals and worker lookup. Count formats before allocating.
    trace = between(suspend, "pub(crate) fn trace_text", "fn follows")
    trace = trace.replace("format!(", "super::count(); format!(")
    keys = ROOT / "src/core/constants/gates.rs"
    pilot(f'#[path="{keys}"] mod gate_keys;\n' + r"""
use std::{path::PathBuf, cell::Cell};
thread_local! {
    static READS: Cell<usize> = Cell::new(0);
    static FORMATS: Cell<usize> = Cell::new(0);
}
fn count() { FORMATS.set(FORMATS.get()+1); }
mod gates {
    pub struct Definition { pub worker: Option<&'static str>, pub id: &'static str }
    pub const GATES: [Definition;0] = [];
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
""" + between(gates, "pub enum State", "pub struct Definition") + r"""
    pub mod health {
        use super::State;
""" + between(owner, "pub(super) const ID", "pub(crate) fn parse").replace(
        "        ID\n", "        crate::count(); ID\n") + r"""
    }}
    pub use health::Snapshot;
""" + between(suspend, "pub const SUSPEND_ID", "pub(crate) fn parse") + trace + r"""
    }
}
mod sessions {
    use super::*;
    pub const APP:&str="app";
    pub const JOURNAL:&str="activation.jsonl";
    pub struct Event {
        pub snapshot: Option<gates::Snapshot>, pub suspend: Option<Box<gates::SuspendEndpoint>>,
        pub monotonic_ns:u64, pub journal_line:usize,
    }
    pub struct Session {
        pub id:String, pub path:PathBuf, pub started:u64, pub origin_ns:u64, pub events:Vec<Event>
    }
    impl Session { pub fn app(&self)->String {"app.test".into()} }
    pub enum Level {Info,Warn,Error}
    pub struct Line {
        pub at:u64, pub time:String, pub level:Level, pub source:String, pub text:String,
        pub tag:String, pub pid:String, pub tid:String, pub file:PathBuf, pub number:usize,
    }
    pub fn logs(_: &Session, limit:usize)->Vec<Line> {
        assert!(limit > 0);
        READS.set(READS.get()+1);
        vec![]
    }
}
use sessions::{Level,Session,Event};
pub struct Presence;
fn administrative(_: &[Presence])->Vec<Record>{vec![]}
fn batch(_: &str)->Vec<Record>{vec![]}
""" + between(records, "pub const LIMIT", "pub fn batch(") + between(
        records, "pub fn merge(", "#[derive(") + r"""
const H:&str="power.health.notifications";
const B:&str="power.suspend.blockers";
fn fixture(id:&str, types:impl IntoIterator<Item=char>)->Session {
    let events=types.into_iter().enumerate().map(|(i,c)| Event {
        snapshot:(c=='H').then(||gates::Snapshot {
            pid:13, monotonic_ns:2000001, generation:1, consumers:2, resources:1,
            state:gates::State::Acquired, policy:"last_consumer", resource:"power_notification",
            reason:"live_callbacks",
        }),
        suspend:(c=='B').then(||Box::new(gates::SuspendEndpoint {
            pid:23, launch:37, endpoint:i as u32+1, sequence:1, monotonic_ns:2000001,
            generation:0, consumers:0, resources:0, state:gates::State::Dormant,
            closed:false, complete:true, reason:"never_requested",
        })),
        monotonic_ns:2000001, journal_line:i+1,
    }).collect();
    Session {id:id.into(),path:PathBuf::from(id),started:17,origin_ns:1,events}
}
fn numbers(rows:&[Record])->Vec<usize>{ rows.iter().map(|r|r.number).collect() }
fn checked(s:&Session,n:usize)->Vec<Record>{
    READS.set(0); FORMATS.set(0);
    let rows=session(s,n);
    assert_eq!(READS.get(),usize::from(n>0));
    assert_eq!(FORMATS.get(),rows.len());
    assert!(rows.len()<=n);
    rows
}
fn main(){
""" + body + "\n}")


class GateLimits(unittest.TestCase):
    def test_mixed(self):
        run(r"""
    let s=fixture("one", "B.HBB".chars());
    assert!(checked(&s,0).is_empty());
    assert!(checked(&fixture("empty","...".chars()),2).is_empty());
    assert_eq!(numbers(&checked(&fixture("one","HH.H".chars()),2)),[2,4]);
    assert_eq!(numbers(&checked(&s,1)),[5]);
    assert_eq!(numbers(&checked(&s,3)),[3,4,5]);
    assert_eq!(numbers(&checked(&s,4)),[1,3,4,5]);
    assert_eq!(numbers(&checked(&fixture("one","B.B.BB".chars()),2)),[5,6]);
    for (older,newer,gate,pid) in [('H','B',H,"13"),('B','H',B,"23")] {
        let s=fixture("one",[older,'.'].into_iter().chain(std::iter::repeat_n(newer,400)));
        let rows=checked(&s,400);
        assert_eq!(rows.len(),400);
        assert_eq!(rows[0].gate(),Some(gate));
        assert_eq!(rows[0].number,1);
        assert_eq!(rows[0].pid,pid);
        assert_eq!(numbers(&rows[1..]),(4..=402).collect::<Vec<_>>());
        assert_eq!(numbers(&checked(&s,2)),[1,402]);
        assert!(rows.iter().all(|r|r.at==17 && r.time=="+2ms" && r.session.as_deref()==Some("one")
            && r.file==s.path.join(sessions::JOURNAL) && r.tag=="qgk.snapshot"
            && r.matches("monotonic_ns=2000001") && r.matches("app.test")));
        let filtered=rows.iter().filter(|r|r.source==Source::Runtime &&
            r.severity.rank()==0 && r.matches(gate)).collect::<Vec<_>>();
        assert_eq!(filtered,[&rows[0]]);
        assert!(!rows[0].matches("missing"));
    }
""")

    def test_budget(self):
        run(r"""
    assert_eq!((PER_WORKER,LIMIT),(400,6000));
    let s=fixture("one",['B'].into_iter().chain(std::iter::repeat_n('H',600)));
    let rows=collect(&[&s],&[],&[]);
    assert_eq!((rows.len(),READS.get(),FORMATS.get()),(400,1,400));
    let mut all=vec![rows.last().unwrap().clone();LIMIT-399];
    all[0].at=18;
    let merged=merge(rows.into_iter().chain(all).collect());
    assert_eq!(merged.len(),LIMIT);
    assert_eq!(merged.last().unwrap().at,18);
    assert_eq!(numbers(&merged[..399]),(203..=601).collect::<Vec<_>>());
    assert!(merged.iter().all(|r|r.gate()==Some(H)));
""")

    def test_policy(self):
        detail = between(VIEW.read_text(), "fn suspend_detail(", "\n}")
        for field in ["policy", "resource"]:
            self.assertIn(f".{field}()", detail)
            self.assertLess(detail.index("State::NotObserved"), detail.index(f".{field}()"))
        self.assertNotRegex(detail, r"\.events\b|\.clone\(|gates::suspend\(")
        run(r"""
    let s=fixture("one",['B']);
    let e=s.events[0].suspend.as_ref().unwrap();
    assert_eq!((e.policy(),e.resource()),("last_consumer","idle_sleep_assertion"));
    let row=&checked(&s,1)[0];
    assert!(row.matches(&format!("policy={}",e.policy())));
    assert!(row.matches(&format!("resource={}",e.resource())));
""")
