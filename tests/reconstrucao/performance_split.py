"""AET-245. Historical Studio projections without a GUI or user data."""
import unittest

from .selecao import ROOT, pilot

VIEW = ROOT / "interfaces/studio/src/pages/performance"
OLD = VIEW.with_suffix(".rs")


def source(name):
    return (OLD if OLD.exists() else VIEW / name).read_text()


class PerformanceSplit(unittest.TestCase):
    def test_export(self):
        page = source("timeline.rs")
        block = page.split("let shares = timeline::shares(&stages);", 1)[1].split("let name =", 1)[0]
        self.assertEqual(block.count("let mut csv ="), 1)
        block = block.replace("let mut csv =", "CSV.with(|c| c.set(c.get()+1)); let mut csv =")
        # The old eager values need adapters only to simulate pressing a button.
        if OLD.exists():
            block += "let json = || json.clone(); let csv = || csv.clone();"
        pilot(r'''
use std::{cell::Cell, rc::Rc, fmt::Write};
thread_local! { static CSV: Cell<u32> = Cell::new(0); static JSON: Cell<u32> = Cell::new(0); }
#[macro_export] macro_rules! json {
    ({"session": $id:expr, "application": $app:expr, "total_ms": $time:expr, "stages": $rows:expr,}) => {{
        JSON.with(|c| c.set(c.get()+1));
        format!("{}:{}:{}:{}", $id, $app, $time, $rows.len())
    }};
    ({"name": $name:expr, "start_ms": $start:expr, "end_ms": $end:expr, "critical": $flag:expr}) => {
        ($name, $start, $end, $flag)
    };
}
mod serde_json {pub use crate::json;}
struct Stage {name:&'static str,nested:bool,start:f64,end:f64,critical:bool}
struct Session {id:String,package:String}
fn count(j:u32,c:u32){assert_eq!((JSON.with(Cell::get),CSV.with(Cell::get)),(j,c))}
fn main(){
    let mut s=Session{id:"shown".into(),package:"demo".into()};
    let observed=0.;
    let stages=vec![Stage{name:"init",nested:true,start:0.,end:0.,critical:false}];
''' + block + r'''
    s.id.clear(); s.package.clear();
    count(0,0);
    assert_eq!(csv(), "stage,nested,start_ms,end_ms,critical\n\"init\",true,0.000,0.000,false\n");
    count(0,1);
    assert_eq!(json(),"shown:demo:0:1");
    assert_eq!(json(),"shown:demo:0:1");
    count(2,1);
}
''')

    def test_borrow(self):
        body = source("comparison.rs").split("fn compare(", 1)[1]
        selection = body[body.index("let other ="):body.index("let Some(o)")]
        pilot(r'''
use std::cell::Cell;
thread_local! {static COPIES:Cell<usize>=Cell::new(0);}
struct Session{id:&'static str,package:&'static str,regime:u8}
impl Clone for Session {
    fn clone(&self)->Self{COPIES.with(|c| c.set(c.get()+1)); Self{..*self}}
}
struct Data{sessions:Vec<Session>}
impl Data {fn session(&self,id:&str)->Option<&Session>{self.sessions.iter().find(|s|s.id==id)}}
struct View{against:Option<String>}
struct Studio{view:View,data:Data}
impl Studio { fn choose(&self,s:&Session)->Option<&'static str>{
''' + selection + r'''
    other.map(|o|o.id)
}}
fn main(){
    let make=|id,package,regime| Session{id,package,regime};
    let s=make("own","a",1);
    let mut ui=Studio{view:View{against:Some("other".into())},data:Data{sessions:vec![
        make("own","a",1),make("other","b",1),make("fallback","a",2),make("best","a",1)]}};
    assert_eq!(ui.choose(&s),Some("other"));
    ui.view.against=Some("gone".into());
    assert_eq!(ui.choose(&s),Some("best"));
    ui.data.sessions.pop();ui.view.against=None;
    assert_eq!(ui.choose(&s),Some("fallback"));
    ui.data.sessions.pop();
    assert_eq!(ui.choose(&s),None);
    ui.data.sessions.push(make("blank","",1));
    assert_eq!(ui.choose(&make("none","",1)),None);
    assert_eq!(COPIES.with(Cell::get),0);
}
''')

    def test_routes(self):
        self.assertFalse(OLD.exists())
        root, startup, compare = (source(f + ".rs") for f in ("mod", "timeline", "comparison"))
        for name, method, child in (("timeline", "startup", startup), ("comparison", "compare", compare)):
            self.assertIn(f"mod {name};", root)
            self.assertIn(f"self.{method}(", root)
            self.assertIn(f"pub(super) fn {method}(", child)
            self.assertNotIn("frames_of(", child)
            self.assertNotIn(".acquire(", child)
        self.assertEqual(startup.count("timeline::stages("), 1)
        self.assertNotIn(".cloned()", startup)
        self.assertNotIn("series.clone()", startup)
        self.assertIn("gates::tree(x)", compare)
        self.assertIn("(released(o), released(s))", compare)
        self.assertIn('format!("{a}.json"),', startup)
        self.assertIn('format!("{b}.csv"), csv()', startup)
        self.assertIn("json()", startup)
