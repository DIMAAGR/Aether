"""R165-TREE. Count journal traversals inside the real Admin derivation."""
import unittest

from .selecao import ROOT, pilot


def run(case):
    admin = ROOT / "interfaces/admin/src"
    gates = (admin / "gates.rs").read_text().split("#[cfg(test)]", 1)[0]
    owner = (admin / "gates/owner.rs").read_text().replace("use serde_json::Value;", "")
    # The boundary is a parsed Event. Keep the owner's epoch logic intact.
    owner = owner[:owner.index("impl Snapshot {")] + owner[owner.index("#[derive(Default)]"):]
    gates = gates.replace("mod owner;", "mod owner {\n" + owner + "\n}")
    suspend = (admin / "gates/suspend.rs").read_text().replace("use serde_json::Value;", "")
    suspend = suspend[:suspend.index("    pub(crate) fn parse")] + suspend[suspend.index("    pub(crate) fn trace_text"):]
    gates = gates.replace("mod suspend;", "mod suspend {\n" + suspend + "\n}")
    sessions = (admin / "sessions/decode.rs").read_text()
    worker = sessions.split("pub fn worker_step", 1)[1].split("\n}", 1)[0]
    millis = (admin / "format.rs").read_text().split("pub fn millis", 1)[1].split("\n}", 1)[0]
    keys = ROOT / "src/core/constants/gates.rs"
    pilot(f'#[path="{keys}"] mod gate_keys;\n' + r"""
use std::{cell::Cell, sync::atomic::{AtomicUsize, Ordering::Relaxed}};
static PARSES: AtomicUsize = AtomicUsize::new(0);
mod format {
    pub fn millis""" + millis + r"""
    }
}
mod sessions {
    use super::*;
    pub type Sample = u32;
    pub struct Event {
        pub name:String, pub ms:f64, pub pid:Option<i32>, pub sample:Option<Sample>,
        pub monotonic_ns:u64, pub snapshot:Option<gates::Snapshot>,
        pub suspend:Option<Box<gates::SuspendEndpoint>>, pub journal_cut:bool,
    }
    pub struct Journal(Vec<Event>, Cell<usize>);
    impl Journal {
        pub fn iter(&self)->std::slice::Iter<'_,Event> {
            self.1.set(self.1.get()+1);
            self.0.iter()
        }
        pub fn last(&self)->Option<&Event> { self.0.last() }
    }
    impl<'a> IntoIterator for &'a Journal {
        type Item = &'a Event;
        type IntoIter = std::slice::Iter<'a,Event>;
        fn into_iter(self)->Self::IntoIter { self.iter() }
    }
    pub struct Session { pub events:Journal, pub live:bool }
    impl Session {
        pub fn at(&self,name:&str)->Option<f64> {
            self.events.iter().find(|e| e.name==name).map(|e| e.ms)
        }
        pub fn is_live(&self)->bool {self.live}
        pub fn short(&self)->&str {"run"}
        pub fn app(&self)->String {"Example".into()}
    }
    pub fn worker_step""" + worker.replace("{", "{ PARSES.fetch_add(1, Relaxed);", 1) + r"""
    }
    pub fn check(events:Vec<Event>,live:bool)->(Session,Vec<gates::Gate>,[usize;2]){
        let s = Session { events:Journal(events,Cell::new(0)), live };
        PARSES.store(0,Relaxed);
        let tree=gates::tree(&s);
        let counts=[s.events.1.get(), PARSES.load(Relaxed)];
        println!("events={} traversals={} worker_step={}",s.events.0.len(),counts[0],counts[1]);
        assert_eq!(tree.len(),gates::GATES.len());
        assert_eq!(tree.iter().map(|g|g.definition.id).collect::<Vec<_>>(),[
            "session.environment","binder.authority","binder.names","runtime.managed",
            "power.health","power.health.notifications","power.suspend.blockers","memory.pressure","network.control",
            "content.provider","audio.policy","storage.volume","package.catalog",
            "keystore.custody","keystore.gatekeeper","display.authority","display.buffers",
            "display.presenter","app.process",
        ]);
        (s,tree,counts)
    }
}
mod gates {
""" + gates + r"""
}
use gates::{State,Step,Gate,Snapshot};
use sessions::{check,Event};
fn e(name:&str,ms:u64,pid:i32)->Event {
    Event { name:name.into(),ms:ms as f64,pid:(pid>0).then_some(pid),sample:None,
            monotonic_ns:ms*1_000_000,snapshot:None,suspend:None,journal_cut:false }
}
fn find<'a>(rows:&'a [Gate],id:&str)->&'a Gate {
    rows.iter().find(|g|g.definition.id==id).unwrap()
}
fn main(){
""" + case + "\n}")


class AdminTree(unittest.TestCase):
    def test_journal(self):
        run(r"""
    let (_,empty,_) = check(vec![],false);
    assert!(empty.iter().all(|g|g.state==State::NotObserved));
    let mut events=vec![
        e("session.core.collected",19,0), e("visual.preview.closed",8,0),
        e("worker.graphics-allocator.started",1,9), e("allocator.ready",3,9),
        e("visual.preview.closed",4,0), e("session.core.collected",11,0),
        e("worker.audio.started",3,7), e("audio.prepare",1,7),
        e("audio.registered",3,7), e("audio.before_shutdown",4,7),
        e("worker.audio.before_cleanup",4,7), e("worker.audio.reaped",6,7),
    ];
    events[3].sample=Some(32);
    events[6].sample=Some(90);
    let (s,rows,counts)=check(events,false);
    let gpu=find(&rows,"display.buffers");
    assert_eq!((gpu.state,gpu.last,gpu.pid,gpu.activations),(State::Released,Some(32),Some(9),1));
    assert_eq!((gpu.at(Step::Free),gpu.preparation()),(Some(19.),Some(2.)));
    assert!(gates::explain(gpu,&s).contains("11 ms later"));
    let audio=find(&rows,"audio.policy");
    assert_eq!((audio.activations,audio.marks.len(),audio.retention()),(1,4,Some(2.)));
    assert_eq!(audio.marks.last().unwrap().event,"worker.audio.reaped");
    assert_eq!(find(&rows,"storage.volume").state,State::NotObserved);
    let (_,live,_)=check(vec![e("visual.preview.closed",6,0),e("session.prepare",1,0)],true);
    assert_eq!(find(&live,"session.environment").state,State::Retained);
    let (_,many,max)=check((0..4096).map(|i|e("other",i,0)).collect(),true);
    assert!(many.iter().all(|g|g.state==State::NotObserved));
    assert!(counts[0]<=2 && counts[1]<=24 && max[0]<=2 && max[1]<=8192);
""")

    def test_owner(self):
        run(r"""
    const ID:&str="power.health.notifications";
    let report=|ms,active:bool| {
        let mut line=e("qgk.snapshot",ms,8);
        line.snapshot=Some(Snapshot {
            pid:8,monotonic_ns:line.monotonic_ns,generation:active as u64,
            consumers:active as u64,resources:active as u64,
            state:if active {State::Acquired}else{State::Dormant},
            policy:"last_consumer", resource:"power_notification",
            reason:if active {"live_callbacks"}else{"never_requested"},
        });
        line
    };
    let start=||e("worker.health.started",1,8);
    let (_,rows,_)=check(vec![start()],true);
    assert_eq!(find(&rows,ID).state,State::NotObserved);
    let (_,rows,_)=check(vec![start(),report(2,false),e("session.core.collected",3,0)],false);
    assert_eq!(find(&rows,ID).state,State::Dormant);
    let mut end=e("other",6,0);
    end.journal_cut=true;
    let (_,cut,_)=check(vec![start(),report(2,true),end],true);
    assert_eq!(find(&cut,ID).state,State::Unknown);
    let (_,rows,counts)=check(vec![start(),report(2,true),e("visual.preview.closed",3,0),
                                   report(4,true),e("worker.health.reaped",5,8)],true);
    let owner=find(&rows,ID);
    assert_eq!(find(&rows,"power.health").state,State::Released);
    assert_eq!((owner.state,owner.activations),(State::Unknown,1));
    assert_eq!(owner.snapshot.unwrap().state,State::Acquired);
    assert!(owner.marks.is_empty() && owner.last.is_none());
    assert!(counts[0]<=2 && counts[1]<=10);
""")
