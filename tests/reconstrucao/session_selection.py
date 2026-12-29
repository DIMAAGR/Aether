"""AET-241. Exercise the exact Inspector target independently of GPUI."""
import unittest

from .selecao import ROOT, pilot


STUDIO = ROOT / "interfaces/studio/src"


def query(case):
    src = (STUDIO / "collect/session.rs").read_text()
    selector = src[src.index("pub fn default<'a>"):src.index("impl Collector {")]
    selector = selector.replace("pub(super) fn id(", "fn id(")
    if "enum SessionChoice" in selector:
        adapter = r"""
type Target = SessionChoice;
fn query(id:&str)->Target {Target::Query(id.into())}
fn choose(id:&str,path:&str)->Target {Target::Exact{id:id.into(),path:path.into()}}
fn pin(target:&mut Target,all:&[Session]){target.pin(all)}
fn show<'a>(all:&'a [Session],target:Option<&Target>)->Option<&'a str>{
    inspector(all,target).map(|s| s.path.to_str().unwrap())
}
"""
    else:
        adapter = r"""
type Target = String;
fn query(id:&str)->Target{id.into()}
fn choose(id:&str,_:&str)->Target{id.into()}
fn pin(_:&mut Target,_:&[Session]){}
fn show<'a>(all:&'a [Session],target:Option<&Target>)->Option<&'a str>{
    default(all,target.map(String::as_str)).map(|s|s.path.to_str().unwrap())
}
"""
    pilot(r"""
use std::path::{Path,PathBuf};
pub struct Session { id:String,path:PathBuf,package:String,live:bool }
impl Session { fn is_live(&self)->bool{self.live} }
fn item(id:&str,path:&str,live:bool)->Session{
    Session{id:id.into(),path:path.into(),package:"app".into(),live}
}
""" + selector + adapter + r"""
fn main(){
    let all=[item("abcd","one",true),item("abc","two",false),item("abzz","three",false)];
""" + case + "\n}")


class SessionSelection(unittest.TestCase):
    def test_prefix(self):
        query(r"""
    assert_eq!(show(&all,None),Some("one"));
    assert_eq!(show(&[],None),None);
    for (id,expected) in [("abc",Some("two")),("abz",Some("three")),("ab",None),
                          ("gone",None),("",None)] {
        let mut target=query(id);
        pin(&mut target,&all);
        assert_eq!(show(&all,Some(&target)),expected);
    }
    let duplicates=[item("same","first",false),item("same","second",true)];
    let mut target=query("same");
    pin(&mut target,&duplicates);
    assert_eq!(show(&duplicates,Some(&target)),None);
    pin(&mut target,&duplicates[1..]);
    assert_eq!(show(&duplicates[1..],Some(&target)),None);
    assert_eq!(default(&all,Some("gone")).unwrap().id,"abcd");
""")

    def test_removed(self):
        query(r"""
    let mut target=query("abz");
    pin(&mut target,&[]);
    assert_eq!(show(&[],Some(&target)),None);
    pin(&mut target,&all);
    assert_eq!(show(&all,Some(&target)),Some("three"));
    let next=[item("abzy","other",true),item("abzz","batch",false)];
    pin(&mut target,&next);
    assert_eq!(show(&next,Some(&target)),None);
    let latest=[item("abzz","batch",true),item("abzz","three",false)];
    assert_eq!(show(&latest,Some(&target)),Some("three"));
    for (id,path) in [("abzz","batch"),("abzz","three")] {
        let row=choose(id,path);
        assert_eq!(show(&latest,Some(&row)),Some(path));
    }
    let paused=choose("abc","two");
    assert_eq!(show(&all[..1],Some(&paused)),None);
    assert_eq!(show(&[item("abc","elsewhere",true)],Some(&paused)),None);
    assert_eq!(show(&[item("other","two",true)],Some(&paused)),None);
""")

    def test_navigation(self):
        collect = (STUDIO / "collect/session.rs").read_text()
        studio = (STUDIO / "studio/updates.rs").read_text()
        pages = STUDIO / "pages"
        qgk = (pages / "qgk.rs").read_text()
        logs = (pages / "logs.rs").read_text()
        runtime = (pages / "runtime.rs").read_text()
        services = (pages / "services.rs").read_text()
        self.assertIn("collect::inspector(", qgk)
        self.assertNotIn("collect::default(", qgk)
        self.assertIn("Session unavailable", qgk)
        self.assertIn("this.view.gate_session = None", qgk)
        self.assertIn("Scope::Session(s.id.clone()).at(&s.path)", qgk)
        self.assertIn("r.file.parent()", logs)
        self.assertIn("SessionChoice::Exact", logs)
        self.assertIn("SessionChoice::from_session(s)", runtime)
        self.assertIn("target.pin(&this.data.sessions)", studio)
        self.assertIn("want.session = Some(target.clone())", studio)
        focus = collect.split("fn focus(", 1)[1].split("fn run(", 1)[0]
        self.assertIn("self.focus_session(want)", focus)
        focus += collect.split("fn focus_session(", 1)[1].split("\n    }", 1)[0]
        self.assertIn("inspector(", focus)
        self.assertIn("self.focus.1.path == s.path", focus)
        self.assertIn("focus.path != s.path", services)
        reader = (STUDIO / "collect/mod.rs").read_text()
        scope = reader.split("fn logs(", 1)[1].split("pub fn watched(", 1)[0]
        scope += collect.split("fn log_sources", 1)[1].split("fn focus_session(", 1)[0]
        self.assertIn("Scope::Exact", scope)
        self.assertIn("s.path == *path", scope)

    def test_render_route(self):
        from .inspector_cost import run
        run(r"""
    st.view.gate_session=Some("older".into());
    st.view.gates=0;
    assert_eq!(st.render(false,&mut ()), Output::Map("older".into(),String::new()));
    Arc::get_mut(&mut st.data.sessions).unwrap().remove(0);
    for mode in 0..=3 {
        st.view.gates=mode;
        assert_eq!(st.render(false,&mut ()),Output::Empty);
    }
    check(0);
    st.view.gate_session=None;
    st.view.gates=0;
    assert_eq!(st.render(true,&mut ()), Output::Map("active".into(),String::new()));
    check(0);
""")
