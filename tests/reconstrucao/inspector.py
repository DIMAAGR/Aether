"""R165-UI. Structural check of the read-only Studio projection, without GPUI."""
from pathlib import Path
import re
import unittest


PAGES = Path(__file__).resolve().parents[2] / "interfaces/studio/src/pages"


class Inspector(unittest.TestCase):
    def test_owner_snapshot(self):
        page = (PAGES / "qgk.rs").read_text()
        colors = (PAGES / "mod.rs").read_text()
        self.assertTrue("Gate::Dormant" in colors and "Gate::NotObserved" in colors)
        self.assertIn("gates::tree(&s)", page)
        detail = page.split("fn gate_detail(", 1)[1].split("fn gate_side(", 1)[0]
        self.assertIn("g.snapshot", detail)
        self.assertIn("gates::explain(g, s)", detail)
        self.assertIn("g.state.name()", detail)
        self.assertIn("g.activations", detail)
        self.assertIn("Owner snapshot", detail)
        # A missing publication must not fall through to zero activations or
        # a fictitious process. No snapshot acquires a stage-based duration.
        projection = detail.split("let steps:", 1)[0]
        self.assertIn("g.state == State::NotObserved", projection)
        self.assertNotIn("g.held(", projection)
        self.assertNotIn("inside the core", detail)
        fields = set(re.findall(r"\bsnapshot\.(\w+)", detail))
        self.assertTrue({"pid", "monotonic_ns", "generation", "state", "consumers",
                         "resources", "policy", "resource", "reason"} <= fields, fields)
        tree = page.split("fn gate_tree(", 1)[1].split("fn gate_timeline(", 1)[0]
        self.assertIn("State::NotObserved", tree)
        self.assertIn("snapshot.consumers", tree)
        self.assertNotIn("holding(c)", tree)
        timeline = page.split("fn gate_timeline(", 1)[1].split("fn gate_graph(", 1)[0]
        self.assertIn("snapshot.state.name()", timeline)
        self.assertNotIn("monotonic_ns", timeline)
        # Neither a child definition nor the current app proves an acquisition.
        sidebar = page.split("fn gate_side(", 1)[1]
        self.assertNotIn("s.app()", sidebar)
        self.assertIn('unavailable("trim"', sidebar)
        self.assertNotIn("no inspection", page.lower())
        self.assertNotIn("releases every gate", page.lower())
        self.assertNotRegex(page, r"\b(?:request_trim|trim_gate|try_acquire|release_gate)\s*\(")
        self.assertNotRegex(page, r"\b(?:Step|Mark|Snapshot)\s*\{")

    def test_navigation(self):
        log = (PAGES / "logs.rs").read_text().split("fn record(", 1)[1]
        gate = (PAGES / "qgk.rs").read_text().split("fn gate_side(", 1)[1]
        self.assertIn('button("to-timeline", "Open Inspector"', log)
        self.assertIn("this.view.gate = gate.map(Into::into);", log)
        self.assertIn("this.view.gates = 1;", log)
        self.assertIn('this.inputs.gates.update(cx, |i, cx| i.set("", cx))', log)
        self.assertIn("if g.snapshot.is_some()", gate)
        self.assertIn("g.definition.id", gate.split("if g.snapshot.is_some()", 1)[1].split("else", 1)[0])
        self.assertIn('g.definition.worker.unwrap_or("")', gate)
        self.assertIn("i.set(word, cx)", gate)

    def test_one_collector_per_request(self):
        from .selecao import pilot
        studio = (PAGES.parent / "studio/navigation.rs").read_text()
        def method(name):
            at = studio.index(f"    pub fn {name}(")
            return studio[at:studio.index("\n    }", at)+6]
        pilot(r"""
use std::marker::PhantomData;
struct Context<T>(PhantomData<T>);
impl<T> Context<T> { fn notify(&self){} }
#[derive(PartialEq,Clone,Copy)] enum Page { Logs, Qgk }
type Scope=u32;
struct ScrollHandle;
impl ScrollHandle {fn new()->Self{Self}}
#[derive(Default)] struct View {
    scope:Scope, source:Option<()>, severity:u32, record:Option<()>, paused:Option<()>
}
struct Studio{
    page:Page,view:View,trail:Vec<Page>,menu:Option<()>,overlay:Option<()>,
    scroll:ScrollHandle,turn:usize
}
impl Studio{
    fn acquire(&mut self, _: &mut Context<Self>){ self.turn+=1; }
""" + method("go") + method("logs_of") + r"""
}
fn main(){
 let mut cx=Context(PhantomData);
 let mut s=Studio{page:Page::Qgk,view:View::default(),trail:vec![],menu:None,overlay:None,
                  scroll:ScrollHandle,turn:0};
 s.logs_of(4,&mut cx);
 let first=s.turn;
 s.view.paused=Some(());
 s.logs_of(9,&mut cx);
 eprintln!("first={first}, total={}, paused={}",s.turn,s.view.paused.is_some());
 assert_eq!((first,s.turn,s.view.scope,s.view.paused),(1,2,9,None));
 assert_eq!(s.trail.len(),1);
}
""")

    def test_borrowed_log_keys(self):
        logs = (PAGES / "logs.rs").read_text()
        self.assertNotIn("key(r) == *k", logs)
        self.assertNotIn("key(o) != key(r)", logs)
        self.assertEqual(logs.split("fn record(", 1)[1].count("r.gate()"), 1)
        studio = (PAGES.parent / "studio/updates.rs").read_text()
        acquire = studio.split("pub fn acquire(", 1)[1].split("pub fn go(", 1)[0]
        self.assertEqual(acquire.count("self.want()"), 1)
        self.assertIn("want.held.retain", acquire)
