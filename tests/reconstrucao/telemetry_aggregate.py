"""R244-INDEX. Isolate coverage allocations from JSON growth and fixture setup."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def run(case):
    # Extend the existing counter locally. Forward every allocation unchanged.
    counter = FRESH_COUNTER.replace(
        "FRESH.fetch_add(1, Relaxed);",
        "FRESH.fetch_add(1, Relaxed); REQUESTED.fetch_add(layout.size(), Relaxed);",
    ).replace("unsafe { System.realloc", "GROWS.fetch_add(1, Relaxed); unsafe { System.realloc")
    pilot(counter + r'''
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static GROWS: AtomicUsize = AtomicUsize::new(0);
mod core {
    pub mod constants {
        #[path="@ROOT@/src/core/constants/units/mod.rs"] pub mod units;
        #[path="@ROOT@/src/core/constants/telemetry/mod.rs"] pub mod telemetry;
    }
 pub mod contracts {
    #[path="@ROOT@/src/core/contracts/telemetry.rs"] pub mod telemetry;
} }
use core::contracts::telemetry::*;
mod activation { #[derive(Debug)] pub enum Mode { Detailed } }
#[path="@ROOT@/src/core/services/telemetry/aggregate.rs"] mod aggregate;
#[path="@ROOT@/src/core/services/telemetry/export.rs"] mod export;
use aggregate::Batch;
fn event(span:u64,parent:Option<u64>,start_ns:u64,end_ns:u64)->Event {
    Event {
        site:Site { name:"sample",module:"pilot",file:"sample.rs",line:1 },
        thread:1,trace:2,span,parent,start_ns,end_ns,
        outcome:Outcome::Returned, metrics:Metrics::default(),
    }
}
fn batch(events:Vec<Event>)->Batch {
    Batch { context:Context{session:1,generation:2,process:3,pid:4},events,
            loss:Loss::default(),closed:true,fragmented:false }
}
fn reset() {
    FRESH.store(0,Relaxed);
    REQUESTED.store(0,Relaxed);
    GROWS.store(0,Relaxed);
}
fn measure(b:&Batch,expected:&[Option<u64>])->bool {
    assert_eq!(b.events.len(),expected.len());
    reset();
    let index=b.coverage();
    let fresh=FRESH.load(Relaxed);
    let requested=REQUESTED.load(Relaxed);
    let grows=GROWS.load(Relaxed);
    reset();
    for (e,duration) in b.events.iter().zip(expected) {
        assert_eq!(index.exclusive_ns(e),*duration);
    }
    assert_eq!(FRESH.load(Relaxed),0);
    assert_eq!(GROWS.load(Relaxed),0);
    drop(index);
    let limit=2*1024*1024;
    let mut json=Vec::with_capacity(limit);
    reset();
    b.write_json(&mut json,limit).unwrap();
    let report=FRESH.load(Relaxed);
    let text=std::str::from_utf8(&json).unwrap();
    let rows:Vec<_>=text.split(r#""span":""#).skip(1).collect();
    assert_eq!(rows.len(),expected.len());
    for ((e,duration),row) in b.events.iter().zip(expected).zip(rows) {
        assert!(row.starts_with(&format!("{}\"",e.span)));
        let value=duration.map_or_else(|| "null".into(),|n|format!("\"{n}\""));
        assert!(row.contains(&format!(r#""exclusive_ns":{value},"#)));
    }
    let children=if b.closed && !b.fragmented && b.loss==Loss::default() {
        b.events.iter().filter(|e|e.parent.is_some()).count()
    } else {0};
    let want=usize::from(children>0);
    println!("n={} indexed={children} fresh={fresh} requested={requested} grows={grows} report_fresh={report}",expected.len());
    (fresh,requested,grows,report)==(want,children*size_of::<&Event>(),0,want+1)
}
fn main() {
''' .replace("@ROOT@", ROOT.as_posix()) + case + "\n}")


class AggregateIndex(unittest.TestCase):
    def test_deep_and_sparse(self):
        run(r"""
    let roots=batch((1..=64).map(|n|event(n,None,0,1)).collect());
    assert!(measure(&roots,&[Some(1);64]));
    let chain=batch((1..=64).rev().map(|n|event(n,(n!=1).then_some(n-1),n,130-n)).collect());
    let chain_ok=measure(&chain,&[Some(2);64]);
    let mut rows=Vec::new();
    let mut expected=Vec::new();
    for n in (1..=512).rev() {
        let span=n*10_000_000;
        rows.push(event(span+1,Some(span),3,7));
        rows.push(event(span,None,0,10));
        expected.extend([Some(4),Some(6)]);
    }
    let pairs_ok=measure(&batch(rows),&expected);
    let mut sparse=roots;
    sparse.events.push(event(99,Some(7),0,1));
    let mut expected=[Some(1);65];
    expected[6]=Some(0);
    let sparse_ok=measure(&sparse,&expected);
    assert!(chain_ok && pairs_ok && sparse_ok);
""")

    def test_overlaps_and_loss(self):
        run(r"""
    let mut b=batch(vec![
        event(1,None,0,100),event(3,Some(1),40,80),event(2,Some(1),20,60),
        event(4,Some(1),20,50),event(5,Some(1),80,90),event(6,Some(3),45,50),
        Event{thread:8,..event(7,Some(1),0,110)},Event{trace:7,..event(8,Some(1),0,120)},
        Event{outcome:Outcome::Point,..event(9,Some(1),33,33)},
    ]);
    let overlap=measure(&b,&[Some(30),Some(35),Some(40),Some(30),Some(10),Some(5),Some(110),Some(120),Some(0)]);
    for bad in [event(1,Some(1),1,2),event(10,Some(1),90,101),event(10,Some(1),55,54)] {
        b.events.push(bad);
        assert_eq!(b.coverage().exclusive_ns(&b.events[0]),None);
        b.events.pop();
    }
    b.closed=false;
    assert!(measure(&b,&[None;9]));
    b.closed=true;
    b.fragmented=true;
    assert!(measure(&b,&[None;9]));
    b.fragmented=false;
    b.loss.depth=1;
    assert!(measure(&b,&[None;9]));
    let mut wide=vec![event(1,None,0,1024)];
    wide.extend((0..1024).rev().map(|n|event(n+2,Some(1),n,n+1)));
    let mut expected=[Some(1);1025];
    expected[0]=Some(0);
    let fan=measure(&batch(wide),&expected);
    assert!(overlap && fan);
""")
