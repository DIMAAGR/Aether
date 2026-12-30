"""AET-249. Document grants and permission refresh, with private synthetic data."""
import unittest
from .activity_owners import leaf, method, unit

from .account_choice import part
from .common_adapters import refusal_module
from .selecao import ROOT, function
from .constant_modules import pilot as rust_pilot
from .wire_text import HARNESS


def pilot(source):
    # The isolated owner sits at the crate root rather than one module down.
    rust_pilot(source.replace("pub(super)", "pub(crate)"))


def documents(case):
    android = ROOT / "src/subsystems/android"
    authority = android / "activity/authority"
    source = (unit("authority/documents").partition("#[cfg(test)]")[0] +
              leaf("documents", "permissions") + leaf("documents", "picker"))
    parent = (authority / "requests.rs").read_text()
    provider = (authority / "provider.rs").read_text()
    pilot(HARNESS.split("const VALUES:")[0]
          + f'#[path="{android}/binder/wire.rs"] mod wire;\n'
          + FIXTURE + refusal_module()
          + function(parent, "malformed") + "\n" + function(parent, "unanswered") + "\n"
          + function(parent, "finish") + "\n" + function(provider, "read_uri") + "\n"
          + part(source, "const PREFIX:", "    fn granted(")
          + part(source, "    /// `UriGrantsManagerService`", "impl<A: App> ActivityAuthority")
          + HELPERS + case)


FIXTURE = r"""
use std::{io,path::{Path,PathBuf},sync::atomic::AtomicBool};
#[derive(Clone,Copy)]
enum Token{Node(u64)}
#[derive(Debug)]
enum Refusal {Exception(i32,String)}
const EX_SECURITY:i32=-1;
const EX_ILLEGAL_ARGUMENT:i32=-3;
const EX_ILLEGAL_STATE:i32=-5;
const EX_BAD_PARCELABLE:i32=-2;
const EX_UNSUPPORTED_OPERATION:i32=-7;
const READ:i32=1;
const WRITE:i32=2;
mod facades {pub const URI_GRANTS:&str="android.app.IUriGrantsManager";}
struct Parcel{bytes:Vec<u8>}
impl Parcel{fn new(bytes:Vec<u8>,objects:Vec<u64>)->Self{assert!(objects.is_empty());Self{bytes}}}
struct Call<'a>{code:u32,parcel:&'a[u8],objects:&'a[u64]}
mod platforms {pub mod process{
    use super::super::*;
    pub static FAIL:AtomicBool=AtomicBool::new(false);
    pub static ATTEMPTS:AtomicUsize=AtomicUsize::new(0);
    pub fn entropy(out:&mut [u8])->io::Result<()>{
        ATTEMPTS.fetch_add(1,Relaxed);
        if FAIL.load(Relaxed){return Err(io::Error::other("synthetic failure"))}
        out.fill(0xa1);Ok(())
    }
}}
"""

HELPERS = r"""
fn data(count:usize)->Vec<u8>{
    let mut records=String::new();
    for n in 0..count{records+=&format!("{n:032x}\t1\t7\t/synthetic/é {n}\n");}
    records.into_bytes()
}
fn ask(d:&mut Documents,code:u32,request:&Writer)->Parcel{
    d.answer_grants(&Call{code,parcel:&request.bytes,objects:&[]},"demo")
}
fn change(d:&mut Documents,code:u32,modes:i32)->i32{
    let mut w=Writer::default();
    w.interface(GRANTS).i32(1).i32(1).string8(Some(&format!("{PREFIX}{:032x}",0)));
    w.i32(modes).i32(-1).i32(0);
    let reply=ask(d,code,&w);Reader::new(&reply.bytes).i32().unwrap()
}
fn list(d:&mut Documents)->Vec<u8>{
    let mut w=Writer::default();
    w.interface(GRANTS).string("demo").i32(1).i32(1);
    ask(d,GET_PERMISSIONS,&w).bytes
}
"""


class DocumentGrants(unittest.TestCase):
    def test_inline_permissions(self):
        documents(r"""
fn main(){
    let mut costs=Vec::new();
    for count in [0usize,1,128] {
        let mut d=Documents::new(&data(count),Box::new(|_|Ok(())));
        for (i,e) in d.entries.iter_mut().enumerate(){
            e.modes=3;
            if i%2==1 { e.persisted=0; }
        }
        for incoming in [false,true] {
            for persisted in [false,true] {
                let mut w=Writer::default();
                w.interface(GRANTS).string("demo").i32(incoming as i32).i32(persisted as i32);
                let (reply,cost)=measured(||ask(&mut d,GET_PERMISSIONS,&w));
                let mut expected=Writer::default();
                let size=if !incoming {0} else if persisted {count.div_ceil(2)} else {count};
                expected.i32(0).i32(1).i32(size as i32);
                if size>0 { expected.string("android.content.UriPermission"); }
                for i in 0..count {
                    if !incoming || (persisted && i%2==1) { continue; }
                    expected.i32(1).string("android.net.Uri$StringUri").i32(1);
                    expected.string8(Some(&format!("{PREFIX}{i:032x}")));
                    expected.i32(if persisted {1} else {3});
                    expected.i64(if i%2==0 {7} else {i64::MIN});
                }
                assert_eq!(reply.bytes,expected.bytes);
                if incoming && !persisted && count>0 { costs.push(cost); }
            }
        }
    }
    println!("grants 1 and 128 {costs:?}");
    assert_eq!(costs[0].0,costs[1].0);
}
""")

    def test_persist(self):
        documents(r"""
fn main(){
    let records=data(128);
    let expected=records.clone();
    let mut d=Documents::new(&records,Box::new(move |bytes|{
        assert_eq!(bytes,expected.as_slice());Ok(())
    }));
    let (saved,(alloc,_))=measured(||d.persist());saved.unwrap();
    assert_eq!(d.entries.len(),128);
    d.entries[3].persisted=0;
    let mut reduced=String::new();
    for (n,row) in String::from_utf8(records).unwrap().lines().enumerate(){
        if n!=3{reduced.push_str(row);reduced.push('\n');}
    }
    d.save=Some(Box::new(move|bytes|{assert_eq!(bytes,reduced.as_bytes());Ok(())}));
    d.persist().unwrap();
    assert!(alloc<=1,"{alloc} allocations for the single output string");
}
""")

    def test_rollback(self):
        documents(r"""
fn main(){
    let mut d=Documents::new(&data(1),Box::new(|_|Err(io::Error::other("save"))));
    d.entries[0].modes=READ|WRITE;
    let before=list(&mut d);
    let original=d.entries.clone();
    assert_eq!(change(&mut d,TAKE_PERSISTABLE,WRITE),EX_ILLEGAL_STATE);
    let failed=list(&mut d);
    let after=d.entries.clone();
    assert_eq!(change(&mut d,RELEASE_PERSISTABLE,READ),EX_ILLEGAL_STATE);
    assert_eq!(d.entries,after);
    d.save=Some(Box::new(|_|Ok(())));
    assert_eq!(change(&mut d,TAKE_PERSISTABLE,WRITE),0);
    assert_eq!(d.entries[0].persisted,3);assert!(d.entries[0].since>7);
    assert_eq!(change(&mut d,RELEASE_PERSISTABLE,WRITE),0);
    assert_eq!(d.entries[0].persisted,1);
    assert_eq!(after,original,"failed TAKE must preserve modes and time");
    assert_eq!(failed,before);
}
""")

    def test_modes(self):
        documents(r"""
static SAVES:AtomicUsize=AtomicUsize::new(0);
fn restored(modes:i32)->Documents{
    let records=format!("{:032x}\t{modes}\t7\t/synthetic/entry\n",0);
    Documents::new(records.as_bytes(),Box::new(|_|{SAVES.fetch_add(1,Relaxed);Ok(())}))
}
fn refuse(d:&mut Documents,mask:i32,expected:i32){
    let records=d.entries.clone();
    let reply=list(d);
    let calls=SAVES.load(Relaxed);
    let answer=change(d,TAKE_PERSISTABLE,mask);
    assert_eq!((answer,d.entries==records,list(d)==reply,SAVES.load(Relaxed)-calls),
               (expected,true,true,0),"TAKE {mask} must fail without effects");
}
fn main(){
    let both=READ|WRITE;
    for (available,requested) in [(READ,READ),(WRITE,WRITE),(both,READ),(both,WRITE),(both,both)]{
        let mut d=restored(available);
        d.entries[0].persisted=0;
        let calls=SAVES.load(Relaxed);
        assert_eq!(change(&mut d,TAKE_PERSISTABLE,requested),0);
        assert_eq!(d.entries[0].persisted,requested);
        assert_eq!(d.entries[0].modes,available);
        assert!(d.entries[0].since>7);
        assert_eq!(SAVES.load(Relaxed),calls+1);
    }
    let mut d=restored(READ);
    d.entries[0].modes=both;
    assert_eq!(change(&mut d,TAKE_PERSISTABLE,WRITE),0);
    assert_eq!(d.entries[0].persisted,both);
    d.entries[0].persistable=false;
    refuse(&mut d,both,EX_SECURITY);
    for invalid in [0,4,READ|4,-1]{refuse(&mut d,invalid,EX_ILLEGAL_ARGUMENT);}
    for (held,missing) in [(READ,WRITE),(WRITE,READ)]{
        let mut d=restored(held);
        refuse(&mut d,missing,EX_SECURITY);
        refuse(&mut d,both,EX_SECURITY);
    }
}
""")

    def test_refresh(self):
        grants = leaf("grants", "choices") + leaf("grants", "prompt")
        methods = part(grants, "    pub(super) fn exact_alarms_allowed(", "\n}")
        pilot(REFRESH + methods + r"""
}
fn main(){
    let mut checks=0;
    let mut extra=0;
    for (i,query) in [Owner::exact_alarms_allowed,Owner::install_packages_allowed,
                      Owner::installs_offered,Owner::battery_optimization_allowed].into_iter().enumerate(){
        for old in [None,Some(false),Some(true)]{
            for next in [Some(false),Some(true)]{
                let mut a=Owner::new(old,next,i);
                let refresh=old.is_some() && (i!=0 || old==Some(false));
                assert_eq!(query(&mut a),if refresh{next==Some(true)}else{old==Some(true)});
                assert_eq!(a.refreshes,usize::from(refresh));
                let required=1+usize::from(refresh);
                let reads=a.start.permissions.reads.get();
                assert!(reads>=required);extra+=reads-required;checks+=1;
            }
        }
    }
    assert_eq!(checks,24);
    assert_eq!(extra,0,"duplicate snapshot reads");
}
""")

    def test_callbacks(self):
        authority = ROOT / "src/subsystems/android/activity/authority"
        docs = leaf("documents", "picker")
        grants = leaf("grants", "choices")
        pilot(CALLBACKS.replace("Resumed, Pausing", "Resumed, Pausing, Destroying, Destroyed, Lost")
              .replace("struct Owner{", "struct Owner{drain:Option<Drain>,")
              .replace("impl Owner{", """struct Drain{deadline:Option<u64>}
impl Owner{
    fn leaves(&self,_:u64)->bool{false}
""")
              + part(docs, "    pub(super) fn document_chosen(", "    fn hand_over(")
              + part(docs, "    pub(super) fn deliver(", "\n}\n")
              + part(grants, "    pub(super) fn settings_left(", "    /// Read the record again")
              + r"""
}
fn main(){
    let mut a=Owner::default();
    for t in [1,2,3]{
        a.documents.asking=Some((Token::Node(t),4,Asked::Create));
        a.document_chosen(Some("synthetic".into())).unwrap();
        assert!(a.document_chosen(None).is_err());
        a.away=Some((Token::Node(t),Some(5)));
        a.settings_left().unwrap();assert!(a.settings_left().is_err());
    }
    assert_eq!(a.refreshes,3);assert_eq!(a.source,3);
    assert_eq!(a.sent,[4,5]);
    assert_eq!(a.task.results.iter().filter(|(t,_)|*t==2).count(),2);
    println!("handoffs={} results for absent token={}",a.handed,
        a.task.results.iter().filter(|(t,_)|*t==3).count());
}
""")

    def test_entropy(self):
        documents(r"""
fn main(){
    use platforms::process::{ATTEMPTS,FAIL};
    let mut d=Documents::new(&data(128),Box::new(|_|Ok(())));
    let path=Path::new("private-pilot.txt");
    std::fs::write(path,b"fixture").unwrap();
    FAIL.store(true,Relaxed);
    assert_eq!(d.grant(path,READ,false).unwrap_err().kind(),io::ErrorKind::QuotaExceeded);
    assert_eq!(ATTEMPTS.load(Relaxed),0);
    d.entries[4].persisted=0;d.entries[13].persisted=0;
    let mut expected=d.entries.clone();
    assert_eq!(d.grant(path,READ,false).unwrap_err().kind(),io::ErrorKind::Other);
    assert_eq!(ATTEMPTS.load(Relaxed),1);
    let preserved=d.entries==expected;
    FAIL.store(false,Relaxed);
    let uri=d.grant(path,READ,false).unwrap();
    expected.remove(4);
    assert_eq!(d.entries.len(),128);
    assert_eq!(d.entries[..127],expected);
    assert_eq!(d.grant(path,WRITE,true).unwrap(),uri);
    assert_eq!(ATTEMPTS.load(Relaxed),2);
    assert_eq!(d.entries[127].modes,3);
    assert!(preserved,"failed entropy evicted a live grant");
}
""")


REFRESH = r"""
use std::cell::Cell;
struct Permissions{value:Option<bool>,index:usize,reads:Cell<usize>}
impl Permissions{
    fn lookup(&self,id:u32,index:usize)->Option<bool>{
        assert_eq!(id,42);assert_eq!(self.index,index);
        self.reads.set(self.reads.get()+1);self.value
    }
    fn exact_alarms(&self,id:u32)->Option<bool>{self.lookup(id,0)}
    fn install_packages(&self,id:u32)->Option<bool>{self.lookup(id,1)}
    fn may_offer_installs(&self,id:u32)->Option<bool>{self.lookup(id,2)}
    fn battery_optimization(&self,id:u32)->Option<bool>{self.lookup(id,3)}
}
struct Choices{store:Option<()>}
struct Start{permissions:Permissions,uid:u32,user_choices:Choices}
struct Owner{start:Start,refreshes:usize,next:Option<bool>}
impl Owner{
    fn new(value:Option<bool>,next:Option<bool>,index:usize)->Self{
        Self{start:Start{uid:42,user_choices:Choices{store:Some(())},permissions:Permissions{value,index,reads:Cell::new(0)}},
            refreshes:0,next}
    }
    fn refresh_choices(&mut self){if self.start.user_choices.store.is_some(){self.refreshes+=1;self.start.permissions.value=self.next;}}
"""

CALLBACKS = r"""
use std::{io,path::{Path,PathBuf}};
const RESULT_OK:i32=-1;
#[derive(PartialEq,Clone,Copy)]
enum Token{Node(u64),Other}
#[derive(PartialEq,Default)]
enum State{#[default] Resumed, Pausing}
enum Asked{Create}
#[derive(Default)]
struct Documents{asking:Option<(Token,i32,Asked)>}
struct Intent;
struct ActivityResult{who:Option<String>,request:i32,code:i32,data:Option<Box<Intent>>}
enum Refusal{Exception(i32,String)}
fn unanswered(s:&str)->Refusal{Refusal::Exception(1,s.into())}
enum Item{NoResults{token:Token},Result{token:Token,result:ActivityResult}}
#[derive(Default)]
struct Task{results:Vec<(u64,ActivityResult)>}
#[derive(Default)]
struct Owner{
    documents:Documents,state:State,away:Option<(Token,Option<i32>)>,task:Task,
    handed:usize,refreshes:usize,source:usize,sent:Vec<i32>,
}
impl Owner{
    fn token(&self)->Token{Token::Node(1)}
    fn lives(&self,t:Token)->bool{matches!(t,Token::Node(1|2))}
    fn refresh_choices(&mut self){self.refreshes+=1;}
    fn source_answered(&mut self){self.source+=1;}
    fn hand_over(&mut self,_:&Path,_:Asked)->io::Result<Intent>{self.handed+=1;Ok(Intent)}
    fn schedule(&mut self,items:impl IntoIterator<Item=Item>)->Result<(),Refusal>{
        let items=&Vec::from_iter(items)[..];
        let [Item::Result{token:Token::Node(1),result}]=items else{panic!()};
        self.sent.push(result.request);Ok(())
    }
"""
