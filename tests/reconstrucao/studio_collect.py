"""AET-245. Exercise the real decisions in the Studio reader, without GPUI."""
import hashlib
import unittest

from .selecao import ROOT, pilot

SRC = ROOT / "interfaces/studio/src"


def source(unit, child):
    old = SRC / f"{unit}.rs"
    return (old if old.exists() else SRC / unit / f"{child}.rs").read_text()


def between(s, a, b):
    i = s.index(a)
    return s[i:s.index(b, i)]


class StudioCollect(unittest.TestCase):
    def test_history(self):
        src = source("collect", "mod")
        decide = src.split("self.installed = Some((now, Instant::now()));", 1)[1].split("let (apps, listed)", 1)[0]
        pilot(r"""
use std::{sync::Arc,cell::Cell};
thread_local!{static EXTRA:Cell<usize>=Cell::new(0); static READ:Cell<usize>=Cell::new(0);}
struct Batch{name:String}
struct History{batches:Vec<Batch>}
impl Default for History{fn default()->Self{
    EXTRA.with(|n|n.set(n.get()+1)); Self{batches:vec![]}
}}
impl History{fn load(names:&[String])->Self{
    READ.with(|n|n.set(n.get()+1));
    Self{batches:names.iter().map(|n|Batch{name:n.clone()}).collect()}
}}
struct Collector{history:Arc<History>}
impl Collector{fn sync(&mut self,names:Vec<String>){
""" + decide + r"""
}}
fn main(){
    let mut c=Collector{history:Arc::new(History{batches:vec![]})};
    for (name,n) in [(None,1),(Some("a"),2),(Some("a"),2),(Some("b"),3),(None,4)]{
        c.sync(name.into_iter().map(String::from).collect());
        assert_eq!(READ.with(Cell::get),n);
        assert_eq!(c.history.batches.first().map(|b|b.name.as_str()),name);
    }
    assert_eq!(EXTRA.with(Cell::get),0);
}
""")

    def test_feeds(self):
        src = source("studio", "updates")
        plan = between(src, "let mut beat = false;", "let (c, w) =")
        pilot(r"""
use std::cell::Cell;
#[derive(Debug,PartialEq,Eq,Clone,Copy)]enum Feed{Sessions,Focus,Build}
impl Feed{fn beats(self)->bool{self!=Feed::Build}}
struct Want{calls:Cell<usize>,session:usize}
impl Want{fn feeds(&self)->Vec<Feed>{
    self.calls.set(self.calls.get()+1);vec![Feed::Sessions,Feed::Focus,Feed::Build]
}}
fn main(){
    use Feed::*;
    for _ in 0..2 {
        let mut want=Want{calls:Cell::new(0),session:0};
        let mut trace=vec![];
""" + plan + r"""
                if feed==Sessions {want.session+=1;}
                trace.push((feed,want.session));
            }
            if want.session==3 {break;}
            beat=want.session==1;
        }
        assert_eq!(trace,[(Sessions,1),(Focus,1),(Build,1),(Sessions,2),(Focus,2),
                          (Sessions,3),(Focus,3),(Build,3)]);
        assert_eq!(want.calls.get(),1);
    }
}
""")

    def test_turn(self):
        src = source("studio", "updates").split("async fn pump(", 1)[1]
        callbacks = src.split("this.update(cx, |this, cx| {")
        self.assertEqual(len(callbacks), 3)
        self.assertIn("this.turn != want.turn", callbacks[1])
        notify = callbacks[2].split("})?;", 1)[0]
        watched = callbacks[2].split("this.update(cx, |this, _| ", 1)[1].split(")?;", 1)[0]
        pilot(r"""
struct State{turn:u64,data:Data,announced:usize}
struct Data{watched:usize}
struct Cx(usize);
impl Cx{fn notify(&mut self){self.0+=1;}}
impl State{fn announce(&mut self,_:&mut Cx){self.announced+=1;}}
struct Want{turn:u64}
fn deliver(this:&mut State,cx:&mut Cx,want:&Want,count:usize){
    (|| {
""" + notify + r"""
    })();
    (|| {
""" + watched + r"""
    })();
}
fn main(){
    let mut s=State{turn:8,data:Data{watched:12},announced:0};
    let mut cx=Cx(0);
    deliver(&mut s,&mut cx,&Want{turn:7},777);
    assert_eq!((s.announced,cx.0,s.data.watched),(0,0,12));
    deliver(&mut s,&mut cx,&Want{turn:8},23);
    assert_eq!((s.announced,cx.0,s.data.watched),(1,1,23));
}
""")

    def test_routes(self):
        for unit in ("collect", "studio"):
            self.assertFalse((SRC / f"{unit}.rs").exists())
        root = source("collect", "mod")
        frozen = root[root.index("#[cfg(test)]\nmod tests {"):]
        self.assertEqual(hashlib.sha256(frozen.encode()).hexdigest(),
                         "c77645831eda1cfcd6cbff48d450b6baa08750dc36870002d3ab591769164bf3")
        session = source("collect", "session")
        feeds = source("collect", "feeds")
        navigation = source("studio", "navigation")
        updates = source("studio", "updates")
        for child in ("session", "feeds"):
            self.assertIn(f"mod {child};", root)
        for child in ("navigation", "updates"):
            self.assertIn(f"mod {child};", source("studio", "mod"))
        self.assertIn("Graphics | Qgk => &[Usage, Focus]", feeds)
        self.assertIn("Page::Logs => &[Agents, History, Logs]", feeds)
        self.assertIn("inspector(&self.sessions.items, requested)", session)
        self.assertIn("s.id == *id && s.path == *path", session)
        self.assertIn("pub fn logs_of(", navigation)
        self.assertIn("target.pin(&this.data.sessions)", updates)
        self.assertEqual(updates.count("pump(this, cx, collector, want)"), 1)
        self.assertIn("async_channel::bounded::<()>(1)", updates)
        for text in (session, feeds, updates):
            self.assertNotIn("actions::", text)
            self.assertNotIn("launch_profiled", text)
