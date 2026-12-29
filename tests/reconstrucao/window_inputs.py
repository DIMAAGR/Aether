"""Isolated window logic. No AppKit events, network requests or tools of the guest."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def window(body):
    source = ROOT / "src/platforms/macos/window"
    modules = "\n".join(f'#[path="{source / name}.rs"] mod {name};'
                        for name in ["geometry", "input", "actions"])
    pilot(FRESH_COUNTER + modules + r"""
fn measure<T>(op: impl FnOnce() -> T) -> (T,usize) {
    let start = FRESH.load(Relaxed);
    let result = std::hint::black_box(op());
    (result,FRESH.load(Relaxed)-start)
}
""" + body)


class WindowInputs(unittest.TestCase):
    def test_keystroke_work(self):
        window(r"""
use input::{strokes,Input};
use geometry::{Rect,Size};
fn main() {
    const DOWN:u64 = 4 << 32;
    const UP:u64 = 5 << 32;
    const REPEAT:u64 = 6 << 32;
    const ALT:u64 = 3 << 16;
    const SHIFT:u64 = 1 << 16;
    let (composed,first) = measure(|| strokes("ÿ",false));
    assert_eq!(composed,Some(vec![ALT|117,121]));
    assert_eq!(strokes("y\u{308}",false),composed);
    assert_eq!(strokes("Ä",true),Some(vec![ALT|117,65]));
    assert_eq!(strokes("e\u{301}",false),Some(vec![ALT|101,101]));
    let (unsupported,last) = measure(|| strokes("🦀",false));
    assert!(unsupported.is_none());
    assert!(strokes("a\u{301}x",false).is_none());
    assert_eq!(strokes("Ç",false),Some(vec![ALT|67]));
    let mut input = Input::default();
    assert_eq!(input.key_down(9,&["z"],false),[DOWN|122]);
    let (sent,work) = measure(||input.key_down(2,&["é","🦀","A","🦀"],true));
    assert_eq!(sent,[DOWN|ALT|101,UP|ALT|101,DOWN|101,UP|101,DOWN|SHIFT|65]);
    assert_eq!(input.key_repeat(2),Some(REPEAT|SHIFT|65));
    assert!(input.key_down(2,&["b"],false).is_empty());
    assert_eq!(input.key_down(4,&["a"],false),[UP|SHIFT|65,DOWN|97]);
    assert_eq!(input.key_up(2),None);
    let area = Rect{x:0.,y:0.,size:Size{width:4.,height:4.}};
    assert_eq!(input.touch_down(area,2.,2.),Some(0x80008000));
    assert_eq!(input.cancel(),[UP|97,UP|122,(3<<32)|0x80008000]);
    assert!(input.cancel().is_empty());
    assert!(input.key_repeat(4).is_none());
    println!("matched={first} unsupported={last} key_down={work}");
    assert_eq!((first,last),(1,0));
    // Two translated characters plus the outgoing message vector at most.
    assert!(work<=3,"fresh allocations {work}");
}
""")

    def test_desk_work(self):
        window(r"""
use actions::{Act,Desk,Kept,Scene,web};
fn main() {
    let front = Scene {at:10.,ready:true,front:true,sheet:false,toast:false};
    let behind = Scene {front:false,..front};
    let mut desk = Desk::default();
    desk.click(9.);
    let (bad,invalid) = measure(||desk.ask(11,"1\nAPP\nok?\n1\nmore",front));
    assert_eq!(bad,None);
    assert_eq!(desk.ask(11,"3\nAPP\nok?\n1",front),None);
    let (allowed,permission) = measure(||desk.ask(11,"1\nAPP\nok?\n1",behind));
    assert_eq!(allowed,Some(Act::Permission{kept:Kept::InSettings,app:"APP".into(),
        question:"ok?".into(),works:true,clicked:true}));
    assert!(matches!(desk.ask(11,"1\nAPP\nok?\n0",front),
        Some(Act::Permission{clicked:false,works:false,..})));
    desk.click(8.9);
    assert_eq!(desk.ask(13,"1",front),None);
    desk.click(10.);
    assert_eq!(desk.ask(13,"1",behind),None);
    assert_eq!(desk.ask(13,"1",front),Some(Act::Wait));
    assert_eq!(desk.ask(15,"1\nimage/png",front),None);
    assert_eq!(desk.ask(15,"1\nimage/png\n/a",Scene{sheet:true,..front}),None);
    let (shown,show) = measure(||desk.ask(15,"1\nimage/png\n/a\nb",front));
    assert_eq!(shown,Some(Act::Show{folder:"/a\nb".into(),mime:"image/png".into(),choosing:true}));
    assert_eq!(desk.ask(16,"/b",front),None);
    desk.click(10.);
    assert_eq!(desk.ask(13,"2",front),Some(Act::Wait));
    assert_eq!(desk.ask(15,"1\nimage/png\n/a",front),None);
    assert_eq!(desk.ask(14,"/b",front),None);
    let (valid,labels) = measure(||web("HTTPS://a.b.example/path?query=ok"));
    assert!(valid);
    for bad in ["http://a", "https://a.local", "http://x..example","https://x.123",
                "https://XN--a.example", "http://x.-y", "https://x.y-", "https://x.y",
                "https://x.internal", "http://x.LOCALHOST", "http://a@example.org"] {
        assert!(!web(bad));
    }
    desk.click(10.);
    assert_eq!(desk.ask(1,"http://a",front),None);
    assert_eq!(desk.ask(1,"https://a.example",front),None);
    assert_eq!((invalid,permission,show,labels),(0,2,2,0));
}
""")
