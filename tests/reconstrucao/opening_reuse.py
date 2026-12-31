"""AET-248. One opening carries the facts it has already verified."""
import unittest

from .container_source import container_package_source, container_source
from .selecao import ROOT, function, pilot

ACTIVITY = ROOT / "src/core/app/activity"


# Both instrumentation forms run the real operation exactly once. The
# counters below still observe all reads, including retries after a wait.
TIMING = r"""
fn timed<T>(_: &str, work: impl FnOnce() -> T) -> T { work() }
fn timed_result<T, E>(_: &'static str, bytes: u64, work: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    assert_eq!(bytes, 0);
    work()
}
"""


def cut(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at)]


class OpeningReuse(unittest.TestCase):
    def test_resolve(self):
        """An app authenticated by its name is not read a second time."""
        text = (ACTIVITY / "visual/reservation.rs").read_text().replace("pub fn ", "fn ")
        pilot(r"""
use std::{cell::Cell,io};
thread_local!{static READS:Cell<usize>=Cell::default();static STAGE:Cell<usize>=Cell::default();}
#[derive(Clone,Copy,Debug,PartialEq)] struct App(u8);
type AdmittedApp=App;
/// 0 registered, 1 external by name, 2 external by its .aet folder.
fn named(target:&str)->Option<App>{(target=="counter").then_some(App(0))}
fn selection_with_data(target:&str)->io::Result<Option<(App,Option<u8>)>>{
    Ok(match target {
        "counter"=>Some((App(0),None)),
        "com.x"=>{READS.set(READS.get()+1);Some((App(1),Some(7)))}
        "x.aet"=>{READS.set(READS.get()+1);Some((App(2),None))}
        "bad"=>return Err(io::ErrorKind::PermissionDenied.into()),
        _=>None,
    })
}
#[allow(dead_code)]
fn selection(target:&str)->io::Result<Option<App>>{selection_with_data(target).map(|o|o.map(|(a,_)|a))}
fn has_container(app:App)->io::Result<bool>{Ok(app!=App(0)||STAGE.get()>0)}
mod container {use super::*;
    pub fn admitted_bytes(_:App)->io::Result<Vec<u8>>{
        READS.set(READS.get()+1);
        if STAGE.get()==2 {return Err(io::ErrorKind::InvalidData.into())}
        Ok(vec![])
    }
}
fn resolve_installed(app:App)->io::Result<String>{Ok(format!("{app:?}"))}
""" + function(text, "resolve_visual") + r"""
fn main(){
    let run=|stage,target|{READS.set(0);STAGE.set(stage);(resolve_visual(target).map_err(|e|e.kind()),READS.get())};
    assert_eq!(run(0,"counter"),(Ok("App(0)".into()),0));
    assert_eq!(run(1,"counter"),(Ok("App(0)".into()),1));
    assert_eq!(run(2,"counter"),(Err(io::ErrorKind::InvalidData),1));
    // A folder authorizes nothing, so its installation is still read.
    assert_eq!(run(1,"x.aet"),(Ok("App(2)".into()),2));
    assert_eq!(run(2,"x.aet"),(Err(io::ErrorKind::InvalidData),2));
    assert_eq!(run(0,"none"),(Err(io::ErrorKind::InvalidInput),0));
    assert_eq!(run(0,"bad"),(Err(io::ErrorKind::PermissionDenied),0));
    assert_eq!(run(1,"com.x"),(Ok("App(1)".into()),1),"authenticated twice");
}""")

    def test_digest(self):
        """The catalog proved the digest of the bytes that it hands over."""
        text = (ACTIVITY / "quickcore/binding.rs").read_text()
        part = cut(text, "    let apk = match preverified {", "    catalog::admit(")
        pilot(r"""
use std::{cell::Cell,io};
thread_local!{static HASHES:Cell<usize>=Cell::default();}
mod shared {pub mod algorithms {pub mod digest {
    #[allow(dead_code)]
    pub fn sha256_hex(_:&[u8])->String{crate::HASHES.set(crate::HASHES.get()+1);"proved".into()}
}}}
struct App;
impl App{#[allow(dead_code)] fn digest(&self)->&'static str{"proved"}}
mod package {
    #[derive(Debug)] pub struct Failure{pub message:&'static str}
    #[derive(Debug,PartialEq)] pub struct Outline(pub String);
    pub fn outline(bytes:&[u8],digest:&str)->Result<Outline,Failure>{
        if bytes.is_empty() {return Err(Failure{message:"empty"})}
        Ok(Outline(digest.into()))
    }
}
#[allow(unused_variables)]
fn parse(app:App,bytes:Vec<u8>,preverified:Option<package::Outline>)->io::Result<package::Outline>{
""" + part + r"""
    Ok(apk)
}
fn main(){
    assert_eq!(parse(App,vec![1],Some(package::Outline("kept".into()))).unwrap().0,"kept");
    assert_eq!(parse(App,vec![1],None).unwrap().0,"proved");
    let refused=parse(App,vec![],None).unwrap_err();
    assert_eq!((refused.kind(),refused.to_string()),(io::ErrorKind::InvalidData,"empty".into()));
    assert_eq!(HASHES.get(),0,"hashed again");
}""")
        # Both suppliers compare the digest with the admitted one first.
        catalog = (ACTIVITY / "catalog.rs").read_text()
        self.assertIn("digest != app.digest()", cut(catalog, "    fn resolve_record(", "\n    }\n"))
        self.assertIn("Entry::resolve(", function((ACTIVITY / "visual/reservation.rs").read_text(), "resolve_locked"))

    def test_lease(self):
        """A held installation is not looked up again to learn that it exists."""
        text = (ACTIVITY / "visual/launch.rs").read_text()
        part = cut(text, "        if preverified.is_none()", "        preverified\n    };")
        pilot(r"""
use std::{cell::Cell,io};
thread_local!{static LOOKUPS:Cell<usize>=Cell::default();static CHECKS:Cell<usize>=Cell::default();}
fn has_container(app:bool)->io::Result<bool>{LOOKUPS.set(LOOKUPS.get()+1);Ok(app)}
fn named(target:&str)->Option<()>{(target=="counter").then_some(())}
""" + TIMING + r"""
mod container {use super::*;pub fn verify_admitted(_:bool)->io::Result<()>{CHECKS.set(CHECKS.get()+1);Ok(())}}
#[allow(unused_variables)]
fn check(app:bool,target:&str,preverified:Option<()>,shared:Option<()>)->io::Result<()>{
""" + part + r"""    Ok(())
}
fn main(){
    let run=|app,target,data:Option<()>,held:Option<()>|{
        LOOKUPS.set(0);CHECKS.set(0);check(app,target,data,held).unwrap();(CHECKS.get(),LOOKUPS.get())};
    assert_eq!(run(true,"com.x",Some(()),Some(())),(0,0));
    assert_eq!(run(true,"x.aet",None,Some(())),(1,0));
    // Registered: without a lease the installation may have appeared since.
    assert_eq!(run(false,"counter",None,None),(0,1));
    assert_eq!(run(true,"counter",None,None),(1,1));
    assert_eq!(run(true,"counter",None,Some(())),(1,0),"looked up again");
}""")

    def test_base_file(self):
        """The open APK follows the same directory walk as the checked one."""
        text = container_source("location").replace("pub(super) ", "").replace("pub fn ", "fn ")
        names = ["located", "apk_parent", "base_file", "has_app", "has_external_by_name"]
        pilot(r"""
use std::{cell::RefCell,fs::File,io::{self,ErrorKind,Read}};
thread_local!{static TRACE:RefCell<Vec<String>> =RefCell::default();}
fn note(s:impl Into<String>){TRACE.with_borrow_mut(|t|t.push(s.into()))}
struct Manifest{base:String}
fn package_name(name:&str)->bool{name.starts_with("com.")}
fn home()->io::Result<()>{Ok(())}
fn root(_:&(),create:bool)->io::Result<()>{assert!(!create);note("root");Ok(())}
fn locate(_:&(),name:&str)->io::Result<File>{
    note("locate");
    match name {"com.gone"=>Err(ErrorKind::NotFound.into()),"com.odd"=>Err(ErrorKind::PermissionDenied.into()),_=>File::open(".")}
}
fn receipt(_:&File,name:&str)->io::Result<Manifest>{
    note("receipt");
    Ok(Manifest{base:if name=="com.new"{"package/g1/base.apk"}else{"package/base.apk"}.into()})
}
mod files {use super::*;
    fn at(dir:&File,name:&[u8])->io::Result<File>{
        use std::os::fd::AsRawFd;
        unsafe extern "C"{fn fchdir(fd:i32)->i32;}
        let here=File::open(".")?;
        assert_eq!(unsafe{fchdir(dir.as_raw_fd())},0);
        let file=File::open(std::str::from_utf8(name).unwrap());
        assert_eq!(unsafe{fchdir(here.as_raw_fd())},0);
        file
    }
    pub fn open_directory(dir:&File,name:&[u8])->io::Result<File>{note(format!("dir {}",String::from_utf8_lossy(name)));at(dir,name)}
    pub fn open(dir:&File,name:&[u8],r:bool,w:bool,c:bool)->io::Result<File>{assert_eq!((r,w,c),(true,false,false));note("open");at(dir,name)}
}
""" + container_package_source() + "\n".join(function(text, n) for n in names) + r"""
fn main(){
    std::fs::create_dir_all("package/g1").unwrap();
    std::fs::write("package/base.apk","old").unwrap();
    std::fs::write("package/g1/base.apk","new").unwrap();
    for (name,body,dirs) in [("com.old","old",1),("com.new","new",2)]{
        let mut seen=String::new();
        base_file(name).unwrap().read_to_string(&mut seen).unwrap();
        assert_eq!(seen,body);
        let trace=TRACE.take();
        assert_eq!(trace.len(),4+dirs);
        assert_eq!(trace[..4],["root","locate","receipt","dir package"]);
    }
    let long=format!("com.{}","a".repeat(227));
    for (name,kind) in [("x",ErrorKind::InvalidInput),(&long,ErrorKind::InvalidInput),("com.gone",ErrorKind::NotFound),("com.odd",ErrorKind::PermissionDenied)]{
        assert_eq!(base_file(name).unwrap_err().kind(),kind);
    }
    TRACE.take();
    for ask in [has_app,has_external_by_name]{
        for name in ["x",&long,"com.gone"]{assert!(!ask(name).unwrap());}
        assert!(ask(&long[..230]).unwrap());
        assert_eq!(ask("com.odd").unwrap_err().kind(),ErrorKind::PermissionDenied);
        assert_eq!(TRACE.take(),["root","locate","root","locate","root","locate"]);
    }
}""")
        # One walk and one lookup remain, each with its production owner.
        self.assertIn("apk_parent(", function(text, "base_file"))
        self.assertNotIn("open_directory(", function(text, "base_file"))
        self.assertNotIn("locate(", function(text, "has_external_by_name"))

    def test_subject(self):
        """Outside the installation, the authenticated mapping is the one copied."""
        text = (ACTIVITY / "visual/launch.rs").read_text()
        part = cut(text, "    let (app, digest, bytes) = match selection", "    authorize(&app, &bytes")
        pilot(r"""
use std::{cell::Cell,io,path::Path};
thread_local!{static READS:Cell<usize>=Cell::default();}
fn read(){READS.set(READS.get()+1)}
fn selection_with_data(target:&str)->io::Result<Option<(u8,Option<(Box<[u8]>,())>)>>{
    Ok(match target {
        "counter"=>Some((0,None)),
        "com.x"=>{read();Some((1,Some((Box::from(*b"mapped"),()))))}
        "bad"=>return Err(io::ErrorKind::PermissionDenied.into()),
        _=>None,
    })
}
fn selection(target:&str)->io::Result<Option<u8>>{selection_with_data(target).map(|o|o.map(|(a,_)|a))}
mod container {pub fn admitted_bytes(app:u8)->std::io::Result<Vec<u8>>{
    super::read();
    Ok(if app==0{b"stored".to_vec()}else{b"mapped".to_vec()})
}}
fn read_source(path:&Path)->io::Result<Vec<u8>>{read();assert_eq!(path,Path::new("a.apk"));Ok(b"file".to_vec())}
fn admitted(_:&[u8],_:&str)->io::Result<u8>{Err(io::ErrorKind::InvalidData.into())}
fn sha256_hex(_:&[u8])->String{"file".into()}
trait Pinned{fn digest(self)->&'static str;}
impl Pinned for u8{fn digest(self)->&'static str{"pinned"}}
fn subject(target:&str)->io::Result<(io::Result<u8>,Vec<u8>)>{
""" + part + r"""
    match app.as_ref() {
        Ok(selected) => assert_eq!(digest.as_ptr(), selected.digest().as_ptr(), "copied pinned digest"),
        Err(_) => assert_eq!(&*digest,"file"),
    }
    Ok((app,bytes))
}
fn main(){
    let run=|target|{READS.set(0);let r=subject(target).map(|(a,b)|(a.ok(),b)).map_err(|e|e.kind());(r,READS.get())};
    assert_eq!(run("counter"),(Ok((Some(0),b"stored".to_vec())),1));
    assert_eq!(run("a.apk"),(Ok((None,b"file".to_vec())),1));
    assert_eq!(run("bad"),(Err(io::ErrorKind::PermissionDenied),0));
    assert_eq!(run("com.x"),(Ok((Some(1),b"mapped".to_vec())),1),"read twice");
}""")

    def test_show(self):
        """The first attempt carries the selection. A wait selects again."""
        show = (ACTIVITY / "visual/control.rs").read_text()
        text = (ACTIVITY / "visual/launch.rs").read_text()
        part = cut(text, "    let (app, preverified) = ", "    external::check_regime(app, regime)?;\n    let shared")
        pilot(r"""
use std::{cell::Cell,io::{self,ErrorKind},time::Duration};
thread_local!{
    static READS:Cell<usize>=Cell::default();
    static OPENED:Cell<Option<(u8,u8)>>=Cell::default();
    static BUSY:Cell<bool>=Cell::default();
    static SHOWN:Cell<bool>=Cell::default();
}
type Regime=();type LaunchLogs=();type Mode=();
#[derive(Clone,Copy)] enum Environment<'a>{Installed,Named(&'a str)}
impl Environment<'_>{fn mode(self,auto:bool){assert!(!auto)}}
enum Window{Interactive(u16)}
enum Request{Show}
struct Ticket;
type Selected=(u8,Option<(u8,())>);
fn selection_with_data(target:&str)->io::Result<Option<Selected>>{
    READS.set(READS.get()+1);
    Ok(match target {
        "bad"=>return Err(ErrorKind::PermissionDenied.into()),
        "none"=>None,
        _=>{let n=READS.get() as u8;Some((1,Some((n,()))))}
    })
}
fn selection(target:&str)->io::Result<Option<u8>>{selection_with_data(target).map(|o|o.map(|(a,_)|a))}
""" + TIMING + r"""
fn installed(_:u8)->io::Result<u8>{Ok(1)}
mod private_files {pub fn open_directory_nofollow(_: &u8)->std::io::Result<u8>{Ok(1)}}
mod session_control {use super::*;pub fn ask(_: &u8,_:Request)->io::Result<bool>{Ok(SHOWN.get())}}
fn end_background(_: &u8)->io::Result<bool>{Ok(true)}
fn launch_installed(target:&str,selected:Option<Selected>)->io::Result<bool>{
""" + part + r"""
    if BUSY.take(){return Err(ErrorKind::WouldBlock.into())}
    OPENED.set(Some((app,preverified.unwrap().0)));Ok(true)
}
fn launch_in(target:&str,_:Environment,_:bool,_:u16,_:(),_:())->io::Result<bool>{launch_installed(target,None)}
fn launch_request(target:&str,selected:Option<Selected>,env:Environment,_:(),hold:Window,_:(),_:())->io::Result<bool>{
    assert!(matches!(env,Environment::Installed)&&matches!(hold,Window::Interactive(3)));
    launch_installed(target,selected)
}
mod control {use super::*;
""" + function(show.replace("pub fn ", "fn ").replace("super::Regime", "Regime"), "open_or_show") + r"""
pub fn run(target:&str,busy:bool,shown:bool)->(Result<bool,ErrorKind>,usize,Option<(u8,u8)>){
    READS.set(0);OPENED.set(None);BUSY.set(busy);SHOWN.set(shown);
    let r=open_or_show(target,3,(),()).map_err(|e|e.kind());
    (r,READS.get(),OPENED.get())
}}
fn main(){
    use control::run;
    assert_eq!(run("com.x",false,true),(Ok(true),1,None));
    assert_eq!(run("none",false,false),(Err(ErrorKind::NotFound),1,None));
    assert_eq!(run("bad",false,false),(Err(ErrorKind::PermissionDenied),1,None));
    // After a wait the installation may have changed, so nothing is reused.
    let waited=run("com.x",true,false);
    assert_eq!(run("com.x",false,false),(Ok(true),1,Some((1,1))),"authenticated twice");
    assert_eq!(waited,(Ok(true),2,Some((1,2))));
}""")
