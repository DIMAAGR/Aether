"""AET-249. Media SQL boundary and companion ownership, no real shared volume."""
import unittest

from .activity_owners import leaf, unit
from .account_choice import counter, part
from .properties_area import METER
from .selecao import ROOT, function
from .constant_modules import pilot
from .wire_text import HARNESS


ANDROID = ROOT / "src/subsystems/android"
AUTH = ANDROID / "activity/authority"


def media(case, observe=False):
    front = unit("authority/media")
    inv, query, cursor = (leaf("media", name) for name in ("inventory", "query", "cursor"))
    h = function((ANDROID / "binder/bundle/validation.rs").read_text(), "java_hash")
    h = counter(h, "fn java_hash(key: &str) -> i32 {", "HASHES")
    real = (part(front, "use crate::core::constants::android::storage::EMULATED_ROOT", "/// `MediaProvider.sMutableColumns`")
            + inv[:inv.index("/// `ModernMediaScanner")].removeprefix("use super::*;")
            + part(query, "impl Collection {", "impl Selection {")
            + part(inv, "fn downloaded(", "impl Media {")
            + part(cursor, "fn row(", "/// `ContentValues` reduced")
            + "\nimpl Selection {\n" + part(query, "    fn sql", "impl Media {"))
    real = counter(real, "fn declared(column: &str, columns: &[(&str, Kind)]) -> bool {", "CHECKS")
    real += part(front, "fn failed(", "#[cfg(test)]")
    real += part(inv, "impl Media {", "    fn parent(")
    real += part(query, "    fn select(", "\n}") + "\n"
    real += part(inv, "    fn delete(", "    /// The path of a row")
    real += "\nfn parent(&self,_:&Item)->io::Result<File>{self.root.as_ref().unwrap().try_clone()}}\n"
    if observe:
        observed = (AUTH / "media/observed.rs").read_text()
        real += part(observed, "const SYNC_TO_NETWORK", "pub(in super::super) struct Observed")
        diff = part(observed, "fn expand(", "impl Observed")
        marker = "gone.contains_key(&item.id)"
        assert diff.count(marker) == 1
        real += diff.replace(marker, "{ CHECKS.fetch_add(1,Relaxed); " + marker + " }")
    pilot(METER + MODEL + h + "\n" + real.replace("pub(super)", "pub(crate)") + "\nfn main(){\n" + case + "\n}")


MODEL = r"""
use std::{io,fs::File,collections::HashMap,cell::RefCell};
const DB_ILLEGAL_ARGUMENT:i32=2;const DB_SQLITE:i32=9;const EX_SECURITY:i32=-1;
const DB_FILE_NOT_FOUND:i32=1;const EX_ILLEGAL_STATE:i32=-5;
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static HASHES:AtomicUsize=AtomicUsize::new(0);
static SCANS:AtomicUsize=AtomicUsize::new(0);
static EQUAL:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
thread_local!{
    static REMOVED:RefCell<Vec<String>>=RefCell::new(Vec::new());
    static SQL:RefCell<String>=RefCell::new(String::new());
}
#[derive(Debug)]enum Refusal{Exception(i32,String)}
#[derive(Clone,Copy)]enum Kind{Integer,Text}
#[derive(Clone,Debug)]enum Value{Integer(i64),Text(String),Null}
impl PartialEq for Value{
    fn eq(&self,o:&Self)->bool{
        EQUAL.fetch_add(1,Relaxed);
        match (self,o){
            (Self::Integer(a),Self::Integer(b))=>a==b,
            (Self::Text(a),Self::Text(b))=>a==b,(Self::Null,Self::Null)=>true,_=>false
        }
    }
}
type Row=Vec<Value>;
enum Failure{Host(io::Error),Statement(String)}
mod table_query{
    use super::*;
    pub(super) type Answer=(Vec<String>,Vec<Row>);
    pub(super) fn select(cols:&[(&str,Kind)],rows:impl Iterator<Item=Row>,sql:&str,
        args:&[Value])->Result<Answer,Failure>{
        SQL.with(|s|{let mut v=s.borrow_mut();v.clear();v.push_str(sql)});
        if MODE.load(Relaxed)==1{
            assert!(args.is_empty());
            let mut ids=rows.map(|row|{assert_eq!(row.len(),cols.len());vec![row[0].clone()]}).collect::<Vec<_>>();
            ids.push(vec![Value::Integer(2)]);
            return Ok((vec![],ids))
        }
        assert_eq!(rows.count(),0);Ok((vec![],vec![]))
    }
}
fn mime(_:&std::path::Path)->&'static str{"image/png"}
fn entry(id:i64,path:&str,media:Option<i64>)->Item{
    Item{id,parent:5,path:path.into(),size:13,modified:7,added:3,media}
}
fn scan(_:&File)->io::Result<Vec<Item>>{
    let pass=SCANS.fetch_add(1,Relaxed);
    if MODE.load(Relaxed)==0{return Ok(Vec::new())}
    let mut tree=vec![entry(1,"D",None)];
    for i in 2..=32{
        let path=if i==2&&pass==1{"D/new".to_owned()}else{format!("D/{i}")};
        tree.push(entry(i,&path,Some(TYPE_IMAGE)));
    }
    if pass==1{tree.push(entry(41,"D/other",Some(TYPE_IMAGE)))}
    Ok(tree)
}
mod private_files{
    use super::*;
    pub(super) fn remove(_:&File,name:&[u8])->io::Result<()>{
        REMOVED.with(|r|r.borrow_mut().push(String::from_utf8(name.to_vec()).unwrap()));
        if name==b"15"{return Err(io::ErrorKind::NotFound.into());} Ok(())
    }
    pub(super) fn remove_directory(d:&File,name:&[u8])->io::Result<()>{remove(d,name)}
}
fn provider(all:bool)->Media{
    Media{root:Some(File::open(".").unwrap()),access:Access{all,..Access::default()}}
}
"""


class ActivityMedia(unittest.TestCase):
    def test_row(self):
        media(r"""
    let dir=entry(11,"Download/Été",None);
    let (fields,cost)=measured(||row(&dir,3));
    let hashes=HASHES.load(Relaxed);
    assert_eq!(fields.len(),54);
    for i in [6,8,9,10,11,13,14,17]{assert_eq!(fields[i],Value::Null);}
    assert_eq!(fields[5],Value::Text("Été".into()));assert_eq!(fields[7],Value::Text("Download/".into()));
    assert_eq!(fields[12],Value::Integer(0x3001));
    assert!(fields[18..23].iter().all(|v|*v==Value::Integer(0)));
    assert!(fields[23..].iter().all(|v|*v==Value::Null));
    let file=entry(12,"Download/Été/PiC.png",Some(TYPE_IMAGE));
    let r=row(&file,0);
    assert_eq!(r[6],Value::Text("PiC".into()));
    assert_eq!(r[8],Value::Integer(java_hash("/storage/emulated/0/download/été").into()));
    assert_eq!(r[9],Value::Text("Été".into()));assert_eq!(r[16],Value::Integer(1));
    let r=row(&entry(13,".hidden",Some(TYPE_NONE)),0);
    assert_eq!(r[6],Value::Text(".hidden".into()));assert_eq!(r[9],Value::Text("0".into()));
    println!("directory {cost:?} hashes {hashes}");assert_eq!(hashes,0);assert!(cost.0<=5);
""")

    def test_projection(self):
        media(r"""
    let m=provider(true);
    let target=target("content://media/external/images/media").unwrap();
    let sel=Selection{clause:Some("x=?".into()),group:Some("x".into()),having:Some("y".into()),
        order:Some("x DESC".into()),limit:Some("2 OFFSET 1".into()),..Default::default()};
    let expected=COLUMNS.iter().map(|c|c.0).chain(UNKNOWN).chain(Collection::Images.extras().iter().copied())
        .collect::<Vec<_>>().join(", ");
    SQL.with(|s|s.borrow_mut().reserve(4096));
    let (answer,cost)=measured(||m.select(&target,&[],&sel));
    answer.unwrap();let checks=CHECKS.load(Relaxed);
    SQL.with(|s|assert_eq!(*s.borrow(),format!(
        "SELECT {expected} FROM files WHERE (x=?) GROUP BY x HAVING y ORDER BY x DESC LIMIT 2 OFFSET 1")));
    let bad=m.select(&target,&["bad".into()],&sel);
    assert!(matches!(bad,Err(Refusal::Exception(DB_ILLEGAL_ARGUMENT,_))));
    assert_eq!(SCANS.load(Relaxed),1);
    m.select(&target,&["width".into(),"Count(_id)".into()],&Selection::default()).unwrap();
    SQL.with(|s|assert_eq!(*s.borrow(),"SELECT width, Count(_id) FROM files"));
    assert_eq!(CHECKS.load(Relaxed),checks+3);
    let long="A".repeat(4096)+"(";
    let (accepted,calls)=measured(||[
        declared(" Count (_id)",&[]),
        declared("GROUP_Concat(name)",&[]),
        declared("coünt(_id)",&[]),
        declared("count",&[]),
        declared(&long,&[]),
    ]);
    assert_eq!(accepted,[true,true,false,false,false]);
    assert_eq!(calls,(0,0));
    println!("default {cost:?}, checks {checks}");assert_eq!(checks,0);assert!(cost.0<=3);
""")

    def test_delete(self):
        media(r"""
    let uri="content://media/external/file";
    let sel=Selection::default();
    assert!(matches!(provider(false).delete(uri,&sel),Err(Refusal::Exception(EX_SECURITY,_))));
    assert_eq!(SCANS.load(Relaxed),0);
    MODE.store(1,Relaxed);
    let removed=provider(true).delete(uri,&sel).unwrap();
    let count=EQUAL.load(Relaxed);
    assert_eq!(SCANS.load(Relaxed),2);assert_eq!(removed,31);
    let mut expected:Vec<_>=(3..=32).rev().map(|i|i.to_string()).collect();
    expected.extend(["new".to_owned(),"D".to_owned()]);
    REMOVED.with(|r|assert_eq!(*r.borrow(),expected));
    println!("Value comparisons {count}");assert!(count<=33);
""")

    def test_observed(self):
        media(r"""
    let old=[entry(1,"tree",None),entry(2,"Download/song",Some(TYPE_AUDIO))];
    let mut new=[entry(1,"tree",None),entry(2,"Download/song",Some(TYPE_AUDIO))];
    new[0].modified+=1;
    assert!(difference(&old,&new).is_empty());let checks=CHECKS.load(Relaxed);
    new[1].media=Some(TYPE_VIDEO);new[1].path="Movies/song".into();
    let events=difference(&old,&new);
    assert_eq!(events.len(),1);assert_eq!(events[0].0,UPDATE);
    let uris=&events[0].1;assert_eq!(uris.len(),20);
    assert_eq!(uris[0],"content://media/external_primary/audio/media/2");
    assert_eq!(uris[19],"content://media/external/downloads/2");
    let repeated=[entry(7,"A",None),entry(3,"B",None),entry(7,"C",None)];
    let removed=difference(&repeated,&[]);
    assert_eq!(removed[0].0,DELETE);assert_eq!(removed[0].1.len(),6);
    for (i,id) in [7,3,7].iter().enumerate(){
        assert_eq!(removed[0].1[i*2],format!("content://media/external_primary/file/{id}"));
    }
    assert_eq!(difference(&[],&new)[0].0,INSERT);
    println!("membership checks after matching {checks}");assert_eq!(checks,0);
""", observe=True)

    def test_companion(self):
        companions(r"""
    let app=Recorder::default();let mut a=authority(&app);
    let parcel=||Parcel::new(vec![],vec![]);
    a.ensure_process("main").unwrap();assert_eq!(a.awake,1);
    assert!(matches!(a.ensure_process("bad"),Err(Refusal::Exception(EX_SECURITY,_))));
    assert_eq!(SPAWN.load(Relaxed),0);
    a.ensure_process("one").unwrap();
    a.companions.live[0].thread=Some(41);a.companions.live[0].ready=true;
    CHECKS.store(0,Relaxed);
    a.send_in("two",10,parcel()).unwrap();let started=CHECKS.swap(0,Relaxed);
    a.send_in("two",11,parcel()).unwrap();let existing=CHECKS.swap(0,Relaxed);
    assert_eq!(a.companions.live[1].queued.iter().map(|x|x.0).collect::<Vec<_>>(),[10,11]);
    a.companions.live[1].waiting.reserve(4);
    let (held,cost)=measured(||a.provider_for_other("two","demo",81,1));
    assert_eq!(held.unwrap(),None);let provider=CHECKS.swap(0,Relaxed);
    assert!(a.others_wait());
    assert_eq!(a.forget_waiting(81,Some(3)),0);
    let mut reply=Writer::default();
    assert!(a.sibling_provider(42,"demo",77,&mut reply,&mut vec![]).unwrap());
    let sibling=CHECKS.swap(0,Relaxed);
    assert_eq!(a.companions.live[1].waiting.len(),2);
    assert_eq!(SPAWN.load(Relaxed),2);
    a.companion_died(41);
    assert_eq!(a.companions.live[0].bind.process_name,"two");
    a.send_in("two",12,parcel()).unwrap();let shifted=CHECKS.swap(0,Relaxed);
    let c=&mut a.companions.live[0];c.thread=Some(51);c.handles=vec![Some(71)];
    let settled=notify_waiting(&app,c);assert_eq!(settled,[(81,1,Some(71))]);
    assert!(!a.others_wait());assert_eq!(app.sent.borrow()[0].0,77);
    let bytes=app.sent.borrow()[0].2.clone();
    let mut text=Writer::default();text.string("demo");
    assert!(bytes.windows(text.bytes.len()).any(|w|w==text.bytes));
    let p=&mut a.companions.live[0];p.published=true;
    let (pid,sequence)=(p.pid,p.sequence);
    let mut args=Writer::default();args.interface(ACTIVITY_MANAGER).i64(sequence).i64(0);
    a.companion_call(&Call{pid,code:FINISH_ATTACH_APPLICATION,parcel:&args.bytes},
        &mut Reader::new(&args.bytes)).unwrap();
    assert_eq!(app.sent.borrow().iter().skip(1).map(|x|x.1).collect::<Vec<_>>(),[10,11,12]);
    assert_eq!(a.provider_for_other("two","demo",81,2).unwrap(),Some(71));
    a.ensure_process("one").unwrap();
    let c=&mut a.companions.live[1];
    for i in 0..MAX_QUEUED{c.queued.push((i as u32,parcel()));}
    assert!(a.send_in("one",13,parcel()).is_err());
    assert_eq!(a.companions.live[1].queued.len(),MAX_QUEUED);
    println!("comparisons {started} {existing} {provider} {sibling} {shifted}, external waiter {cost:?}");
    assert_eq!([started,existing,provider,sibling,shifted],[1,2,2,2,1]);assert_eq!(cost.0,0);
""")

    def test_publish(self):
        companions(r"""
    let app=Recorder::default();let mut a=authority(&app);
    a.ensure_process("two").unwrap();
    let c=&mut a.companions.live[0];c.thread=Some(42);
    let pid=c.pid;
    let mut args=Writer::default();args.interface(ACTIVITY_MANAGER);
    let call=Call{pid,code:PUBLISH_CONTENT_PROVIDERS,parcel:&args.bytes};
    assert!(a.companion_call(&call,&mut Reader::new(&args.bytes)).is_err());
    assert!(!a.companions.live[0].published&&a.companions.live[0].handles.is_empty());
    assert_eq!(*app.watched.borrow(),[71,72]);
    assert_eq!(a.companions.providers,[71]);assert!(app.forgot.borrow().is_empty());
    let held=a.companions.providers.len();
    a.companions.close(&app);
    assert_eq!(*app.forgot.borrow(),[(42,false),(71,false)]);
    println!("diagnostic partial watches {held}, held after close {}",a.companions.providers.len());
""")


def companions(case):
    import re
    front = unit("authority/companions")
    src = (front[:front.index("mod members;")] + front[front.index("const MAX_COMPANIONS:"):]
           + leaf("companions", "members") + leaf("companions", "providers"))
    src = re.sub(r"(?<![\w.])(\w+)\.bind\.process_name == process\b",
                 lambda m: "crate::same(&" + m.group(1) + ".bind.process_name, &process)", src)
    wire = (ANDROID / "binder/wire.rs").read_text()
    pilot(HARNESS.split("const VALUES:")[0] + "\nmod wire{\n" + wire + "\n}"
          + COMPANIONS + "\nmod companions{\n" + src + "\npub fn run(){\n" + case
          + "\n}}\nfn main(){companions::run()}")


COMPANIONS = r"""
use std::{io,cell::RefCell};
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static SPAWN:AtomicUsize=AtomicUsize::new(0);
fn same(left:&str,right:&str)->bool{CHECKS.fetch_add(1,Relaxed);left==right}
const ACTIVITY_MANAGER:&str="activity";
const EX_ILLEGAL_STATE:i32=-5;const EX_SECURITY:i32=-1;
const ATTACH_APPLICATION:u32=1;const PUBLISH_CONTENT_PROVIDERS:u32=2;
const FINISH_ATTACH_APPLICATION:u32=3;
mod bind{pub const DESCRIPTOR:&str="application";pub const BIND_APPLICATION:u32=30;}
mod neighbors{pub mod providers{
    pub const NOTIFY_PUBLISHED:u32=35;
    pub fn names(info:&crate::ProviderInfo,s:&str)->bool{info.name==s}
}}
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(-2,"bad".into())}
fn unanswered(s:impl Into<String>)->Refusal{Refusal::Exception(-3,s.into())}
fn finish(r:&Reader<'_>)->Result<(),Refusal>{r.is_empty().then_some(()).ok_or_else(||unanswered("tail"))}
struct Parcel{bytes:Vec<u8>}
impl Parcel{fn new(bytes:Vec<u8>,_:Vec<u64>)->Self{Self{bytes}}}
struct Call<'a>{pid:u32,code:u32,parcel:&'a[u8]}
trait App{
    fn watch(&self,h:u32)->io::Result<()>;
    fn forget(&self,h:u32,dead:bool)->io::Result<()>;
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>;
}
#[derive(Default)]
struct Recorder{watched:RefCell<Vec<u32>>,forgot:RefCell<Vec<(u32,bool)>>,sent:RefCell<Vec<(u32,u32,Vec<u8>)>>}
impl App for Recorder{
    fn watch(&self,h:u32)->io::Result<()>{
        self.watched.borrow_mut().push(h);
        if h==72{Err(io::ErrorKind::Other.into())}else{Ok(())}
    }
    fn forget(&self,h:u32,dead:bool)->io::Result<()>{self.forgot.borrow_mut().push((h,dead));Ok(())}
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>{self.sent.borrow_mut().push((h,code,p.bytes));Ok(())}
}
#[derive(Clone)]struct Component{process_name:Option<String>}
#[derive(Clone)]struct ProviderInfo{component:Component,multiprocess:bool,name:&'static str}
impl ProviderInfo{fn write_to(&self,w:&mut Writer){w.i32(0);}}
#[derive(Clone,Default)]struct BindApplication{
    info:(),process_name:String,package_name:String,providers:Vec<ProviderInfo>,
    start_elapsed_millis:i64,start_uptime_millis:i64,
}
impl BindApplication{fn parcel(&self,_:Option<&()>)->io::Result<Parcel>{unreachable!()}}
fn published_providers(b:&BindApplication,_:u32,_:&Call<'_>,_:&mut Reader<'_>)->Result<Vec<u32>,Refusal>{
    assert_eq!(b.providers.len(),2);Ok(vec![71,72])
}
struct Packages;
impl Packages{
    fn declares_process(&self,uid:u32,pkg:&str,p:&str)->bool{uid==10001&&pkg=="dev.app"&&p!="bad"}
    fn providers_in(&self,_:&(),p:&str)->io::Result<Vec<ProviderInfo>>{
        Ok(["demo","other"].map(|name|ProviderInfo{component:Component{process_name:Some(p.into())},
            multiprocess:false,name}).to_vec())
    }
    fn declared_provider(&self,_:&(),_:&str)->io::Result<Option<ProviderInfo>>{
        Ok(self.providers_in(&(),"two")?.into_iter().next())
    }
}
struct Start{pid:u32,uid:u32,bind:BindApplication,packages:Option<Packages>,
    spawn:companions::SpawnProcess,start_seq:i64,font_map:Option<()>}
struct ActivityAuthority<'a,A:App>{
    app:&'a A,start:Start,companions:companions::Companions,thread:Option<u32>,awake:usize,providers:Vec<(usize,u32)>
}
impl<A:App> ActivityAuthority<'_,A>{
    fn wake(&mut self)->Result<(),Refusal>{self.awake+=1;Ok(())}
    fn send(&mut self,_:u32,_:Parcel)->Result<(),Refusal>{unreachable!()}
    fn settle_provider(&mut self,_:u32,_:u32,_:Option<u32>){unreachable!()}
    fn process_ended(&mut self,p:&str){assert_eq!(p,"one");}
}
fn authority(app:&Recorder)->ActivityAuthority<'_,Recorder>{
    let spawn=|seq:u64|{
        let n=SPAWN.fetch_add(1,Relaxed);
        assert_eq!(seq as usize,100+n+1);
        Ok(companions::StartedProcess{pid:50+n as u32,elapsed_millis:1,uptime_millis:2})
    };
    ActivityAuthority{app,start:Start{pid:42,uid:10001,bind:BindApplication{package_name:"dev.app".into(),
        process_name:"main".into(),..Default::default()},packages:Some(Packages),start_seq:100,
        font_map:None,spawn:Some(Box::new(spawn))},
        companions:Default::default(),thread:Some(77),awake:0,providers:vec![]}
}
"""
