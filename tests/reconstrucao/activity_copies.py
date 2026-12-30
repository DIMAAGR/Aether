"""AET-249/245. Work one Binder call repeats on the same bytes or the same launch."""
import unittest
from unittest import mock

from . import authority_services
from .activity_owners import method
from .handoff import exercise
from .selecao import ROOT, function, pilot

AUTHORITY = ROOT / "src/subsystems/android/activity/authority"


class ActivityCopies(unittest.TestCase):
    def test_split_digest(self):
        source = (AUTHORITY / "package_installer/staging.rs").read_text()
        signers = source[source.index('#[cfg(feature = "keystore")]\nfn split_signers'):]
        pilot(r"""
use std::{cell::RefCell,fs,path::Path};
thread_local!{static HASHES:RefCell<Vec<Vec<u8>>> =const{RefCell::new(Vec::new())};}
fn hash(bytes:&[u8])->String{
    HASHES.with_borrow_mut(|h|h.push(bytes.to_vec()));
    format!("sha-{}",String::from_utf8_lossy(bytes))
}
// Synthetic APK: package|version|split|signer. "-" is the base, "!" is unsigned.
fn field(bytes:&[u8],at:usize)->String{
    String::from_utf8_lossy(bytes).split('|').nth(at).unwrap().to_owned()
}
mod android {
    pub mod package {
        pub struct Manifest{pub package:String,pub version_code:Option<i64>,pub split:Option<String>}
        pub struct Inventory{pub sha256:String,pub manifest:Manifest}
        pub fn inspect(bytes:&[u8])->Result<Inventory,String>{
            let f=|n|crate::field(bytes,n);
            Ok(Inventory{sha256:crate::hash(bytes),manifest:Manifest{package:f(0),
                version_code:f(1).parse().ok(),split:Some(f(2)).filter(|s|s!="-")}})
        }
        pub mod signature {
            pub struct Verified{pub signers:Vec<String>}
            pub fn verify_for_storage(bytes:&[u8])->Result<Option<Verified>,String>{
                let digest=crate::hash(bytes);verify_for_storage_with_digest(bytes,&digest)
            }
            pub fn verify_for_storage_with_digest(bytes:&[u8],digest:&str)->Result<Option<Verified>,String>{
                // The verifier binds its answer to these bytes.
                assert_eq!(digest,format!("sha-{}",String::from_utf8_lossy(bytes)));
                match crate::field(bytes,3).as_str(){
                    "bad"=>Err("rejected".into()),"!"=>Ok(None),
                    signer=>Ok(Some(Verified{signers:vec![signer.into()]}))
                }
            }
        }
    }
    pub mod admission {
        pub fn set_digest<'a>(base:&str,splits:impl Iterator<Item=(&'a str,&'a str)>)->String{
            splits.fold(base.to_owned(),|all,(name,digest)|format!("{all};{name}={digest}"))
        }
    }
}
""" + function(source, "validate_split_set").removeprefix("pub(super) ") + "\n"
              + function(signers, "split_signers") + r"""
fn check(files:&[&str])->(Result<String,String>,usize){
    let names=files.iter().enumerate().map(|(i,text)|{
        fs::write(format!("{i}.apk"),text).unwrap();(format!("{i}.apk"),text.len() as u64)
    }).collect::<Vec<_>>();
    HASHES.take();
    let result=validate_split_set(Path::new("."),&names);
    (result,HASHES.take().len())
}
fn main(){
    let (ok,hashes)=check(&["a|1|-|x","a|1|pt|x","a|1|hdpi|x"]);
    assert_eq!(ok.unwrap(),"sha-a|1|-|x;hdpi=sha-a|1|hdpi|x;pt=sha-a|1|pt|x");
    for (files,cause) in [
        (["a|1|-|x","a|1|pt|y"],"Split signature mismatch in 1.apk"),
        (["a|1|-|x","a|1|pt|bad"],"Invalid signature in 1.apk: rejected"),
        (["a|1|-|x","a|1|pt|!"],"Split APK 1.apk requires a v2/v3 signature"),
        (["a|1|-|x","b|1|pt|x"],"Split package mismatch: expected a, got b in 1.apk"),
        (["a|1|-|x","a|2|pt|x"],"Split versionCode mismatch in 1.apk: expected 1, got Some(2)"),
        (["a|1|pt|x","a|1|pt|x"],"Duplicate split name \"pt\" in session"),
        // Among several faults the signature of a file still speaks first.
        (["a|1|-|x","b|2||bad"],"Invalid signature in 1.apk: rejected"),
    ]{assert_eq!(check(&files).0.unwrap_err(),cause);}
    assert_eq!(hashes,3,"one digest per staged file");
}
""")

    def test_private_start(self):
        exercise(r"""
pub fn run(){
    let mut a=owner();
    let start=|a:&Owner|{
        let intent=launch("Second").intent;
        let (next,cost)=measured(||a.own_destination(intent,Some(5),7).unwrap());
        let Destination::Private(next,Some(5))=next else{panic!()};
        (next,cost)
    };
    a.start.launch.ident=6;
    a.start.launch.override_config.seq=9;
    let (_,base)=start(&a);
    // What opened the app is not part of what it opens next.
    a.start.launch.intent.action=Some("first".into());
    a.start.launch.intent.uri=Some((1,"demo:root".into()));
    a.start.launch.intent.categories=vec!["A".into(),"B".into()];
    a.start.launch.info.target_activity=Some("Alias".into());
    a.start.launch.referrer=Some("shell".into());
    let (next,cost)=start(&a);
    assert_eq!(class(&next),Some("Second"));
    assert_eq!(next.intent.component,Some(("demo".into(),"Second".into())));
    assert_eq!((next.intent.action.as_ref(),next.intent.uri.as_ref()),(None,None));
    assert_eq!((next.ident,next.proc_state),(7,PROCESS_STATE_TOP));
    assert_eq!(next.referrer.as_deref(),Some("demo"));
    assert_eq!(next.override_config.seq,9);
    assert_eq!(a.start.launch.intent.action.as_deref(),Some("first"));
    a.start.launch.ident=i32::MAX;
    assert!(matches!(a.own_destination(launch("Second").intent,None,7),
        Err(Refusal::Exception(1,_))));
    assert_eq!(cost,base,"copied the launch it replaces");
}
""")

    def test_schedule_moves(self):
        session = (AUTHORITY / "session.rs").read_text()
        sizes = (AUTHORITY / "sizes.rs").read_text()
        borrowed = "&" if "items: &[Item]" in session else ""
        # `process` is of the authority before the change and of its sizes after.
        process = method(sizes, "process")
        on_sizes = "bound: &Configuration" in process
        pilot(r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static ITEMS:AtomicUsize=AtomicUsize::new(0);
static CONFIGS:AtomicUsize=AtomicUsize::new(0);
#[derive(Debug,PartialEq,Default)]
struct Configuration{seq:i32,name:&'static str}
impl Clone for Configuration{fn clone(&self)->Self{
    CONFIGS.fetch_add(1,Relaxed);Self{seq:self.seq,name:self.name}}}
#[derive(Debug)]struct Payload(u8);
impl Clone for Payload{fn clone(&self)->Self{ITEMS.fetch_add(1,Relaxed);Self(self.0)}}
#[derive(Debug,Clone)]
struct Launch{config:Configuration,override_config:Configuration,device_id:i32,intent:Payload}
#[derive(Debug,Clone)]
enum Item{
    Launch(Box<Launch>),
    Relaunch{global:Box<Configuration>,config:Box<Configuration>,token:u8},
    Configuration{config:Box<Configuration>,device_id:i32},
    ActivityConfiguration{config:Box<Configuration>,token:u8},
    NewIntent{intent:Payload}
}
// The process takes the global configuration with the size of its Activity.
fn process_configuration(global:&Configuration,activity:&Configuration)->Configuration{
    Configuration{seq:global.seq,name:activity.name}
}
mod transaction{
    pub const SCHEDULE_TRANSACTION:u32=54;
    pub fn schedule(items:&[super::Item])->(Vec<u8>,Vec<u64>){
        super::SENT.with_borrow_mut(|sent|sent.push(items.iter().map(|item|format!("{item:?}")).collect()));
        (vec![7],vec![9])
    }
}
thread_local!{static SENT:std::cell::RefCell<Vec<Vec<String>>> =const{std::cell::RefCell::new(Vec::new())};}
struct Parcel;impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{assert_eq!((bytes[0],offsets[0]),(7,9));Self}}
#[derive(Debug)]enum Refusal{Lost}
#[derive(Default)]struct Sizes{process:Option<Configuration>}
struct Bind{config:Configuration}struct Start{bind:Bind,launch:Launch}
struct Owner{sizes:Sizes,start:Start,lost:bool}
impl Sizes{
""" + (process if on_sizes else "") + "\n}\nimpl Owner{\n"
              + ("" if on_sizes else process) + "\n"
              + method(sizes, "with_process") + "\n" + method(session, "schedule") + r"""
fn send(&mut self,code:u32,_:Parcel)->Result<(),Refusal>{
    assert_eq!(code,54);if self.lost{Err(Refusal::Lost)}else{Ok(())}
}
}
fn config(seq:i32,name:&'static str)->Configuration{Configuration{seq,name}}
fn main(){
    let launch=|name|Launch{config:config(1,"bind"),override_config:config(1,name),device_id:3,intent:Payload(5)};
    let mut owner=Owner{lost:false,sizes:Sizes::default(),
        start:Start{bind:Bind{config:config(1,"bind")},launch:launch("wide")}};
    let copies=||(ITEMS.swap(0,Relaxed),CONFIGS.swap(0,Relaxed));
    let first=Item::Launch(Box::new(launch("tall")));
    let next=Item::NewIntent{intent:Payload(6)};
    copies();
    owner.schedule(REF[first,next]).unwrap();
    let start=copies();
    // The Activity gets a new size: the process hears of it first, and once.
    for _ in 0..2{
        let item=Item::ActivityConfiguration{config:Box::new(config(2,"wide")),token:8};
        copies();owner.schedule(REF[item]).unwrap();
    }
    let known=copies();
    let item=Item::Configuration{config:Box::new(config(9,"bind")),device_id:3};
    owner.start.launch.override_config.name="long";
    copies();owner.schedule(REF[item]).unwrap();
    let global=copies();
    let item=Item::Relaunch{global:Box::new(config(9,"bind")),config:Box::new(config(4,"flat")),token:8};
    owner.schedule(REF[item]).unwrap();
    owner.lost=true;
    assert!(owner.schedule(REF[]).is_err());
    let c=|seq,name|format!("Configuration {{ seq: {seq}, name: {name:?} }}");
    assert_eq!(SENT.take(),[
        vec![format!("Launch(Launch {{ config: {}, override_config: {}, device_id: 3, intent: Payload(5) }})",
                c(2,"tall"),c(1,"tall")),"NewIntent { intent: Payload(6) }".into()],
        vec![format!("Configuration {{ config: {}, device_id: 3 }}",c(3,"wide")),
             format!("ActivityConfiguration {{ config: {}, token: 8 }}",c(2,"wide"))],
        vec![format!("ActivityConfiguration {{ config: {}, token: 8 }}",c(2,"wide"))],
        vec![format!("Configuration {{ config: {}, device_id: 3 }}",c(9,"long"))],
        vec![format!("Relaunch {{ global: {}, config: {}, token: 8 }}",c(10,"flat"),c(4,"flat"))],
        vec![],
    ]);
    // One copy stays: what the process has is kept to compare with the next.
    assert_eq!((start,known,global),((0,1),(0,0),(0,1)),"copied what the caller gave away");
}
""".replace("REF[]", "REF[Item;0]").replace("REF[Item;0]", borrowed + "[]").replace("REF", borrowed))

    def test_neighbor_bind_resolves_once(self):
        links = (AUTHORITY / "neighbors/links.rs").read_text()
        fixture = authority_services.FIXTURE
        for old, new in [
            ("Ok(i.component.as_ref().map(", "RESOLVED.set(RESOLVED.get()+1);\n        Ok(i.component.as_ref().filter(|(_,class)|class!=\"Missing\").map("),
            ("component:Component{process_name:", "permission:(class==\"Guarded\").then(|| \"guard\".into()),\n            component:Component{exported:class!=\"Private\",process_name:"),
            ("struct ServiceInfo {component:Component}", "struct ServiceInfo {component:Component,permission:Option<String>}"),
            ("struct Component {process_name:Option<String>}", "struct Component {process_name:Option<String>,exported:bool}"),
            ("struct Start {bind:Bind}", """thread_local!{static RESOLVED:Cell<usize> =const{Cell::new(0)};}
const MAX_LINKS:usize=2;
#[derive(Default)]
struct Neighbors{attended:bool,ready:bool,early:Vec<(Intent,u32,i64)>}
struct Others;
impl Others{fn admits(&mut self,uid:u32,permission:Option<&str>)->bool{permission.is_none()||uid==9}}
fn malformed(e:io::Error)->Refusal{unanswered(e.to_string())}
fn finish(r:&mut Reader<'_>)->Result<(),Refusal>{assert!(r.is_empty());Ok(())}
struct Start {bind:Bind,others:Option<Others>}"""),
            ("senders:Hooks,broadcasts:Hooks,codes:Vec<u32>", "neighbors:Neighbors,senders:Hooks,broadcasts:Hooks,codes:Vec<u32>"),
            ("services:Services::default(),accounts:c", "services:Services::default(),neighbors:Neighbors::default(),accounts:c"),
            ("start:Start{bind:", "start:Start{others:Some(Others),bind:"),
        ]:
            self.assertEqual(fixture.count(old), 1, old)
            fixture = fixture.replace(old, new)
        fixture += """
    fn intent(r:&mut Reader<'_>)->Result<Intent,Refusal>{Ok(intent(&r.string().map_err(malformed)?))}
""" + method(links, "bind_for_other") + "\n"
        with mock.patch.object(authority_services, "FIXTURE", fixture):
            authority_services.exercise(r"""
fn ask(a:&mut ActivityAuthority<'_,Client>,uid:u32,class:&str,connection:u32)->(Result<(),Refusal>,usize){
    let mut w=Writer::default();let mut objects=Vec::new();
    w.string(class).handle(&mut objects,connection);w.i64(1);
    RESOLVED.set(0);
    let mut r=Reader::with_objects(&w.bytes,&objects);
    (a.bind_for_other(uid,&mut r),RESOLVED.get())
}
pub fn run(){
    let c=Client::default();
    let mut a=owner(&c);
    // Before the process is ready the request only waits, and is resolved again then.
    let (kept,times)=ask(&mut a,7,"Local",1);
    kept.unwrap();
    assert_eq!((times,a.neighbors.early.len(),a.services.live.len()),(1,1,0));
    a.neighbors.early.clear();
    a.neighbors.ready=true;
    let (bound,once)=ask(&mut a,7,"Remote",2);
    bound.unwrap();
    assert_eq!(a.codes,[3,11]);
    let (again,live)=ask(&mut a,7,"Remote",3);
    again.unwrap();
    assert_eq!((a.codes.as_slice(),a.services.live.len()),(&[3,11][..],1));
    for (uid,class) in [(9,"Private"),(7,"Guarded")] {
        assert!(matches!(ask(&mut a,uid,class,4).0,Err(Refusal::Exception(EX_SECURITY,_))));
    }
    assert!(matches!(ask(&mut a,7,"Missing",4).0,Err(Refusal::Exception(-99,_))));
    assert_eq!(a.services.live.len(),1);
    ask(&mut a,9,"Guarded",5).0.unwrap();
    assert_eq!(a.services.live.len(),2);
    // A bind of the app itself still resolves by itself, and says so.
    RESOLVED.set(0);
    assert!(!a.bind_own(intent("Missing"),Holder::App(6),1).unwrap());
    assert!(a.bind_own(intent("Local"),Holder::App(6),1).unwrap());
    assert_eq!(RESOLVED.get(),2);
    // The binder that died takes no record with it when the bind is refused.
    c.reject.set(Some(8));
    assert!(ask(&mut a,7,"Fresh",8).0.is_err());
    assert_eq!(a.services.live.len(),3);
    assert_eq!((once,live),(1,1),"resolved the service twice for one bind");
}
""")
