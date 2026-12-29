"""R165-FILTER. Real filtering and navigation with inert GPUI endpoints."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


def method(source, name):
    start = source.index(f"fn {name}(")
    return source[start:source.index("\n    }", start) + 6]


def run(case):
    studio = ROOT / "interfaces/studio/src"
    main = (studio / "studio/mod.rs").read_text() + (studio / "studio/updates.rs").read_text()
    page = (studio / "pages/logs.rs").read_text()
    record = (ROOT / "interfaces/admin/src/records.rs").read_text()
    # In Red the cache is a tuple. Both representations run the same calls.
    start = main.index("pub type LogsCache") if "pub type LogsCache" in main else main.index("pub struct LogsCache")
    cache = main[start:main.index("\npub struct Studio", start)]
    if "impl LogsCache" in page:
        start = page.index("impl LogsCache")
        cache += page[start:page.index("\n}", start) + 2]
    field = next(line for line in main.splitlines() if "pub shown_logs:" in line)
    # Run the page-eviction prefix, stopping before the collector task.
    acquire = method(main, "acquire").split("self.pump = None;")[0] + "let _ = cx; }"
    pilot(FRESH_COUNTER + r'''
use std::{marker::PhantomData, path::PathBuf, sync::Arc, cell::Cell};
static CLONES: AtomicUsize = AtomicUsize::new(0);
struct Observe;
impl Clone for Observe {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1,Relaxed);
        Observe
    }
}
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Source { Runtime, Application }
impl Source {
    fn name(&self) -> &'static str {
        match self { Self::Runtime=>"runtime", Self::Application=>"app" }
    }
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Severity { Info, Pass, Warn, Fail }
impl Severity {
''' + method(record, "rank") + method(record.split("impl Severity {", 1)[1], "name") + r'''
}
#[derive(Clone)]
pub struct Record {
    source:Source, severity:Severity, scope:String, text:String, tag:String, app:String,
    file:PathBuf, number:usize, at:u64, time:String, observe:Observe,
}
impl Record {
    fn task_agent(&self)->Option<&str>{None}
''' + method(record, "matches") + method(record, "line") + r'''
}
fn row(n:usize, text:&str)->Record {
    Record { source:if n%2==0 {Source::Runtime} else {Source::Application},
             severity:match n%4 { 0=>Severity::Info, 1=>Severity::Pass, 2=>Severity::Warn, _=>Severity::Fail },
             scope:"power.health.notifications".into(), text:text.into(), tag:"qgk.snapshot".into(),
             app:"sample".into(), file:"activation.jsonl".into(), number:n, at:17,
             time:"+0ms".into(), observe:Observe }
}
''' + cache + "\n" + function(page, "key") + "\n" + function(page, "selected") + r'''
#[derive(Default)]
struct View {
    source:Option<Source>, severity:u8, paused:Option<Arc<Vec<Record>>>,
    record:Option<RecordKey>,
}
#[derive(Default)]
struct Input(String);
impl Input {
    fn read(&self,_:&Context<Studio>)->&Self { self }
    fn text(&self)->&str { &self.0 }
}
#[derive(Default)] struct Inputs { logs:Input }
#[derive(Default)] struct Data { logs:Arc<Vec<Record>>, loaded:std::collections::HashMap<u8,()> }
struct Want { held:Vec<u8> }
impl Data { fn release(&mut self,_:&Want) {self.logs=Arc::default();} }
#[derive(PartialEq,Default)] enum Page { #[default] Logs, Other }
enum ScrollStrategy { Center }
#[derive(Default)] struct Scroll(Cell<usize>);
impl Scroll { fn scroll_to_item(&self,i:usize,_:ScrollStrategy){self.0.set(i)} }
struct Context<T>(PhantomData<T>);
#[derive(Default)] struct Studio {
    inputs:Inputs, view:View, data:Data, lines:Scroll, page:Page, turn:u64,
''' + field + r'''
}
impl Studio {
    fn want(&self)->Want { Want {held:vec![]} }
''' + method(page, "lines") + method(page, "move_record") + acquire + r'''
}
fn main() {
    let mut s=Studio::default();
    let cx=&mut Context(PhantomData);
''' + case + "\n}")


class Filter(unittest.TestCase):
    def test_filtered_indices(self):
        run(r'''
    s.data.logs=Arc::new((0..6000).map(|n| row(n, if n==2 {"AÇÃO"} else {"other"})).collect());
    FRESH.store(0, Relaxed);
    let all=s.lines(cx);
    let fresh=FRESH.load(Relaxed);
    let copies=CLONES.load(Relaxed);
    assert_eq!(all.len(),6000);
    assert!(all.get(6000).is_none());
    assert!(Arc::ptr_eq(&all,&s.lines(cx)));
    s.view.source=Some(Source::Runtime);
    s.view.severity=1;
    let warnings=s.lines(cx);
    assert!(!Arc::ptr_eq(&all,&warnings));
    assert_eq!(warnings.len(),1500);
    assert_eq!(warnings.get(0).unwrap().number,2);
    assert_eq!(warnings.get(1499).unwrap().number,5998);
    s.inputs.logs.0="Ação".into();
    let found=s.lines(cx);
    assert_eq!(found.len(),1);
    assert_eq!(found.get(0).unwrap().text,"AÇÃO");
    s.inputs.logs.0="ação".into();
    assert!(Arc::ptr_eq(&found,&s.lines(cx)));
    s.inputs.logs.0="QGK.SNAPSHOT".into();
    assert_eq!(s.lines(cx).len(),1500);
    s.inputs.logs.0="absent".into();
    assert!(s.lines(cx).is_empty());
    println!("neutral fresh={fresh} clones={copies} all clones={}", CLONES.load(Relaxed));
    assert_eq!(CLONES.load(Relaxed),0);
    assert_eq!(fresh,1,"neutral cache only, no vector of positions");
    assert!(std::ptr::eq(found.get(0).unwrap(),&s.data.logs[2]));
''')

    def test_paused_selection(self):
        run(r'''
    let mut other_file=row(2,"other file");
    other_file.file="health.stdout".into();
    let mut other_time=row(2,"other time");
    other_time.at=18;
    s.data.logs=Arc::new(vec![row(1,"filtered"),other_file,other_time,row(2,"selected"),row(6,"last")]);
    s.view.source=Some(Source::Runtime);
    s.view.record=Some(key(&s.data.logs[3]));
    let shown=s.lines(cx);
    s.move_record(1,cx);
    assert_eq!(s.lines.0.get(),3);
    assert!(selected(&s.data.logs[4],s.view.record.as_ref().unwrap()));
    s.move_record(-80,cx);
    assert_eq!(s.lines.0.get(),0);
    s.view.paused=Some(s.data.logs.clone());
    s.data.logs=Arc::new(vec![row(2,"refreshed")]);
    assert!(Arc::ptr_eq(&shown,&s.lines(cx)));
    drop(shown);
    s.inputs.logs.0="SELECTED".into();
    let frozen=s.lines(cx);
    assert_eq!(frozen.len(),1);
    s.view.paused=None;
    let live=s.lines(cx);
    assert!(!Arc::ptr_eq(&frozen,&live));
    assert!(live.is_empty());
    // The render has ended. Only the frozen export is still a client.
    drop(live);
    let old=s.view.record.clone();
    s.move_record(1,cx);
    assert_eq!(s.view.record,old);
    let export:String=frozen.iter().map(|r|r.line()+"\n").collect();
    assert_eq!(export,"+0ms WARN runtime power.health.notifications selected\n");
    s.inputs.logs.0.clear();
    s.move_record(1,cx);
    assert_eq!(s.lines.0.get(),0);
    assert!(selected(&s.data.logs[0],s.view.record.as_ref().unwrap()));
    let before=s.lines(cx);
    s.data.logs=Arc::new(vec![row(2,"same key, new data")]);
    let after=s.lines(cx);
    assert!(!Arc::ptr_eq(&before,&after));
    assert_eq!(before.get(0).unwrap().text,"refreshed");
    assert_eq!(after.get(0).unwrap().text,"same key, new data");
    drop((before,after));
    let lease=Arc::downgrade(&s.data.logs);
    s.page=Page::Other;
    s.acquire(cx);
    println!("retained after leaving Logs={}",lease.strong_count());
    assert!(lease.upgrade().is_none());
    assert_eq!(frozen.get(0).unwrap().text,"selected");
''')
