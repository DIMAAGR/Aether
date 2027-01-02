"""AET-249. Inter-session control, synthetic identities and no real peer."""
import re
import unittest

from .activity_owners import leaf, unit
from .account_choice import counter, part
from .properties_area import METER
from .selecao import ROOT, function
from .constant_modules import pilot
from .strict_bool import strict_reader
from .wire_text import HARNESS


AUTH = ROOT / "src/subsystems/android/activity/authority"
SOURCE = leaf("neighbors", "links")
PROVIDERS = unit("authority/neighbors/providers")
ACQUISITION = leaf("neighbors/providers", "acquisition").replace("pub(in super::super::super)", "pub(in super::super)")
PATHS = leaf("neighbors/providers", "paths").replace("pub(in super::super::super)", "pub(in super::super)")


def run(body):
    pilot(METER + "\nuse crate::core::constants::android::content as content_types;\n" + body)


def wire(body):
    codec = (AUTH.parent.parent / "binder/wire.rs").read_text()
    codec = counter(codec, "pub(crate) fn interface(&mut self, descriptor: &str) -> &mut Self {", "BUILDS")
    pilot(HARNESS.split("const VALUES:")[0] + "mod wire{\n" + codec + "\n}\n" + PEERS + "use crate::core::constants::android::content as content_types;\n" + body)


PEERS = r"""
use std::{io,cell::RefCell};
static BUILDS:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
const LINK:&str="local";
const CHANGED:u32=1;const PROVIDED:u32=2;const UNPROVIDE:u32=3;
const ACTIVITY_MANAGER_NODE:u64=7;
struct Parcel{bytes:Vec<u8>}
impl Parcel{
    fn new(bytes:Vec<u8>,_:Vec<u64>)->Self{Self{bytes}}
}
fn push_binder(w:&mut Writer,offsets:&mut Vec<u64>,n:u64){offsets.push(w.bytes.len() as u64);w.i64(n as i64);}
#[derive(Default)]struct App(RefCell<Vec<(u32,u32,Vec<u8>)>>);
impl App{
    fn send(&self,session:u32,code:u32,p:Parcel)->io::Result<()>{
        self.0.borrow_mut().push((session,code,p.bytes));
        if session==9{Err(io::ErrorKind::BrokenPipe.into())}else{Ok(())}
    }
}
#[derive(Default)]struct Services{release:Vec<u32>}
impl Services{fn release(&mut self,_:&App,h:u32){self.release.push(h)}}
#[derive(Default)]struct Neighbor{root:Option<u32>,uid:u32,wanted:Vec<Wanted>}
#[derive(Default)]struct Wanted{id:u32,provider:Option<u32>,stable:i32,unstable:i32,waiting:Vec<u32>}
struct Lease{session:u32,id:u32}
#[derive(Default)]struct Providers{leases:Vec<Lease>}
#[derive(Default)]struct Neighbors{known:Vec<Neighbor>,visitors:Vec<(u32,u32)>,providers:Providers}
struct Owner<'a>{app:&'a App,neighbors:Neighbors,services:Services,leaves:usize}
impl<'a> Owner<'a>{
    fn new(app:&'a App)->Self{Self{app,neighbors:Neighbors::default(),services:Services::default(),leaves:0}}
    fn leave_neighbor(&mut self,_:usize){self.leaves+=1;}
}
"""


class NeighborAuthority(unittest.TestCase):
    def test_pressure(self):
        methods = part(SOURCE, "    fn leave_when_unused(", "\n}")
        run(r"""
use std::time::{Instant,Duration};
mod platforms{pub mod memory_pressure{
    use crate::*;
    #[derive(Debug,PartialEq,Clone,Copy)]
    pub enum PressureLevel{Normal,Warning,Critical}
    impl PressureLevel{pub fn current()->std::io::Result<Self>{
        READS.fetch_add(1,Relaxed);match LEVEL.load(Relaxed){
            0=>Ok(Self::Normal),1=>Ok(Self::Warning),2=>Ok(Self::Critical),_=>Err(std::io::ErrorKind::Other.into())
        }
    }}
}}
static READS:AtomicUsize=AtomicUsize::new(0);
static LEVEL:AtomicUsize=AtomicUsize::new(1);
const ARRIVAL:Duration=Duration::from_secs(60);const LINGER:Duration=Duration::from_secs(5);
#[derive(PartialEq)]enum State{Resumed,Attached,Destroyed}
struct Services(bool);impl Services{fn in_use(&self)->bool{self.0}}
struct Providers{leases:Vec<()>}
struct Neighbors{providers:Providers,screens:Vec<()>,unused:Option<Instant>,attended:bool}
struct Start{background:bool}
struct Owner{start:Start,neighbors:Neighbors,services:Services,state:State,sleep:bool,others:bool}
mod fragment{use super::*;
impl Owner{
    fn asleep(&self)->bool{self.sleep}
    fn others_wait(&self)->bool{self.others}
""" + methods.replace("    fn leave_when_unused(", "    pub(super) fn leave_when_unused(") + r"""
}}
fn main(){
    let mut o=Owner{start:Start{background:false},services:Services(false),state:State::Resumed,sleep:false,
        others:false,neighbors:Neighbors{providers:Providers{leases:vec![]},screens:vec![],unused:None,attended:false}};
    let t=Instant::now();
    assert_eq!(o.leave_when_unused(t),None);o.start.background=true;
    assert_eq!(o.leave_when_unused(t),None);o.state=State::Attached;
    assert_eq!(o.leave_when_unused(t),Some(t+ARRIVAL));
    o.neighbors.attended=true;
    for i in 0..4{
        o.services.0=i==0;o.others=i==1;
        o.neighbors.screens.resize(usize::from(i==2),());
        o.neighbors.providers.leases.resize(usize::from(i==3),());
        assert_eq!(o.leave_when_unused(t),None);assert!(o.neighbors.unused.is_none());
    }
    let skipped=READS.swap(0,Relaxed);
    o.neighbors.providers.leases.clear();LEVEL.store(3,Relaxed);
    assert_eq!(o.leave_when_unused(t),Some(t+LINGER));
    LEVEL.store(0,Relaxed);
    assert_eq!(o.leave_when_unused(t+Duration::from_secs(1)),Some(t+LINGER));
    o.state=State::Resumed;o.sleep=true;LEVEL.store(2,Relaxed);
    assert_eq!(o.leave_when_unused(t),Some(t));assert!(o.state==State::Destroyed);
    assert_eq!(READS.load(Relaxed),3);
    println!("unnecessary pressure calls {skipped}");assert_eq!(skipped,0);
}
""")

    def test_changes(self):
        src = (AUTH / "neighbors/changes.rs").read_text()
        methods = part(src, "    pub(in super::super) fn tell_neighbors(", "    pub(super) fn told_of_change")
        wire(r"""
const MAX_NEWS:usize=256<<10;
struct Call<'a>(&'a str);
struct Notice{flags:i32,uris:Vec<String>}
impl Notice{fn read(c:&Call<'_>)->io::Result<Self>{
    READS.fetch_add(1,Relaxed);Ok(Self{flags:17,uris:vec![c.0.into()]})
}}
impl Owner<'_>{
""" + methods.replace("pub(in super::super) ", "") + r"""
}
fn main(){
    let app=App::default();let mut o=Owner::new(&app);
    o.neighbors.known.push(Neighbor{uid:7,..Default::default()});
    let call=Call("row-🙂");
    o.tell_neighbors(&call);let none=READS.load(Relaxed);
    o.neighbors.known.extend([(3,9),(4,10)].map(|(uid,root)|Neighbor{uid,root:Some(root),..Default::default()}));
    o.neighbors.visitors=vec![(3,11),(2,12),(4,13)];
    o.tell_neighbors(&call);
    let builds=BUILDS.load(Relaxed);
    let mut expect=Writer::default();expect.interface(LINK).i32(17).i32(1).string8(Some(call.0));
    assert_eq!(app.0.borrow().iter().map(|e|e.0).collect::<Vec<_>>(),[9,10,12]);
    assert!(app.0.borrow().iter().all(|e|e.1==CHANGED&&e.2==expect.bytes));
    app.0.borrow_mut().clear();
    o.tell_change(Some(3),17,&[call.0.into()]);
    assert_eq!(app.0.borrow().iter().map(|e|e.0).collect::<Vec<_>>(),[10,12]);
    app.0.borrow_mut().clear();o.tell_change(None,17,&["a".repeat(MAX_NEWS)]);
    assert!(app.0.borrow().is_empty());
    println!("idle reads {none} builds {builds}");assert_eq!((none,builds),(0,1));
}
""")

    def test_refs(self):
        leave = part(ACQUISITION, "    fn leave_provider(", "    /// The other app is gone")
        count = part(ACQUISITION, "    fn count(", "    /// \x60ContentProviderHolder")
        wire("impl Wanted{\n" + count + "}\nimpl Owner<'_>{\n" + leave + r"""
}
fn main(){
    let app=App::default();let mut o=Owner::new(&app);
    let mut w=Wanted{provider:Some(44),id:7,..Default::default()};
    for kind in [true,false]{w.count(kind,i32::MAX);w.count(kind,1);}
    assert_eq!((w.stable,w.unstable),(i32::MAX,i32::MAX));
    o.neighbors.known.push(Neighbor{root:Some(81),wanted:vec![w],..Default::default()});
    for kind in [true,false]{
        o.leave_provider(0,0);
        assert!(o.services.release.is_empty()&&app.0.borrow().is_empty());
        o.neighbors.known[0].wanted[0].count(kind,i32::MIN);
    }
    o.neighbors.known[0].wanted[0].waiting.push(9);o.leave_provider(0,0);assert_eq!(o.leaves,0);
    o.neighbors.known[0].wanted[0].waiting.clear();o.leave_provider(0,0);
    assert_eq!(o.leaves,1);assert_eq!(o.services.release,[44]);
    assert_eq!(app.0.borrow().len(),1);assert_eq!(app.0.borrow()[0].1,UNPROVIDE);
}
""")

    def test_orphan(self):
        settle = part(ACQUISITION, "    pub(in super::super) fn settle_provider(", "    pub(super) fn unprovide(")
        wire("impl Owner<'_>{\n" + settle.replace("pub(in super::super) ", "") + r"""
}
fn main(){
    let app=App::default();let mut o=Owner::new(&app);
    o.settle_provider(9,71,None);assert_eq!(o.services.release,[9]);
    o.settle_provider(9,72,Some(42));o.settle_provider(10,73,Some(43));
    assert_eq!(o.services.release,[9]);
    let leases=&o.neighbors.providers.leases;
    assert_eq!(leases.iter().map(|l|(l.session,l.id)).collect::<Vec<_>>(),[(9,72),(10,73)]);
    println!("diagnostic leases after failed and successful sends {}",leases.len());
}
""")

    def test_mime(self):
        mime = function((AUTH / "provider.rs").read_text(), "mime")
        # Independent catalog, including aliases. The fixture does not derive
        # the expected type from the implementation being measured.
        run("use std::path::Path;\nuse std::os::unix::ffi::OsStrExt;\n" + mime.replace("pub(super)", "") + r"""
fn main(){
    let mut total=0;
    for (extensions,kind) in [
        ("txt text log conf ini","text/plain"),("md markdown","text/markdown"),("htm html","text/html"),
        ("csv","text/csv"),("ics","text/calendar"),("vcf","text/x-vcard"),("xml","text/xml"),
        ("json","application/json"),("pdf","application/pdf"),("zip","application/zip"),
        ("png","image/png"),("jpg jpeg","image/jpeg"),("gif","image/gif"),("webp","image/webp"),
        ("bmp","image/x-ms-bmp"),("heic","image/heic"),("heif","image/heif"),("avif","image/avif"),
        ("dng","image/x-adobe-dng"),("svg","image/svg+xml"),("mp3","audio/mpeg"),("m4a","audio/mp4"),
        ("ogg opus","audio/ogg"),("flac","audio/flac"),("aac","audio/aac"),("wav","audio/x-wav"),
        ("mp4 m4v","video/mp4"),("webm","video/webm"),("mkv","video/x-matroska"),("3gp","video/3gpp"),
        ("mov","video/quicktime"),("avi","video/avi"),("apk","application/vnd.android.package-archive"),
        ("bin pngpngpng é","application/octet-stream"),
    ]{
        for ext in extensions.split(' '){
            for path in [format!("X.{ext}"),format!("X.{}",ext.to_ascii_uppercase())]{
                let (value,cost)=measured(||mime(Path::new(&path)));
                assert_eq!(value,kind);total+=cost.0;
            }
        }
    }
    for path in [Path::new(".mp3"),Path::new("x"),Path::new(std::ffi::OsStr::from_bytes(b"x.\xff"))]{
        assert_eq!(mime(path),"application/octet-stream");
    }
    println!("catalog allocations {total}");assert_eq!(total,0);
}
""")

    def test_grants(self):
        helpers = part(PATHS, "pub(super) fn authority_of(", "impl<A: App>")
        helpers = counter(helpers, "fn path_of(uri: &str) -> &str {", "PATHS")
        methods = part(PATHS, "    fn grant(", "\n}")
        run(r"""
use std::{io,cell::RefCell};
const EX_SECURITY:i32=-1;const MODES:i32=3;const PREFIX:i32=128;
const PERSISTABLE:i32=64;const MAX_GRANTS:usize=3;
static PATHS:AtomicUsize=AtomicUsize::new(0);
thread_local!{static CALLS:RefCell<Vec<&'static str>>=RefCell::new(Vec::new());}
fn event(name:&'static str){CALLS.with(|v|v.borrow_mut().push(name))}
mod provider{pub const READ:i32=1;pub const WRITE:i32=2;}
struct Pattern(&'static str);
impl Pattern{fn accepts(&self,s:&str)->bool{event(self.0);self.0==s}}
struct PathPermission{pattern:Pattern,read:Option<String>,write:Option<String>}
struct Component{exported:bool}
struct ProviderInfo{component:Component,read_permission:Option<String>,write_permission:Option<String>,
    path_permissions:Option<Vec<PathPermission>>,authority:Option<String>,force_uri_permissions:bool,
    grant_uri_permissions:bool,uri_permission_patterns:Option<Vec<Pattern>>}
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(s:impl Into<String>)->Refusal{Refusal::Exception(-7,s.into())}
struct Packages;
impl Packages{
    fn declared_provider(&self,_:&(),authority:&str)->io::Result<Option<ProviderInfo>>{
        event("declare");
        Ok((authority=="demo").then(||ProviderInfo{component:Component{exported:true},
            read_permission:Some("protected".into()),write_permission:Some("protected".into()),
            path_permissions:None,authority:Some("demo".into()),force_uri_permissions:false,
            grant_uri_permissions:false,uri_permission_patterns:Some(vec![Pattern("/x"),Pattern("/dir"),Pattern("/last")])}))
    }
}
struct Others;
impl Others{
    fn provider(&self,_:&str,_:&dyn Fn(&str)->bool)->io::Result<Option<()>>{event("external");Ok(Some(()))}
    fn uid_of_any(&self,p:&str)->io::Result<Option<u32>>{event("uid");Ok((p=="app").then_some(8))}
    fn package(&self,u:u32)->Option<String>{(u==8).then(||"app".into())}
    fn admits(&mut self,u:u32,p:Option<&str>)->bool{event("admit");assert_eq!(u,8);assert_eq!(p,Some("protected"));false}
}
struct Bind{info:(),package_name:String}
struct Start{packages:Option<Packages>,others:Option<Others>,bind:Bind}
struct Providers{grants:Vec<Grant>}
struct Neighbors{providers:Providers}
struct Owner{start:Start,neighbors:Neighbors}
""" + part(PROVIDERS, "struct Grant {", "#[derive(Default)]") + helpers.replace("pub(in super::super) ", "").replace("pub(super) ", "") + "\nimpl Owner{\n" + methods + r"""
}
fn main(){
    let mut o=Owner{start:Start{packages:Some(Packages),others:Some(Others),bind:Bind{info:(),package_name:"owner".into()}},
        neighbors:Neighbors{providers:Providers{grants:vec![]}}};
    let uri="content://demo/dir";
    o.grant("app".into(),uri.into(),1|PREFIX).unwrap();
    let accepted=PATHS.swap(0,Relaxed);
    CALLS.with(|v|{assert_eq!(*v.borrow(),["declare","uid","admit","/x","/dir"]);v.borrow_mut().clear()});
    assert!(matches!(o.grant("app".into(),"content://demo/out?ignore#frag".into(),1),
        Err(Refusal::Exception(EX_SECURITY,_))));
    let denied=PATHS.load(Relaxed);
    CALLS.with(|v|assert_eq!(*v.borrow(),["declare","uid","admit","/x","/dir","/last"]));
    assert!(matches!(o.grant("app".into(),"content://other/out".into(),1),Err(Refusal::Exception(EX_SECURITY,_))));
    assert!(matches!(o.grant("app".into(),"bad".into(),1),Err(Refusal::Exception(EX_SECURITY,_))));
    assert_eq!(o.neighbors.providers.grants.len(),1);
    assert!(o.granted(8,"content://demo/dir/a",1));assert!(!o.granted(8,"content://demo/directory/a",1));
    assert!(!o.granted(9,uri,1));assert!(!o.granted(8,uri,3));assert!(!o.granted(8,uri,0));
    o.grant("app".into(),uri.into(),2|PREFIX).unwrap();
    assert!(o.granted(8,uri,3));o.revoke(Some("else"),uri,3);assert!(o.granted(8,uri,3));
    let (_,cost)=measured(||o.revoke(Some("app"),uri,1));
    assert!(!o.granted(8,uri,1));assert!(o.granted(8,uri,2));
    o.revoke(None,uri,3);assert!(o.neighbors.providers.grants.is_empty());
    println!("path calls {accepted} {denied}, revoke {cost:?}");assert_eq!((accepted,denied,cost.0),(1,1,0));
}
""")

    def test_screen(self):
        screens = (AUTH / "neighbors/screens.rs").read_text()
        opened = part(screens, "    fn open_there(", "    pub(super) fn ask_screen(")
        done = part(screens, "    pub(super) fn screen_done(", "    /// The user is back.")
        self.assertEqual(done.count("wanted.id == id"), 1)
        done = done.replace("wanted.id == id", "same(wanted.id,id)")
        met_body = part(screens, "        // " + chr(96) + "ActivityRecord.getFilteredReferrer", "        Ok((launch, (wants")
        declarations = part(screens, "const MAX_SCREENS:", "/// A screen of this app")
        run(r"""
use std::io;
const START_ABORTED:i32=-2;const START_CLASS_NOT_FOUND:i32=-1;
const NEW_TASK:i32=4;const EX_SECURITY:i32=-1;
static IDS:AtomicUsize=AtomicUsize::new(0);
fn same(a:u32,b:u32)->bool{IDS.fetch_add(1,Relaxed);a==b}
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(s:impl Into<String>)->Refusal{Refusal::Exception(-9,s.into())}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(-3,String::new())}
fn finish(r:&Reader<'_>)->Result<(),Refusal>{
    if r.0.is_empty(){Ok(())}else{Err(malformed(InvalidData.into()))}
}
struct Reader<'a>(&'a[i32]);
""" + strict_reader() + r"""
impl Reader<'_>{fn i32(&mut self)->io::Result<i32>{
    let (n,rest)=self.0.split_first().unwrap();self.0=rest;Ok(*n)
}}
struct Call<'a>{uid:u32,objects:&'a[u64]}
struct Intent{component:Option<(String,String)>,flags:i32,clip:Option<()>}
impl Intent{fn read_activity(_:&mut Reader<'_>)->io::Result<Self>{unreachable!()}}
type Token=u64;
struct Others{visible:bool,allow:bool,queries:usize}
impl Others{
    fn uid(&self,_:&str)->io::Result<Option<u32>>{Ok(self.visible.then_some(71))}
    fn uid_of_any(&self,_:&str)->io::Result<Option<u32>>{Ok(Some(71))}
    fn activity(&mut self,p:&str,c:&str,_:&())->io::Result<Option<Result<(),String>>>{
        assert_eq!((p,c),("app","C"));self.queries+=1;
        Ok(Some(if self.allow{Ok(())}else{Err("no".into())}))
    }
}
fn holds(_:&(),_:u32){}
struct Item{name:Option<String>}
struct Component{item:Item}
struct Info{component:Component}
struct Launch{info:Info}
struct Start{others:Option<Others>,permissions:(),uid:u32,launch:Launch}
struct Neighbor{uid:u32,root:Option<u32>,screens:Vec<Wanted>}
struct Screens{issued:u32,met:Met}
#[derive(Default)]struct Met(Vec<u32>);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
impl Met{
    fn contains(&self,v:&u32)->bool{LOOKUPS.fetch_add(1,Relaxed);self.0.contains(v)}
    fn push(&mut self,v:u32){self.0.push(v)}
}
impl Others{fn sees(&mut self,_:&str)->bool{self.queries+=1;self.visible}}
struct Referrer{referrer:Option<String>}
struct Neighbors{known:Vec<Neighbor>,screens:Screens}
struct Owner{start:Start,neighbors:Neighbors,held:usize,events:Vec<u32>}
""" + declarations.replace("pub(super) ", "") + r"""
impl Owner{
    fn keep_extras(&mut self,_:&mut Intent)->Result<(),Refusal>{self.held+=1;Ok(())}
    fn strange_extras(&self,_:&Intent,_:usize)->bool{false}
    fn token(&self)->Token{7}
    fn deliver(&mut self,_:Token,_:i32,_:i32,_:Option<Intent>)->Result<(),Refusal>{self.events.push(1);Ok(())}
    fn neighbor(&mut self,p:String,u:u32)->Result<usize,Refusal>{assert_eq!(p,"app");assert_eq!(u,71);Ok(1)}
    fn reach(&self,_:usize){unreachable!()}
    fn ask_screen(&mut self,at:usize,_:usize){assert_eq!(at,1);self.events.push(2)}
    fn leave_neighbor(&mut self,at:usize){assert_eq!(at,1);self.events.push(3)}
    fn screen_left(&mut self,w:Wanted,code:i32,_:Option<Intent>){
        assert_eq!(w.hears,Hears::Nobody);assert_eq!(code,-1);self.events.push(4)
    }
    fn referrer(&mut self,call:&Call<'_>,met:bool)->Option<String>{
        let package=String::from("peer");let mut launch=Referrer{referrer:None};
""" + met_body + r"""
        launch.referrer
    }
""" + opened + done.replace("pub(super) ", "") + r"""
}
fn main(){
    let mut o=Owner{start:Start{others:Some(Others{visible:false,allow:false,queries:0}),
        permissions:(),uid:1,launch:Launch{info:Info{component:Component{item:Item{name:Some("Sender".into())}}}}},
        neighbors:Neighbors{known:[70,71].map(|uid|Neighbor{uid,root:Some(1),screens:vec![]}).into(),
            screens:Screens{issued:0,met:Met::default()}},held:0,events:vec![]};
    let intent=||Intent{component:Some(("app".into(),"C".into())),flags:NEW_TASK,clip:None};
    // Keep lazy stderr initialization out of the component allocation count.
    eprintln!("starting hidden-component measurement");
    let first=intent();
    let (out,cost)=measured(||o.open_there(first,Hears::Nobody));
    assert_eq!(out.unwrap(),START_CLASS_NOT_FOUND);
    assert_eq!(o.start.others.as_ref().unwrap().queries,0);
    o.start.others.as_mut().unwrap().visible=true;
    assert!(matches!(o.open_there(intent(),Hears::Nobody),Err(Refusal::Exception(EX_SECURITY,_))));
    assert_eq!(o.held,0);assert!(o.events.is_empty());
    o.start.others.as_mut().unwrap().allow=true;
    assert_eq!(o.open_there(intent(),Hears::Activity(1)).unwrap(),0);
    let w=Wanted{id:1,token:3,hears:Hears::Nobody,class:String::new(),intent:intent(),opened:false};
    o.neighbors.known[0].screens.push(w);
    let call=Call{uid:71,objects:&[]};
    assert!(o.screen_done(&call,&mut Reader(&[1,-1,0,0])).is_err());
    assert_eq!(o.events,[1,2]);
    o.screen_done(&call,&mut Reader(&[1,-1,0])).unwrap();
    o.screen_done(&call,&mut Reader(&[1,-1,0])).unwrap();
    assert_eq!(o.events,[1,2,3,4]);assert_eq!(o.neighbors.known[0].screens.len(),1);
    let checks=IDS.load(Relaxed);
    let peer=Call{uid:99,objects:&[]};
    let queries=o.start.others.as_ref().unwrap().queries;
    o.start.others.as_mut().unwrap().visible=false;
    assert_eq!(o.referrer(&call,false),None);
    assert_eq!(o.referrer(&call,false).as_deref(),Some("peer"));
    assert_eq!(o.referrer(&peer,true).as_deref(),Some("peer"));
    assert_eq!(o.start.others.as_ref().unwrap().queries,queries+1);
    assert_eq!(o.neighbors.screens.met.0,[71,99]);
    let lookups=LOOKUPS.load(Relaxed);
    println!("hidden component {cost:?}, ids {checks}, lookups {lookups}");
    assert_eq!((cost.0,checks,lookups),(0,1,3));
}
""")
