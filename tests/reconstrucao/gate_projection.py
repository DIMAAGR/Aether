"""Measure the public Admin projections against the same typed journal."""
import unittest
from unittest.mock import patch

from . import admin_tree
from .allocations import FRESH_COUNTER
from .selecao import pilot


FIXTURE = r"""
    fn report(endpoint:u32, sequence:u64, state:State, closed:bool)->Event {
        let mut event=e("qgk.snapshot",sequence,17);
        let active=state==State::Acquired;
        event.suspend=Some(Box::new(gates::SuspendEndpoint{
            launch:73,endpoint,pid:17,sequence,monotonic_ns:event.monotonic_ns,
            generation:u64::from(state!=State::Dormant && !closed),
            consumers:u64::from(active),resources:u64::from(active),state,
            reason:if closed {"endpoint_closed"} else if active {"live_blockers"}
                   else {"never_requested"},closed,complete:true,
        }));
        event
    }
    let dormant=|i| report(i,1,State::Dormant,false);
    let id=gates::SUSPEND_ID;
"""


def count_endpoint_arrays(source):
    # Reuse the exact caller and event doubles from R165-TREE. Count matching
    # System requests only between projection boundaries, never during setup.
    hook = "FRESH.fetch_add(1, Relaxed);"
    if FRESH_COUNTER.count(hook) != 1:
        raise AssertionError("review allocation hook")
    counter = FRESH_COUNTER.replace(hook, "if layout.size() == TARGET { " + hook + " }")
    pilot(source + "\nmod probe {\n" + counter + r"""
    const TARGET:usize=4096*size_of::<super::gates::SuspendEndpoint>();
    pub fn take()->usize { FRESH.swap(0,Relaxed) }
}
""")


class GateProjection(unittest.TestCase):
    def test_endpoint_storage(self):
        with patch.object(admin_tree, "pilot", count_endpoint_arrays):
            admin_tree.run(FIXTURE + r"""
    let (s,_,_)=check((1..=4096).rev().map(dormant).collect(),true);
    probe::take();
    let plain=gates::tree(&s);
    let list=probe::take();
    let (rich,detail)=gates::tree_with_suspend(&s);
    let selected=probe::take();
    let isolated=gates::suspend(&s);
    let separate=probe::take();
    let text=gates::explain(find(&plain,id),&s);
    let explanation=probe::take();
    assert_eq!(plain.len(),rich.len());
    for (a,b) in plain.iter().zip(&rich) {
        assert_eq!((a.definition.id,a.state,a.activations),(b.definition.id,b.state,b.activations));
    }
    assert_eq!(find(&plain,id).state,State::Dormant);
    assert_eq!(detail.endpoints,isolated.endpoints);
    assert_eq!(detail.endpoints.len(),4096);
    assert!(detail.endpoints.iter().zip(1..=4096).all(|(e,i)| e.endpoint==i && e.complete));
    assert!(text.contains("4096"));
    println!("endpoint arrays: list={list} detail={selected} suspend={separate} explain={explanation}");
    assert_eq!([list,selected,separate,explanation],[0,1,1,0]);
""")

    def test_valid_denominator(self):
        admin_tree.run(FIXTURE + r"""
    let active=|i| report(i,2,State::Acquired,false);
    let closed=|i| report(i,2,State::Released,true);
    let (s,rows,_)=check(vec![dormant(1),active(1),active(2),closed(3)],true);
    let gate=find(&rows,id);
    let (rich,detail)=gates::tree_with_suspend(&s);
    assert_eq!(gate.state,State::Unknown);
    assert_eq!(gate.activations,1);
    assert_eq!(find(&rich,id).state,gate.state);
    assert!(detail.partial);
    assert_eq!((detail.endpoints.len(),detail.consumers,detail.resources),(3,1,1));
    let why=gates::explain(gate,&s);
    println!("mixed: {why}");
    assert!(why.contains("1 of 3") && why.contains("0 closed") &&
            why.contains("1 consumer") && why.contains("1 resource"));
    let mut cut=active(1);
    cut.journal_cut=true;
    for events in [vec![active(1)],vec![dormant(1),cut]] {
        let (s,rows,_)=check(events,true);
        let why=gates::explain(find(&rows,id),&s);
        assert!(why.contains("unavailable") && !why.contains("0 consumers") &&
                !why.contains("0 resources"),"{why}");
    }
    let (s,rows,_)=check(vec![dormant(1),closed(1)],false);
    let why=gates::explain(find(&rows,id),&s);
    assert_eq!(find(&rows,id).state,State::Released);
    assert!(why.contains("1 closed") && why.contains("0 consumers") &&
            why.contains("0 resources"),"{why}");
    let (s,rows,_)=check(vec![],true);
    assert_eq!(find(&rows,id).state,State::NotObserved);
    assert!(gates::explain(find(&rows,id),&s).contains("No valid blocker report"));
""")
