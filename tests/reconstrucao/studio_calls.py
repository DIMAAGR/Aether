"""Studio call boundaries with inert actions and private rustc pilots."""
from .selecao import ROOT, pilot
import unittest

STUDIO = ROOT / "interfaces/studio/src"
UI = (STUDIO / "studio/mod.rs").read_text()
OVERLAY = (STUDIO / "overlay.rs").read_text()


def between(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at)]


SHARED = r'''
use std::sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}};
static COPIES:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
struct Session{id:String,package:String,live:bool}
impl Session {fn is_live(&self)->bool {self.live}}
impl Clone for Session{
 fn clone(&self)->Self{COPIES.fetch_add(1,Relaxed);
 Self{id:self.id.clone(),package:self.package.clone(),live:self.live}}
}
struct Data{sessions:Arc<Vec<Session>>}
impl Data{fn live(&self)->impl Iterator<Item=&Session>{self.sessions.iter().filter(|s|s.live)}}
struct View{session:Option<String>,startup:Option<String>}
struct Studio{view:View,data:Data}
mod collect{
 use super::*;
''' + between((STUDIO / "collect/session.rs").read_text(), "pub fn default<'a>", "\n}").replace(
    "let live = ||", "LOOKUPS.fetch_add(1,Relaxed); let live = ||") + r'''
}
}
impl Studio{
 fn new(n:usize)->Self{
  Self{view:View{session:None,startup:None},data:Data{sessions:Arc::new((0..n)
    .map(|i|Session{id:format!("{i:02}"),package:if i==0{"".into()}else{"app".into()},live:i%4==0})
    .collect())}}
 }
 fn default_session(&self,chosen:&Option<String>)->Option<&Session>{
  collect::default(&self.data.sessions,chosen.as_deref())
 }
'''


class StudioCalls(unittest.TestCase):
    def test_index_checkout(self):
        src = between((STUDIO / "studio/navigation.rs").read_text(), "fn index(", "pub(super) fn find(")
        prepare = between(src, "fn index(", "cx.spawn(")
        publish = src.split("let _ = this.update(cx, |this, cx| {", 1)[1].split("\n            });", 1)[0]
        pilot(r'''
use std::sync::{Arc, Mutex, Weak};
#[derive(Default)]struct Board{tasks:Vec<u8>}
#[derive(Default)]struct Data{board:Arc<Board>,docs:Arc<Vec<u8>>,apps:Arc<Vec<u8>>}
#[derive(Default)]struct Studio{root:Option<&'static str>,collector:Arc<Mutex<()>>,data:Data}
type Delivery<T>=Box<dyn FnOnce(&mut T,&mut Context<T>,Board,Vec<u8>,Vec<u8>)>;
struct Context<T>{pending:Option<Delivery<T>>,notices:usize}
impl<T> Context<T>{fn notify(&mut self){self.notices+=1}}
impl Studio{
 fn checkout(&mut self,name:&'static str){
  self.root=Some(name);self.collector=Arc::default();self.data=Data::default();
 }
 fn snapshot(&self)->[u8;3]{
  [&self.data.board.tasks,&*self.data.docs,&*self.data.apps].map(|v|v.first().copied().unwrap_or(0))
 }
''' + prepare + r'''
 cx.pending=Some(Box::new(move |this,cx,board,docs,apps|{
''' + publish + r'''
 }));
 }
}
fn complete(f:Delivery<Studio>,s:&mut Studio,cx:&mut Context<Studio>,n:u8){
 f(s,cx,Board{tasks:vec![n]},vec![n+1],vec![n+2]);
}
fn main(){
 let mut s=Studio::default();let mut cx=Context{pending:None,notices:0};
 s.index(&mut cx);assert!(cx.pending.is_none());
 s.checkout("A");s.index(&mut cx);
 complete(cx.pending.take().unwrap(),&mut s,&mut cx,1);
 assert_eq!(s.snapshot(),[1,2,3]);assert_eq!(cx.notices,1);
 s.index(&mut cx);assert!(cx.pending.is_none());
 for mask in 0..8{
  s.checkout("A");s.index(&mut cx);
  if mask&1!=0{s.data.board=Arc::new(Board{tasks:vec![41]})}
  if mask&2!=0{s.data.docs=Arc::new(vec![42])}
  if mask&4!=0{s.data.apps=Arc::new(vec![43])}
  complete(cx.pending.take().unwrap(),&mut s,&mut cx,1);
  assert_eq!(s.snapshot(),[1,2,3].map(|n|if mask&(1<<(n-1))!=0{n+40}else{n}));
 }
 for roundtrip in [true,false]{
  cx.notices=0;
  s.checkout("A");let old_source=Arc::downgrade(&s.collector);
  s.index(&mut cx);let old=cx.pending.take().unwrap();
  s.checkout("B");if roundtrip{s.checkout("A")}
  assert!(old_source.upgrade().is_none(),"old collector kept alive");
  s.index(&mut cx);let current=cx.pending.take().unwrap();
  s.data.docs=Arc::new(vec![42]);
  complete(old,&mut s,&mut cx,10);
  assert_eq!(s.snapshot(),[0,42,0],"stale checkout data published");
  assert_eq!(cx.notices,0);
  complete(current,&mut s,&mut cx,20);
  assert_eq!(s.snapshot(),[20,42,22]);assert_eq!(cx.notices,1);
 }
}
''')

    def test_inspection(self):
        source = between(UI, "pub fn inspect(", "pub fn install(")
        # Keep the request preparation, capture and completion guard verbatim.
        field = between(OVERLAY, "Inspect(", "\n")
        prep = source[source.index("{")+1:source.index("cx.notify();")]
        capture = between(source, "let target =", "let result =")
        guard = between(source, "if let Some(Overlay::Inspect", "\n            });")
        pilot(r'''
use std::{path::PathBuf,sync::Arc};
type Inspection=usize;
enum Overlay{''' + field + r''' Palette}
struct Studio{overlay:Option<Overlay>}
struct Context(usize);
impl Context{fn notify(&mut self){self.0+=1}}
impl Studio{
 fn request(&mut self,path:PathBuf)->impl FnOnce(&mut Self,&mut Context,Result<usize,String>)+use<>{
''' + prep + capture + r'''
 let _: &std::path::Path=&target;
 move |this,cx,result|{
''' + guard + r'''
 }
 }
 fn check(&self,want:Option<Result<usize,String>>){
  let Some(Overlay::Inspect(path,slot))=&self.overlay else{panic!()};
  let _: &std::path::Path=path;
  assert_eq!(*slot,want);
 }
}
fn main(){
 let mut s=Studio{overlay:None};let mut cx=Context(0);
 let a=s.request("A".into());s.overlay=None;a(&mut s,&mut cx,Ok(1));assert!(s.overlay.is_none());
 let a=s.request("A".into());let b=s.request("B".into());a(&mut s,&mut cx,Ok(2));s.check(None);
 s.overlay=Some(Overlay::Palette);b(&mut s,&mut cx,Ok(3));assert!(matches!(s.overlay,Some(Overlay::Palette)));
 for same in [false,true]{
  let old=s.request("A".into());
  let new=s.request("A".into());
  if same{
   old(&mut s,&mut cx,Err("late".into()));s.check(None);
   new(&mut s,&mut cx,Ok(4));s.check(Some(Ok(4)));
  }else{
   new(&mut s,&mut cx,Err("latest".into()));old(&mut s,&mut cx,Ok(5));s.check(Some(Err("latest".into())));
  }
 }
 assert_eq!(cx.0,2);
}
''')

    def test_runtime(self):
        src = (STUDIO / "pages/runtime.rs").read_text()
        live = between(src, "let d = &self.data;", "let usage =")
        current = between(src, "let Some(current)", " else {")
        ended = between(src, "let ended", "let main = col()")
        pilot(SHARED + r'''
 fn project(&mut self)->(Vec<String>,String,Vec<String>){
''' + live + current + r''' else{return Default::default()};
''' + ended + r'''
 (live.iter().map(|s|s.id.clone()).collect(),current.id.clone(),
    ended.into_iter().map(|s|s.id.clone()).collect())
 }
}
fn main(){
 assert_eq!(Studio::new(0).project(),Default::default());
 let mut s=Studio::new(32);let (live,selected,ended)=s.project();
 assert_eq!(live,["00","04","08","12","16","20","24","28"]);assert_eq!(selected,"04");
 assert_eq!(ended,["01","02","03","05","06","07","09","10","11","13","14","15","17","18"]);
 s.view.session=Some("23".into());assert_eq!(s.project().1,"23");
 assert_eq!(COPIES.load(Relaxed),0);
}
''')

    def test_performance(self):
        src = (STUDIO / "pages/performance/mod.rs").read_text()
        select = src[src.index("}));", src.index("this.view.perf = i;")) + 4:]
        select = select[:select.index("col()\n")]
        pilot(SHARED + r'''
 fn summary(&self,_:())->String{"summary".into()}
 fn startup(&mut self,s:&Session,_:bool,_:())->String{format!("start {}",s.id)}
 fn compare(&mut self,s:&Session,_:())->String{format!("compare {}",s.id)}
 fn resource(&mut self,n:usize,s:&Session,_:bool,_:())->String{format!("resource {n} {}",s.id)}
 fn project(&mut self,tab:usize)->String{
  let cx=();let narrow=true;
''' + select + r'''
 page
 }
}
fn empty(_: &str,_:&str)->Stub{Stub}
struct Stub;
impl Stub{fn into_any_element(self)->String{"empty".into()}}
fn main(){
 let mut s=Studio::new(12);
 assert_eq!(s.project(0),"summary");
 let read=LOOKUPS.load(Relaxed);
 assert_eq!(Studio::new(0).project(5),"empty");
 assert_eq!(s.project(1),"start 04");
 s.view.startup=Some("0".into());
 assert_eq!(s.project(8),"compare 00");
 s.view.startup=Some("07".into());
 for t in 2..8{assert_eq!(s.project(t),format!("resource {t} 07"))}
 assert_eq!(read,0);assert_eq!(COPIES.load(Relaxed),0);
 assert_eq!(Arc::strong_count(&s.data.sessions),1);
}
''')

    def test_announce(self):
        src = between((STUDIO / "studio/updates.rs").read_text(), "fn announce(", "\n    }") + "\n    }"
        pilot(r'''
use std::sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}};
static EXTRA:AtomicUsize=AtomicUsize::new(0);
struct HashSet<T>(std::collections::HashSet<T>);
impl Clone for HashSet<String>{
 fn clone(&self)->Self{EXTRA.fetch_add(1,Relaxed);Self(self.0.clone())}
}
impl FromIterator<String> for HashSet<String>{
 fn from_iter<I:IntoIterator<Item=String>>(items:I)->Self{Self(items.into_iter().collect())}
}
impl std::ops::Deref for HashSet<String>{
 type Target=std::collections::HashSet<String>;fn deref(&self)->&Self::Target{&self.0}
}
impl std::ops::DerefMut for HashSet<String>{fn deref_mut(&mut self)->&mut Self::Target{&mut self.0}}
#[derive(Debug,PartialEq)]enum Severity{Warn,Info,Fail,Pass}
enum State{Interrupted,Other}
struct Session{id:String,state:State,duration:f64,alive:bool}
impl Session{fn app(&self)->&str{&self.id}fn short(&self)->&str{&self.id}}
mod format{pub fn seconds(_:f64)->String{"1".into()}}
mod aether_admin{pub mod history{pub fn short(x:&str)->&str{x}}}
struct Batch{name:String,exit:Option<i32>}
impl Batch{fn count(&self,status:&str)->usize{usize::from(status=="FAILED"&&self.exit==Some(1))}}
struct Data{sessions:Vec<Session>,batch:Arc<Batch>}
impl Data{
 fn live(&self)->impl Iterator<Item=&Session>{self.sessions.iter().filter(|s|s.alive)}
 fn session(&self,id:&str)->Option<&Session>{self.sessions.iter().find(|s|s.id==id)}
}
struct Prefs{notify_sessions:bool,notify_tests:bool}
struct Context<T>(std::marker::PhantomData<T>);
struct Studio{known:Option<(HashSet<String>,Option<(String,bool)>)>,data:Data,prefs:Prefs,out:Vec<(Severity,String)>}
impl Studio{
 fn notify(&mut self,tone:Severity,title:String,_:String,_:Option<()>,_:&mut Context<Self>){
  assert!(self.known.is_some());self.out.push((tone,title));
 }
''' + src + r'''
}
fn main(){
 let mut cx=Context(std::marker::PhantomData);
 let data=Data{sessions:(0..3).map(|i|Session{id:i.to_string(),state:if i==0{State::Interrupted}else{State::Other},
 duration:1000.,alive:true}).collect(),batch:Arc::new(Batch{name:"one".into(),exit:None})};
 let mut s=Studio{known:None,data,prefs:Prefs{notify_sessions:true,notify_tests:true},out:Vec::new()};
 s.announce(&mut cx);s.announce(&mut cx);assert!(s.out.is_empty());
 s.data.sessions[0].alive=false;s.data.sessions.pop();
 Arc::get_mut(&mut s.data.batch).unwrap().exit=Some(1);
 s.announce(&mut cx);s.announce(&mut cx);
 assert_eq!(s.out,[(Severity::Warn,"0 was interrupted".into()),(Severity::Fail,"Batch one finished".into())]);
 s.out.clear();s.data.batch=Arc::new(Batch{name:"two".into(),exit:Some(0)});
 s.announce(&mut cx);assert!(s.out.is_empty());
 s.prefs.notify_sessions=false;s.data.sessions[1].alive=false;
 s.announce(&mut cx);s.prefs.notify_sessions=true;s.announce(&mut cx);assert!(s.out.is_empty());
 s.data.sessions[1].alive=true;Arc::get_mut(&mut s.data.batch).unwrap().exit=None;
 s.announce(&mut cx);s.data.sessions[1].alive=false;Arc::get_mut(&mut s.data.batch).unwrap().exit=Some(0);
 s.announce(&mut cx);
 assert_eq!(s.out,[(Severity::Info,"1 closed".into()),(Severity::Pass,"Batch two finished".into())]);
 assert_eq!(EXTRA.load(Relaxed),0,"cloned the live session set");
}
''')

    def test_palette(self):
        src = between(OVERLAY, "fn entries(", "\n    }") + "\n    }"
        pilot(r'''
use std::{rc::Rc,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static EXAMINED:AtomicUsize=AtomicUsize::new(0);
struct Context<T>(std::marker::PhantomData<T>);
type Command=Rc<dyn Fn(&mut Studio,&mut (),&mut Context<Studio>)>;
struct Entry{icon:&'static str,title:String,detail:String,run:Command}
struct Inputs{palette:Text}
struct Text(String);
impl Text{fn read(&self,_:&Context<Studio>)->&Self{self}fn text(&self)->&str{&self.0}}
struct Prefs{developer:bool}
struct App{installation:Option<()>,package:String,name:String}
struct Fault{signature:String,category:String}
impl Fault{fn apps(&self)->Vec<String>{EXAMINED.fetch_add(1,Relaxed);vec![]}}
mod pages{pub mod diagnostics{pub fn title(_: &crate::Fault)->&'static str{"écho"}}}
struct Stage;
impl Stage{fn name(&self)->&'static str{"running"}}
struct Task{id:String,stage:Stage}
impl Task{fn label(&self)->&str{EXAMINED.fetch_add(1,Relaxed);"Écho"}}
struct Case{name:String,component:String}
struct Doc{anchor:String,path:String,title:String,section:&'static str}
struct Board{tasks:Vec<Task>}
struct Batch{cases:Vec<Case>}
struct Data{apps:Vec<App>,faults:Vec<Fault>,board:Board,batch:Batch,docs:Vec<Doc>}
#[derive(Default)]struct View{app:Option<String>,fault:Option<String>,lab:bool,task:Option<String>,case:Option<String>}
#[derive(Clone,Copy)]enum Page{Applications,Benchmarks,Diagnostics,Tasks,Tests,Documentation}
impl Page{fn icon(&self)->&'static str{"a"}fn name(&self)->&'static str{"Apps"}}
struct Studio{inputs:Inputs,view:View,prefs:Prefs,overlay:Option<()>,data:Data}
impl Studio{
 fn pages(&self)->Vec<Page>{vec![Page::Applications]}
 fn go(&mut self,_:Page,_:&mut Context<Self>){}
 fn choose_apk(&mut self,_:&mut Context<Self>){}
 fn refresh(&mut self,_:&mut Context<Self>){}
 fn set_developer(&mut self,_:bool,_:&mut (),_:&mut Context<Self>){}
 fn open_app(&mut self,_:&str,_:&mut Context<Self>){}
 fn plan_launch(&mut self,_:&mut Context<Self>){}
 fn read(&mut self,_:(String,String),_:&mut Context<Self>){}
''' + src + r'''
}
fn main(){
 let mut cx=Context(std::marker::PhantomData);
 let mut s=Studio{inputs:Inputs{palette:Text(" \u{2003}".into())},view:View::default(),overlay:None,
 prefs:Prefs{developer:true},data:Data{
 apps:vec![App{installation:Some(()),name:"KELVIN".into(),package:"app.foo".into()}],
 faults:vec![Fault{signature:"f".into(),category:"écho".into()}],
 board:Board{tasks:(0..200).map(|n|Task{id:n.to_string(),stage:Stage}).collect()},
 batch:Batch{cases:vec![Case{name:"écho".into(),component:"only-test".into()}]},
 docs:vec![Doc{anchor:"a".into(),path:"p".into(),title:"écho".into(),section:"docs"}]}};
 let initial=s.entries(&cx);assert_eq!(initial.len(),6);assert_eq!(initial[4].title,"Open KELVIN");
 s.inputs.palette.0="kelvin\u{2003}foo".into();assert_eq!(s.entries(&cx).len(),2);
 s.inputs.palette.0="only-test".into();let entries=s.entries(&cx);assert_eq!(entries.len(),1);
 (entries[0].run)(&mut s,&mut (),&mut cx);assert_eq!(s.view.case.as_deref(),Some("écho"));
 s.inputs.palette.0="éCHO".into();s.prefs.developer=false;assert!(s.entries(&cx).is_empty());
 s.prefs.developer=true;EXAMINED.store(0,Relaxed);
 let entries=s.entries(&cx);
 assert_eq!(entries.len(),60);assert_eq!(entries[0].icon,"triangle-exclamation");
 (entries[59].run)(&mut s,&mut (),&mut cx);
 assert_eq!(s.view.task.as_deref(),Some("58"));
 assert_eq!(EXAMINED.load(Relaxed),60,"evaluated candidates past the last visible item");
}
''')
