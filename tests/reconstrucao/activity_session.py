"""AET-249 session authority with synthetic UIDs, providers and private staging."""
import unittest

from .activity_owners import leaf, unit
from .account_choice import part
from .properties_area import METER
from .selecao import ROOT, function
from .constant_modules import pilot


ANDROID = ROOT / "src/subsystems/android"
ACT = ANDROID / "activity"

AUTH = "".join(unit("authority", name).replace("pub(super) fn ", "fn ")
               for name in ("session", "providers", "requests"))
PAGES = (ACT / "authority/pages.rs").read_text()
SHARE = (unit("authority/shared_files").partition("#[cfg(test)]\nmod tests;")[0]
         + leaf("shared_files", "staging") + leaf("shared_files", "acquisition"))
CONFIG = (ACT / "configuration.rs").read_text()


def codec():
    return METER + "mod wire{\n" + (ANDROID / "binder/wire.rs").read_text() + "\n}\nuse wire::{Reader,Writer};\n"


SESSION = r"""
use std::{cell::RefCell,io};
const CHANGED:&str="changed";
#[derive(PartialEq,Eq,Debug,Copy,Clone)]
enum State{Attached,Destroyed,Lost}
struct App{failed:Vec<u32>,forgot:RefCell<Vec<(u32,bool)>>,watched:RefCell<Vec<u32>>}
impl App{
    fn forget(&self,h:u32,d:bool)->io::Result<()>{
        self.forgot.borrow_mut().push((h,d));
        if self.failed.contains(&h){return Err(io::Error::from_raw_os_error(h as i32))}
        Ok(())
    }
    fn watch(&self,h:u32)->io::Result<()>{
        if h==22{return Err(io::ErrorKind::BrokenPipe.into())}
        self.watched.borrow_mut().push(h);Ok(())
    }
}
struct DisplayManager;
struct Facades;
impl DisplayManager{fn release(&mut self)->io::Result<()>{Err(io::Error::from_raw_os_error(60))}}
impl Facades{fn release(&mut self)->io::Result<()>{Err(io::Error::from_raw_os_error(61))}}
struct Child;
impl Child{fn close(&mut self,_:&App){}}
struct Start{pid:u32,start_seq:i64,bind:(),pages:Option<Pages>}
#[derive(Debug)]struct DrainedActivity{pid:u32,sequence:i64}
struct Owner<'a>{app:&'a App,providers:Vec<(usize,u32)>,thread:Option<u32>,start:Start,
    state:State,display:Option<DisplayManager>,facades:Option<Facades>,neighbors:Child,
    services:Child,companions:Child,providers_published:bool}
struct Pages{app:Option<u32>}
impl Pages{fn end(&mut self)->Option<u32>{self.app.take()}}
fn app(failed:Vec<u32>)->App{App{failed,forgot:RefCell::default(),watched:RefCell::default()}}
impl<'a> Owner<'a>{
    fn new(app:&'a App)->Self{Self{app,providers:vec![],thread:Some(10),
        start:Start{pid:42,start_seq:17,bind:(),pages:None},
        state:State::Destroyed,display:None,facades:None,neighbors:Child,services:Child,
        companions:Child,providers_published:false}}
    fn ends_app(&self)->bool{false}
""" + part(AUTH, "    fn release_thread(", "\n    }") + "\n    }\n" + part(
    AUTH, "    fn drained(", "    fn send(&mut self, code:"
) + "\n}\n"


class ActivitySession(unittest.TestCase):
    def test_publication(self):
        pilot(codec() + r"""
use std::io;
struct FixturePrincipal;
impl FixturePrincipal{fn matches_visual_context(s:&[u8])->bool{s==b"visual"}}
struct BindApplication{providers:Vec<Provider>}
struct Provider(i32);
impl Provider{fn write_to(&self,w:&mut Writer){w.i32(self.0);}}
struct Call<'a>{security_context:&'a[u8],objects:&'a[u64]}
const EX_SECURITY:i32=-1;
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(s:&str)->Refusal{Refusal::Exception(-7,s.into())}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(-2,String::new())}
""" + function(AUTH, "finish") + function(AUTH, "published_providers") + r"""
fn main(){
    let bind=BindApplication{providers:(0..8).map(Provider).collect()};
    let mut w=Writer::default();let mut offsets=vec![];
    w.handle(&mut offsets,10);w.i32(8);
    for i in 0..8{
        w.i32(1).i32(i);w.handle(&mut offsets,20+i as u32);
        w.null_binder();w.i32(1).i32(0);
    }
    let read=|bytes:&[u8],objects:&[u64],ctx:&[u8],thread|{
        published_providers(&bind,thread,&Call{security_context:ctx,objects},&mut Reader::with_objects(bytes,objects))
    };
    let valid=|b:&[u8]| read(b,&offsets,b"visual",10);
    let (ok,cost)=measured(||valid(&w.bytes));
    assert_eq!(ok.unwrap(),(20..28).collect::<Vec<_>>());
    assert!(read(&w.bytes,&offsets,b"other",10).is_err());
    assert!(read(&w.bytes,&offsets,b"visual",11).is_err());
    for id in [0u32,10,20]{
        let mut bytes=w.bytes.clone();let at=offsets[2] as usize+8;
        bytes[at..at+4].copy_from_slice(&id.to_le_bytes());
        assert!(matches!(valid(&bytes),Err(Refusal::Exception(-1,_))));
    }
    let mut wrong=offsets.clone();wrong.swap(1,2);
    assert!(matches!(read(&w.bytes,&wrong,b"visual",10),Err(Refusal::Exception(-1,_))));
    assert!(read(&w.bytes,&offsets[..8],b"visual",10).is_err());
    for n in 0..w.bytes.len(){assert!(valid(&w.bytes[..n]).is_err())}
    for at in [28,36,w.bytes.len()-4]{
        let mut bad=w.bytes.clone();bad[at]^=1;assert!(valid(&bad).is_err());
    }
    w.bytes.push(0);assert!(matches!(valid(&w.bytes),Err(Refusal::Exception(-2,_))));
    println!("eight providers {cost:?}");assert_eq!(cost,(3,0));
}
""")

    def test_drain(self):
        pilot(SESSION + function_impl(AUTH, "impl DrainedActivity {") + r"""
fn main(){
    let mut attempts=vec![];
    for (errors,expected) in [(vec![21,22,10],21),(vec![22,10],22),(vec![10],10),(vec![],60)]{
        let app=app(errors);
        let mut o=Owner::new(&app);o.display=Some(DisplayManager);o.facades=Some(Facades);
        o.providers=vec![(0,21),(2,22),(3,23)];
        assert_eq!(o.drained().unwrap_err().raw_os_error(),Some(expected));
        attempts.push(app.forgot.into_inner());
    }
    let app=app(vec![]);let mut o=Owner::new(&app);o.thread=None;
    let d=o.drained().unwrap();
    assert!(d.matches(42,17));assert!(!d.matches(41,17));assert!(!d.matches(42,18));
    assert!(!DrainedActivity{pid:42,sequence:0}.matches(42,0));
    assert!(!DrainedActivity{pid:42,sequence:-1}.matches(42,u64::MAX));
    assert!(DrainedActivity{pid:42,sequence:i64::MAX}.matches(42,i64::MAX as u64));
    assert!(app.forgot.borrow().is_empty());
    println!("attempts {attempts:?}");
    for seen in attempts{assert_eq!(seen,[(21,false),(22,false),(23,false),(10,false)]);}
}
""")

    def test_web(self):
        methods = part(PAGES, "    fn web_update(", "    fn web_attach(")
        pilot(codec() + r"""
use std::io;
const NODE:u64=11;const GET_PACKAGE_INFO:u32=3;
mod android{pub mod package{pub mod authority{pub const DESCRIPTOR:&str="pm";}}}
mod provider{pub const PACKAGE:&str="web";}
#[derive(Copy,Clone)]struct Call<'a>{node:u64,code:u32,objects:&'a[u64],parcel:&'a[u8],uid:u32}
struct Others(bool);
impl Others{fn web_provider(&self)->io::Result<Option<u32>>{Ok(self.0.then_some(9))}}
struct Packages{reply:Writer,admitted:usize,question:Writer}
impl Packages{
    fn admit(&mut self,id:u32){assert_eq!(id,9);self.admitted+=1}
    fn answer(&mut self,c:&Call<'_>)->Writer{
        assert_eq!((c.uid,c.node,c.code),(42,NODE,GET_PACKAGE_INFO));
        assert_eq!(c.parcel,self.question.bytes);assert!(c.objects.is_empty());
        std::mem::take(&mut self.reply)
    }
}
struct Start{others:Option<Others>,packages:Option<Packages>}
struct Owner{start:Start}
""" + part(PAGES, "const NOTIFY_RELRO_CREATION_COMPLETED", "pub(super) const ADD_PACKAGE_DEPENDENCY").rsplit("///",1)[0] + "\nimpl Owner{\n" + methods + r"""
}
fn main(){
    let mut costs=vec![];
    for code in [GET_CURRENT_PACKAGE_NAME,GET_CURRENT_PACKAGE,WAIT_FOR_AND_GET_PROVIDER]{
        let c=Call{uid:42,code,node:0,objects:&[],parcel:&[]};
        let mut answer=Writer::default();answer.i32(0).i32(1).i32(7);
        let mut question=Writer::default();
        question.interface("pm").string("web").i64(0x4c0).i32(0);
        let mut o=Owner{start:Start{others:Some(Others(true)),packages:Some(Packages{reply:answer,admitted:0,question})}};
        let mut reply=Writer{bytes:Vec::with_capacity(256)};
        let (out,cost)=measured(||o.web_update(&c,&mut reply));out.unwrap();costs.push(cost);
        let mut expected=Writer::default();expected.i32(0);
        match code{
            GET_CURRENT_PACKAGE_NAME=>{expected.string("web");}
            GET_CURRENT_PACKAGE=>{expected.i32(1).i32(7);}
            _=>{expected.i32(1).i32(1).i32(7).i32(0);}
        }
        assert_eq!(reply.bytes,expected.bytes);
        for bytes in [vec![],vec![1;8],vec![0;8]]{
            o.start.packages.as_mut().unwrap().reply.bytes=bytes;
            assert!(o.web_update(&c,&mut Writer::default()).is_err());
        }
        o.start.others=Some(Others(false));
        let mut none=Writer::default();o.web_update(&c,&mut none).unwrap();
        let mut expected=Writer::default();expected.i32(0);
        match code{
            GET_CURRENT_PACKAGE_NAME=>{expected.i32(-1);}
            GET_CURRENT_PACKAGE=>{expected.i32(0);}
            _=>{expected.i32(1).i32(0).i32(4);}
        }
        assert_eq!(none.bytes,expected.bytes);
        assert_eq!(o.start.packages.unwrap().admitted,4);
    }
    println!("web package {costs:?}");assert!(costs.iter().all(|c|c.0==1));
}
""")

    def test_buffers(self):
        # Only count allocations the size of the staging buffer. Separate files
        # and a bounded private parent keep the fixture out of the system inbox.
        meter = METER.replace("ALLOC.fetch_add(1, Relaxed);", "if layout.size()==1<<18{ALLOC.fetch_add(1, Relaxed);}")
        folder = part(SHARE, "use std::{", "fn open_request(")
        folder = folder[:folder.rfind("\n}")] + "\n}\n"
        receive = part(SHARE, "    pub(super) fn receive_files_in(", "    pub(super) fn receive_apk(")
        receive = receive[:receive.rfind("\n    }")] + "\n    }\n"
        pilot(meter + r"""
use crate::core::constants::units::GIB;
mod local{
use std::{fs::File,io,sync::Arc};
mod platforms{pub mod process{
    pub fn entropy(buf:&mut[u8])->std::io::Result<()>{buf.fill(1);Ok(())}
}}
""" + folder.replace("crate::platforms::", "platforms::") + r"""
struct Docs;
impl Docs{fn name(&self,_:&str)->Option<String>{None}}
struct Owner{documents:Docs}
impl Owner{
    fn media(&self)->Docs{Docs}
    fn open_shared(&self,uri:&str)->io::Result<(Arc<File>,Option<String>)>{
        if uri=="bad"{return Err(io::ErrorKind::PermissionDenied.into())}
        File::open(if uri.starts_with("long"){"large"}else{"tiny"}).map(|file|(Arc::new(file),None))
    }
""" + receive + r"""
}
pub fn run(){
    let root=Path::new("stage");std::fs::create_dir(root).unwrap();
    let large=vec![2;(1<<18)+9];std::fs::write("large",&large).unwrap();std::fs::write("tiny",[1]).unwrap();
    let mut o=Owner{documents:Docs};
    let (first,none)=crate::measured(||o.receive_files_in(&["bad".into()],root));
    assert_eq!(first.err().unwrap().kind(),io::ErrorKind::PermissionDenied);
    assert_eq!(none.0,0);assert!(std::fs::read_dir(root).unwrap().next().is_none());
    let uris=["long/A.png","two/A.png","long/%2fA.png"].map(String::from);
    let (out,cost)=crate::measured(||o.receive_files_in(&uris,root));
    let folder=out.unwrap();
    for (name,want) in [("A.png",large.as_slice()),("A 2.png",&[1][..]),("A 3.png",&large)]{
        assert_eq!(std::fs::read(folder.path().join(name)).unwrap(),want)
    }
    let f=File::open("large").unwrap();
    assert_eq!(folder.add("too",&f,10).unwrap_err().kind(),io::ErrorKind::FileTooLarge);
    drop(folder);assert!(std::fs::read_dir(root).unwrap().next().is_none());
    assert!(o.receive_files_in(&["tiny".into(),"bad".into()],root).is_err());
    assert!(std::fs::read_dir(root).unwrap().next().is_none());
    println!("batch buffers {cost:?}");assert_eq!(cost.0,1);
}
}
fn main(){local::run()}
""")

    def test_locales(self):
        method = part(CONFIG, "    pub(crate) fn apply_locales(", "    pub(crate) fn apply_visual_policy(")
        pilot(METER + r"""
use std::io::{self,ErrorKind};
const LAYOUT_DIRECTION:i32=0xc0;
struct Configuration{locales:String,screen_layout:i32}
""" + function(CONFIG,"locale_overlay") + r"""
impl Configuration{
""" + method[:method.rfind("\n    }")] + r"""
    }
}
fn main(){
    let base="en-US,pt-BR,fr-FR,en-US,,,";
    let (s,overlay)=measured(||locale_overlay("ar",base));
    assert_eq!(s,"ar,en-US,pt-BR,fr-FR,en-US");
    assert_eq!(locale_overlay("en-US",base),"en-US,pt-BR,fr-FR");
    let mut config=Configuration{locales:s,screen_layout:0x15};
    let (out,applied)=measured(||config.apply_locales(None,false));
    out.unwrap();assert_eq!(config.locales,"ar,en-US,pt-BR,fr-FR,");assert_eq!(config.screen_layout,0x95);
    for bad in ["en-US,pt-bR","en-US,,pt","xx"]{
        assert_eq!(config.apply_locales(Some(bad),false).unwrap_err().kind(),ErrorKind::Unsupported);
        assert_eq!(config.locales,"ar,en-US,pt-BR,fr-FR,");assert_eq!(config.screen_layout,0x95);
    }
    config.apply_locales(Some("en,ar,en"),false).unwrap();
    assert_eq!(config.locales,"en,ar,");assert_eq!(config.screen_layout,0x55);
    config.apply_locales(Some("en"),true).unwrap();assert_eq!(config.screen_layout,0x95);
    config.apply_locales(Some(""),false).unwrap();assert!(config.locales.is_empty());
    println!("locales {overlay:?} {applied:?}");
    assert_eq!((overlay.1,applied.1),(0,0));
}
""")

    def test_retention(self):
        publication = part(AUTH, "    fn publish_providers(", "\n}")
        neighbor = leaf("neighbors", "links")
        death = part(neighbor, "    pub(super) fn neighbor_died(", "    /// Try again what is due.")
        pilot(SESSION + r"""
struct Reader<'a>(&'a[u32]);
struct Call<'a>(&'a[u8]);
#[derive(Debug)]enum Refusal{Exception(i32,String)}
const EX_ILLEGAL_STATE:i32=-5;
fn out_of_order(_:State)->Refusal{Refusal::Exception(-5,String::new())}
fn published_providers(_:&(),_:u32,_:&Call<'_>,r:&mut Reader<'_>)->Result<Vec<u32>,Refusal>{Ok(r.0.to_vec())}
impl Owner<'_>{
""" + publication + r"""
}
struct Root{root:Option<u32>}
struct Lease{session:u32}
struct Providers{leases:Vec<Lease>,early:Vec<(u32,u32,u32,u32)>}
struct Screens;
impl Screens{fn forget(&mut self,_:u32){}}
struct Neighbors{known:Vec<Root>,screens:Screens,providers:Providers,visitors:Vec<(u32,u32)>}
struct Remote<'a>{neighbors:Neighbors,app:&'a App}
impl Remote<'_>{
    fn lost(&mut self,at:usize){self.neighbors.known.remove(at);}
    fn provider_died(&mut self,_:u32){}
    fn forget_early(&mut self,_:u32,_:bool){}
    fn forget_waiting(&mut self,_:u32,_:Option<u32>){}
    fn drop_links(&mut self,_:u32,_:bool){}
""" + death.replace("pub(super) ","") + r"""
}
fn main(){
    let app=app(vec![]);
    let mut o=Owner::new(&app);o.state=State::Attached;
    o.start.pages=Some(Pages{app:Some(33)});app.watch(33).unwrap();
    assert!(o.publish_providers(&Call(b""),&mut Reader(&[21,22])).is_err());
    assert_eq!(o.providers,[(0,21)]);assert!(!o.providers_published);
    o.state=State::Destroyed;o.drained().unwrap();
    assert_eq!(*app.forgot.borrow(),[(21,false),(10,false)]);
    let mut peer=Remote{app:&app,neighbors:Neighbors{known:vec![Root{root:Some(42)}],
        screens:Screens,visitors:vec![],providers:Providers{early:vec![],leases:vec![Lease{session:42},Lease{session:43}]}}};
    peer.neighbor_died(43);assert_eq!(peer.neighbors.providers.leases.len(),1);
    peer.neighbor_died(42);assert_eq!(peer.neighbors.providers.leases[0].session,42);
    println!("diagnostic watches {:?}, forget {:?}, root branch skips leases",app.watched.borrow(),app.forgot.borrow());
}
""")


def function_impl(source, header):
    return part(source, header, "\n}") + "\n}\n"
