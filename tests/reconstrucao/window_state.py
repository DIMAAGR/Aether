"""AET-250. Count fresh allocations around the real receipt transition."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def run(body):
    base = ROOT / "src/platforms/macos/window"
    state = (base / "state.rs").read_text().split("#[cfg(test)]\nmod tests;")[0]
    pilot(FRESH_COUNTER + "\nmod pacing {\n" + (base / "pacing.rs").read_text()
          + "\n}\nmod state {\n" + state + r"""
use Action::*;
use crate::{FRESH, Relaxed};
const NOW:Now=Now{at:100.,visible:true,asleep:false,locked:false,key:true,refresh:1./60.};
fn image(number:i64,shared:bool)->Event {Event::Image{number,size:[600,800],shared}}
fn drawn(number:i64)->Event {Event::Drawn{number,done:true}}
fn gpu(number:i64)->Event {Event::Gpu{number,success:true}}
fn display(number:i64)->Event {Event::Display{number,at:100.}}
fn shown(number:i64)->Action {Shown{number,at:100.}}
fn first()->State {
    let mut s=State::new(None,false,99.);
    assert_eq!(s.step(image(1,false),NOW),[Size([600,800]),Open,Draw(1)]);
    assert!(s.step(drawn(1),NOW).is_empty());
    assert!(s.step(gpu(1),NOW).is_empty());
    s
}
fn opened()->State {
    let mut s=first();
    assert_eq!(s.step(display(1),NOW),[Send(1),shown(1)]);
    s
}
fn queued(s:&mut State,n:i64) {
    assert_eq!(s.step(image(n,true),NOW),[Draw(n)]);
    assert!(s.step(drawn(n),NOW).is_empty());
    assert_eq!(s.step(gpu(n),NOW),[Send(FRAME|n)]);
}
fn skipped()->State {
    let mut s=opened();
    for n in 2..=9 {
        queued(&mut s,n);
        assert!(s.step(Event::Display{number:n,at:0.},NOW).is_empty());
    }
    queued(&mut s,10);
    assert_eq!(s.overtaken.len(),8);
    s
}
fn measured(s:&mut State,n:i64,expected:&[Action])->usize {
    let before=FRESH.load(Relaxed);
    let out=s.step(display(n),NOW);
    let count=FRESH.load(Relaxed)-before;
    assert_eq!(out,expected);
    assert_eq!(s.overtaken.capacity(),0,"release the old queue");
    count
}
pub(super) fn check() {
""" + body + "\n}\n}\nfn main(){state::check();}\n")


class WindowState(unittest.TestCase):
    def test_receipt_allocations(self):
        run(r"""
    let mut a=first();
    let mut b=skipped();
    let ordinary=measured(&mut a,1,&[Send(1),shown(1)]);
    let mut expected:Vec<_>=(2..=10).map(Send).collect();
    expected.push(shown(10));
    let skipped=measured(&mut b,10,&expected);
    queued(&mut a,2);
    queued(&mut a,3);
    assert!(a.step(display(3),NOW).is_empty());
    let ordered=measured(&mut a,2,&[Send(2),shown(2),Send(3),shown(3)]);
    let p=PANEL+1;
    let panel=Panel{number:p,modal:Some(Modal{base_frame:3,base:true}),content:Content::Image};
    assert_eq!(a.step(Event::Panel(panel),NOW),[Draw(p)]);
    assert!(a.step(drawn(p),NOW).is_empty());
    assert!(a.step(gpu(p),NOW).is_empty());
    let modal=measured(&mut a,p,&[Send(p),shown(p)]);
    assert_eq!((a.last,b.last),(3,10));
    assert_eq!([ordinary,skipped,ordered,modal],[1,1,1,1]);
""")

    def test_revoked_allocations(self):
        run(r"""
    let mut counts=[0;2];
    let mut plain=opened();
    assert_eq!(plain.step(image(2,false),NOW),[Draw(2)]);
    assert!(plain.step(drawn(2),NOW).is_empty());
    assert!(plain.step(gpu(2),NOW).is_empty());
    for (i,(mut s,n)) in [(plain,2),(skipped(),10)].into_iter().enumerate() {
        assert_eq!(s.step(Event::Close,NOW),[StopInput,Send(code(9,0))]);
        assert!(s.step(Event::Ended,NOW).is_empty());
        assert!(!s.reads());
        counts[i]=measured(&mut s,n,&[shown(n),End{well:true}]);
        assert_eq!(s.deadline(),None);
        assert!(s.step(display(n),NOW).is_empty());
    }
    assert_eq!(opened().step(display(42),NOW),[End{well:false}]);
    assert_eq!(counts,[1,1],"no auxiliary receipt after revocation");
""")
