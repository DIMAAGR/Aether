"""AET-241. Execute the original sort blocks with counted synthetic models."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def block(file, start, end):
    source = (ROOT / "interfaces" / file).read_text()
    first = source.index(start)
    return source[first:source.index(end, first)]


class InterfaceSort(unittest.TestCase):
    def test_settings(self):
        sort = block("settings/src/cli.rs", "apps.sort", "let environments =")
        pilot(FRESH_COUNTER + r'''
struct App { package:String, label:String }
impl App {
    fn name(&self)->&str {
        NAMES.fetch_add(1,Relaxed);
        &self.label
    }
}
static NAMES:AtomicUsize=AtomicUsize::new(0);
fn main() {
    let mut apps:Vec<_>=(0..100).rev().map(|i| App {
        package: format!("p{i:03}"),
        label: ["École", "ÉCOLE", "alpha"][i%3].into()
    }).collect();
    let mut expected:Vec<_>=apps.iter().map(|a|(a.label.to_lowercase(),a.package.clone())).collect();
    expected.sort();
''' + sort + r'''
    let reads=NAMES.load(Relaxed);
    assert_eq!(apps.iter().map(|a|(a.label.to_lowercase(),a.package.clone())).collect::<Vec<_>>(),expected);
    eprintln!("settings name keys={reads}");
    assert!(reads<=apps.len());
}
''')

    def test_columns(self):
        sort = block("studio/src/pages/tasks.rs", "if stage == Stage::Done {", "let total = of.len();")
        pilot(FRESH_COUNTER + r'''
#[derive(Copy,Clone,Eq,Ord,PartialEq,PartialOrd,Debug)]
enum Stage { Next, Later, Done }
struct Task { stage:Stage, id:String }
struct Board { tasks:Vec<String> }
struct Studio { data:Data }
struct Data { board:Board }
impl Board {
    fn current(&self)->Option<&Self>{READS.fetch_add(1,Relaxed);Some(self)}
}
static READS:AtomicUsize=AtomicUsize::new(0);
impl Studio {
    fn column(&self,stage:Stage,of:&mut Vec<&Task>){
''' + sort + r'''
    }
}
fn main(){
    let s=Studio{data:Data{board:Board{tasks:vec!["C".into()]}}};
    let tasks:Vec<_>=["X","C","A","B"].into_iter().enumerate().map(|(i,id)|
        Task{stage:if i==0{Stage::Later}else{Stage::Next},id:id.into()}).collect();
    let mut rows:Vec<_>=tasks.iter().collect();
    s.column(Stage::Next,&mut vec![&tasks[1]]);
    assert_eq!(READS.load(Relaxed),0);
    s.column(Stage::Next,&mut rows);
    let count=READS.load(Relaxed);
    assert_eq!(rows.iter().map(|t|t.id.as_str()).collect::<Vec<_>>(),["C","A","B","X"]);
    FRESH.store(0,Relaxed);
    s.column(Stage::Done,&mut rows);
    let copies=FRESH.load(Relaxed);
    assert_eq!(rows.iter().map(|t|t.id.as_str()).collect::<Vec<_>>(),["X","C","B","A"]);
    eprintln!("board reads={count} done allocations={copies}");
    assert!(count<=1 && copies==0);
}
''')

    def test_applications(self):
        listing = block("studio/src/pages/applications.rs", "let live = |a: &App|", "fn app_key")
        pilot(FRESH_COUNTER + r'''
mod aether_admin { pub mod catalog {
    #[derive(Clone,PartialEq)] pub enum Verdict { NotTested, Tested }
}}
use aether_admin::catalog::Verdict;
#[derive(Clone)]
struct App { package:String,name:String,own:bool,verdict:Verdict,installation:Option<()>,inspected:bool }
struct Session { package:String,started:u64 }
struct Data { apps:Vec<App>,sessions:Vec<Session> }
struct Studio {view:View}
struct View {app_sort:usize,app_tab:usize}
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
impl Data { fn live(&self)->impl Iterator<Item=&Session> { self.sessions.iter() } }
impl App {
    fn last<'a>(&self,s:&'a[Session])->Option<&'a Session>{
        LOOKUPS.fetch_add(1,Relaxed);
        s.iter().find(|s|s.package==self.package)
    }
    fn passed(&self)->usize {LOOKUPS.fetch_add(1,Relaxed);0}
}
impl Studio {
    fn listed(&self,d:&Data,needle:String)->Vec<App>{
''' + listing + r'''
}
fn main(){
    let mut s=Studio{view:View{app_sort:0,app_tab:0}};
    let d=Data{apps:["z","a","b","x",""].into_iter().enumerate().map(|(i,p)|App{
        package:p.into(),name:if i==0 {"École".into()} else {"demo".into()},
        own:i==2,verdict:Verdict::Tested,installation:(i==1).then_some(()),inspected:true
    }).collect(),sessions:vec![Session{package:"b".into(),started:7},Session{package:"".into(),started:10}]};
    let ids=|v:Vec<App>|v.into_iter().map(|a|a.package).collect::<Vec<_>>();
    assert_eq!(ids(s.listed(&d,String::new())),["b","a","z","x",""]);
    let last=LOOKUPS.swap(0,Relaxed);
    s.view.app_sort=2;
    assert_eq!(ids(s.listed(&d,String::new())),["b","z","a","x",""]);
    let passed=LOOKUPS.swap(0,Relaxed);
    s.view.app_sort=1;
    assert_eq!(ids(s.listed(&d,String::new())),["a","b","x","","z"]);
    assert_eq!(ids(s.listed(&d,"école z".into())),["z"]);
    s.view.app_tab=1;
    assert_eq!(ids(s.listed(&d,String::new())),["b"]);
    eprintln!("last={last} passed={passed}");
    assert!(last<=d.apps.len() && passed<=d.apps.len());
}
''')
