"""AET-241. Studio snapshots, paused empty states and administrative identities."""
import unittest

from .selecao import ROOT, function, pilot
from .record_filter import method

STUDIO = ROOT / "interfaces/studio/src"


def section(text, start, stop):
    i = text.index(start)
    return text[i:text.index(stop, i)]


class StudioScope(unittest.TestCase):
    def test_scope_switch(self):
        collect = (STUDIO / "collect/feeds.rs").read_text() + (STUDIO / "collect/mod.rs").read_text()
        studio = (STUDIO / "studio/updates.rs").read_text()
        scope = section(collect, "#[derive(Clone, Debug, PartialEq, Default)]\npub enum Scope", "impl Scope")
        block = studio.split("async fn pump(", 1)[1].split("this.update(cx, |this, cx| {", 1)[1]
        publish = block.split("// Sessions precede Focus", 1)[0]
        acquire = method(studio, "acquire").split("self.feeding = false;")[0] + "}"
        pilot(r'''
use std::{path::PathBuf, collections::{HashMap,HashSet}, sync::Arc};
''' + scope + r'''
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum Feed { Logs, Usage, Focus, Art, Build, Commits, Issues, Releases, Builds }
#[derive(Clone,Copy,PartialEq)]
enum Page { Logs, Other }
struct Want {scope:Scope,turn:u64,held:HashSet<Feed>}
impl Want {fn feeds(&self)->Vec<Feed>{vec![Feed::Logs]}}
#[derive(Default)]
struct Data {
    logs:Arc<Vec<usize>>,log_scope:Option<Scope>,loaded:HashMap<Feed,u64>,seen:HashSet<Feed>,
    usage:Vec<()>,focus:Arc<()>,art:Arc<()>,
}
impl Data {
''' + method(collect, "release") + r'''
}
#[derive(Default)]
struct View {scope:Scope,paused:Option<Arc<Vec<usize>>>,record:Option<usize>}
struct Studio {
    data:Data,turn:u64,view:View,page:Page,shown_logs:Option<Arc<Vec<usize>>>,
    tail:usize,pump:Option<()>,updated:u64,
}
type Context<T> = std::marker::PhantomData<T>;
fn now()->u64{1}
impl Studio {
    fn want(&self)->Want{Want{scope:self.view.scope.clone(),turn:self.turn,held:HashSet::new()}}
''' + acquire + r'''
}
fn publish(this:&mut Studio,want:Want,value:usize){
    let feed=Feed::Logs;
    let change=Some(move|data:&mut Data|data.logs=Arc::new(vec![value]));
''' + publish + r'''
    }
}
fn main(){
    let mut s=Studio{data:Data::default(),turn:0,view:View::default(),page:Page::Logs,
        shown_logs:None,tail:0,pump:None,updated:0};
    let cx=&mut std::marker::PhantomData;
    let exact=|path:&str|Scope::Exact{id:"same".into(),path:path.into()};
    s.view.scope=exact("one");
    s.acquire(cx);
    let first=s.want();
    publish(&mut s,first,1);
    s.shown_logs=Some(s.data.logs.clone());
    s.view.record=Some(1);
    s.view.paused=Some(s.data.logs.clone());
    s.tail=1;
    s.acquire(cx);
    assert!(s.view.paused.is_some() && s.view.record.is_some());
    assert!(s.data.seen.contains(&Feed::Logs));
    let stale=s.want();
    let export=s.data.logs.clone();
    s.view.scope=exact("two");
    s.acquire(cx);
    assert!(s.data.logs.is_empty(),"old rows survived the scope change");
    assert!(!s.data.seen.contains(&Feed::Logs));
    assert!(!s.data.loaded.contains_key(&Feed::Logs));
    assert!(s.shown_logs.is_none() && s.view.paused.is_none() && s.view.record.is_none());
    assert_eq!(s.tail,0);
    let next=s.want();
    publish(&mut s,next,2);
    publish(&mut s,stale,9);
    assert_eq!(s.data.logs.as_slice(),[2]);
    assert_eq!(export.as_slice(),[1]);
    for scope in [Scope::Batch("batch".into()),Scope::Any] {
        s.view.scope=scope;
        s.acquire(cx);
        assert!(s.data.logs.is_empty());
        let next=s.want();
        publish(&mut s,next,3);
    }
}
''')

    def test_frozen_empty(self):
        logs = (STUDIO / "pages/logs.rs").read_text()
        reason = section(logs, "let (title, text) = if", "empty(title, text)")
        pilot(r'''
struct Data { logs: Vec<()> }
struct Studio { data:Data }
struct LogsCache { base:Vec<()> }
impl Studio {
    fn reason(&self,list:&LogsCache)->&'static str {
''' + reason + r'''
        assert!(!text.is_empty());
        title
    }
}
fn main(){
    let list=|n|LogsCache{base:vec![();n]};
    for live in [0,1] {
        let s=Studio{data:Data{logs:vec![();live]}};
        assert_eq!(s.reason(&list(0)),"No record yet");
        assert_eq!(s.reason(&list(1)),"No record matches");
    }
}
''')

    def test_task_identity(self):
        admin = (ROOT / "interfaces/admin/src/records.rs").read_text()
        studio = (STUDIO / "studio/mod.rs").read_text()
        logs = (STUDIO / "pages/logs.rs").read_text()
        getter = method(admin, "task_agent") if "fn task_agent(" in admin else ""
        model = section(admin, "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]", "impl Record {")
        cache = section(studio, "pub struct LogsCache", "\npub struct Studio")
        cache += section(logs, "impl LogsCache", "\nimpl Studio {")
        pilot(r'''
use std::{path::PathBuf,sync::Arc};
mod journal {pub const TASKS:&str="tasks.jsonl";}
mod format {pub fn time(_:u64)->String{String::new()}}
struct Presence {task:String,agent:String,stage:String,message:String,at:u64}
''' + model + "\nimpl Record {\n" + getter + "\n}\n" +
              function(admin.replace("pub fn administrative", "fn administrative"), "administrative") + "\n" +
              cache + function(logs, "key") + "\n" + function(logs, "selected") + r'''
fn rows(data:&[Presence])->LogsCache {
    LogsCache{base:Arc::new(administrative(data)),filter:(None,0,String::new()),positions:None}
}
fn p(task:&str,agent:&str,message:&str,at:u64)->Presence{
    Presence{task:task.into(),agent:agent.into(),message:message.into(),at,stage:String::new()}
}
fn main() {
    let list=rows(&[p("A","a","b · c",7),p("A","a · b","c",7),p("B","a · b","c",7)]);
    assert_eq!(list.base[0].text,list.base[1].text);
    for i in 0..3 {
        assert_eq!(list.position(Some(&key(&list.base[i]))),Some(i));
        assert_eq!(list.base[i].number,0);
    }
    let chosen=key(&list.base[1]);
    let new=rows(&[p("B","a · b","c",7),p("A","a","unchanged",7),p("A","a · b","new",8)]);
    assert_eq!(new.position(Some(&chosen)),Some(2));
    let gone=rows(&[p("A","a","b · c",7)]);
    assert_eq!(gone.position(Some(&chosen)),None);
}
''')
