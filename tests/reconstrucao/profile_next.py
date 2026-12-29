"""Probe the read-only catalog route and a private one-shot profile request."""
import unittest

from .container_source import container_source
from .selecao import ROOT, pilot
from . import volumes


class ProfileNext(unittest.TestCase):
    def test_recorded(self):
        source = volumes.Volumes.catalog_fixture().replace(
            "Ok((vec![],1))",
            """match MODE.get() {
                0 => Ok((vec![],1)),
                1 => Err(io::ErrorKind::NotFound.into()),
                _ => Ok((vec![42],1)),
            }""",
        ).replace("fn same_record(_: &[u8]", "fn same_record(bytes: &[u8]").replace(
            "    true\n}", "    bytes.is_empty()\n}")
        pilot(source + r"""
thread_local! { static MODE:Cell<u8>=const{Cell::new(0)}; }
fn main(){
    let new=|dev|File{dev,reads:Cell::new(0)};
    let dir=new(10);
    let vol=new(10);
    let read=|v:&File|Entry::recorded(&dir,v,AdmittedApp);
    assert!(read(&vol).is_ok());
    assert_eq!(vol.reads.get(),1);
    assert!(matches!(read(&new(11)),Err(e) if e.kind()==DENIED));
    MODE.set(1);
    assert!(matches!(read(&vol),Err(e) if e.kind()==io::ErrorKind::NotFound));
    MODE.set(2);
    assert!(matches!(read(&vol),Err(e) if e.kind()==DENIED));
}
""")

    def test_admin(self):
        probe(r"""
    assert!(profile_next("pkg",Arm(Trace)).is_err());
    assert!(profile_next("path",Status).is_err());
    assert_eq!(ROOMS.get(),0);
    assert_eq!(profile_next("pkg",Status)?,None);
    assert_eq!(profile_next("pkg",Cancel)?,None);
    assert!(!Path::new("profile.lock").exists());
    assert_eq!(profile_next("pkg",Arm(Detailed))?,Some(Detailed));
    assert_eq!(profile_next("pkg",Status)?,Some(Detailed));
    assert_eq!(profile_next("pkg",Arm(Aggregate)).unwrap_err().kind(),io::ErrorKind::AlreadyExists);
    BAD.set(true);
    assert!(profile_next("pkg",Cancel).is_err());
    assert!(Path::new("profile.once").exists());
    BAD.set(false);
    assert_eq!(profile_next("pkg",Cancel)?,None);
    assert_eq!(profile_next("pkg",Status)?,None);
    assert_eq!(CALLS.get(),0);
""")

    def test_once(self):
        probe(r"""
    assert!(run()?);
    assert_eq!(EVENTS.take(),["probe","plain"]);
    assert_eq!(DRAWS.get(),0);
    profile_next("pkg",Arm(Detailed))?;
    EVENTS.take();
    assert!(run()?);
    assert_eq!(EVENTS.take(),["probe","lock","auth","read","clock","remove",
                                "start","observe","dispatch","finish","report"]);
    assert_eq!(DRAWS.get(),1);
    assert!(!Path::new("profile.once").exists());
    assert!(run()?);
    assert_eq!(CALLS.get(),3);
    assert_eq!(EVENTS.take(),["probe","plain"]);
    assert_eq!(fs::read("profile-last.json")?,b"{}");
""")

    def test_failures(self):
        probe(r"""
    for failure in ["resolve", "start", "report", "app"] {
        profile_next("pkg",Arm(Aggregate))?;
        FAULT.set(failure);
        let before=CALLS.get();
        let value=run();
        assert_eq!(CALLS.get(),before+1);
        assert_eq!(value.is_err(),failure=="app");
        FAULT.set("");
        let pending=profile_next("pkg",Status)?;
        if failure=="resolve"{
            assert_eq!(pending,Some(Aggregate));
            profile_next("pkg",Cancel)?;
        }else{assert_eq!(pending,None);}
    }
""")


    def test_eligible(self):
        from .selecao import function
        text = (ROOT / "src/core/app/activity/visual/launch.rs").read_text()
        select = function(text, "profile_request")
        pilot(r"""
use std::{fs::File,io};
struct Held(File);
mod private_files { pub(super) use super::Held; }
enum Window<'a>{Interactive(u16),Measure(&'a ()),Background}
enum LaunchLogs{Off,Full}
struct Opening<'a>{hold:Window<'a>,logs:LaunchLogs,container:bool}
mod profiling {pub struct Ticket;}
mod next_profile {
    use super::*;
    pub enum Request<'a> { Direct(&'a profiling::Ticket,&'a File), Next(&'a File) }
}
""" + select + r"""
fn main(){
    use next_profile::Request::*;
    let shared=Held(File::open(".").unwrap());
    let ticket=profiling::Ticket;
    let try_request=|hold,logs,container,explicit,installed| {
        let opening=Opening{hold,logs,container};
        let req=profile_request(&opening,if installed{Some(&shared)}else{None},
             if explicit{Some(&ticket)}else{None});
        match req{
            Ok(None)=>0,
            Ok(Some(Next(f)))=>{assert!(std::ptr::eq(f,&shared.0));1}
            Ok(Some(Direct(t,f)))=>{assert!(std::ptr::eq(f,&shared.0));assert!(std::ptr::eq(t,&ticket));2}
            Err(e)=>{assert_eq!(e.kind(),io::ErrorKind::NotFound);3}
        }
    };
    use Window::*;
    use LaunchLogs::*;
    assert_eq!(try_request(Interactive(0),Off,true,false,true),1);
    assert_eq!(try_request(Interactive(5),Off,true,false,true),1);
    assert_eq!(try_request(Interactive(0),Off,true,true,true),2);
    assert_eq!(try_request(Interactive(0),Off,true,true,false),3);
    assert_eq!(try_request(Interactive(0),Off,true,false,false),0);
    assert_eq!(try_request(Interactive(0),Off,false,false,true),0);
    assert_eq!(try_request(Interactive(0),Full,true,false,true),0);
    assert_eq!(try_request(Measure(&()),Off,true,false,true),0);
    assert_eq!(try_request(Background,Off,true,false,true),0);
}
""")


    def test_name(self):
        probe(r"""
    fs::write("pkg",b"unrelated")?;
    assert_eq!(profile_next("pkg",Status)?,None);
    assert_eq!(EVENTS.take(),["locate","hold","locate","authenticate","probe","auth"]);
    FAULT.set("moved");
    assert!(profile_next("pkg",Arm(Detailed)).is_err());
    assert_eq!(EVENTS.take(),["locate","hold","locate"]);
    FAULT.set("");
    container::share(App)?;
    assert_eq!(EVENTS.take(),["locate","hold","locate","remember"]);
""")

    def test_retire(self):
        from .selecao import function
        source = container_source("location", "publication")
        update = function(source, "write_update")
        self.assertLess(update.index("forget_runtime"), update.index("files::publish"))
        pilot(storage() + r"""
use std::{io::{self, ErrorKind},fs::{self,File},os::unix::fs::{MetadataExt,symlink}};
mod files {
    use super::*;
    pub fn open_directory(_:&File,name:&[u8])->io::Result<File>{
        File::open(std::str::from_utf8(name).unwrap())
    }
    pub fn remove(_:&File,name:&[u8])->io::Result<()>{
        fs::remove_file(format!("runtime/{}",std::str::from_utf8(name).unwrap()))
    }
}
""" + function(source, "forget_runtime") + r"""
fn main()->io::Result<()>{
    let container=File::open(".")?;
    forget_runtime(&container)?;
    fs::create_dir("runtime")?;
    fs::write("unrelated","saved")?;
    fs::write("runtime/profile.lock","")?;
    let lock=fs::metadata("runtime/profile.lock")?.ino();
    for split in [false,true] {
        if split {fs::create_dir("data")?;fs::create_dir("volume")?;}
        fs::write("runtime/launcher-v1","old")?;
        fs::write("runtime/profile.once","old")?;
        symlink("../unrelated","runtime/profile-last.json")?;
        forget_runtime(&container)?;
        forget_runtime(&container)?;
        for name in ["profile.once","profile-last.json"] {
            assert_eq!(fs::symlink_metadata(format!("runtime/{name}")).unwrap_err().kind(),ErrorKind::NotFound);
        }
        assert_eq!(fs::metadata("runtime/profile.lock")?.ino(),lock);
        assert_eq!(fs::read("unrelated")?,b"saved");
        assert_eq!(fs::metadata("runtime/launcher-v1").is_ok(),!split);
    }
    fs::create_dir("runtime/profile.once")?;
    assert!(forget_runtime(&container).is_err());
    Ok(())
}
""")

    def test_trace(self):
        probe(r"""
    profile_next("pkg",Arm(Detailed))?;
    let mut record=fs::read("profile.once")?;
    record[1]=3;
    fs::write("profile.once",record)?;
    EVENTS.take();
    assert!(run()?);
    assert_eq!(EVENTS.take(),["probe","lock","auth","read","clock","remove","plain"]);
    assert!(!Path::new("profile.once").exists());
    assert_eq!(CALLS.get(),1);
""")

    def test_remount(self):
        probe(r"""
    profile_next("pkg",Arm(Detailed))?;
    let mut record=fs::read("profile.once")?;
    record[22]^=1;
    for boot in [0,1,2] {
        record[74..].fill(boot);
        for extra in [18,30,38,54,0] {
            let mut candidate=record.clone();
            if extra!=0 {candidate[extra]^=1;}
            fs::write("profile.once",&candidate)?;
            assert!(profile_next("pkg",Status).is_err());
            assert!(profile_next("pkg",Arm(Detailed)).is_err());
            EVENTS.take();
            assert!(run()?);
            assert_eq!(EVENTS.take().last(),Some(&"plain"));
            EVENTS.take();
            let cancelled=profile_next("pkg",Cancel);
            if boot==2 && extra==0 {
                cancelled?;
                assert_eq!(EVENTS.take(),["locate","hold","locate","authenticate",
                                         "probe","lock","auth","read","clock","remove"]);
                assert!(!Path::new("profile.once").exists());
            }else{
                assert!(cancelled.is_err());
                assert_eq!(fs::read("profile.once")?,candidate);
            }
        }
    }
""")


def storage():
    path = ROOT / "src/core/contracts/profile_storage.rs"
    return f'mod core {{ pub mod contracts {{ #[path="{path}"] pub mod profile_storage; }} }}' if path.exists() else ""


def probe(case):
    from .open_reservation import STORE
    from .selecao import function
    container = container_source("location", "publication")
    methods = ("share", "hold_current", "profile_target", "installed_app")
    helpers = "\n".join(function(container, n) for n in methods if f"fn {n}(" in container)
    path = ROOT / "src/core/app/activity/visual/next_profile.rs"
    source = path.read_text() if path.exists() else ""
    store = STORE[STORE.index("Store {\n        root:"):STORE.index("    let denied =")]
    store = store.replace("root: &root", "root").replace(
        '&|| { event("auth"); Ok(current.get()) }', "authorize")
    profile = (ROOT / "src/core/app/profile.rs").read_text()
    begin = profile[profile.index("pub(crate) fn begin("):profile.index("/// Também atende")]
    pilot(STORE[:STORE.index("fn main()")] + STUB.replace("@STORE@", store)
          .replace("@CONTRACTS@", storage().removeprefix("mod core { ").removesuffix(" }"))
          .replace("@BEGIN@", begin).replace("@HELPERS@", helpers)
          .replace("@ACTIVATION@", str(ROOT / "src/core/services/telemetry/activation.rs"))
          + "mod next_profile {\n" + source.replace("//!", "//") + "\n}\n"
          + MAIN + case + "Ok(())\n}")


STUB = r"""
#[path="@ACTIVATION@"] pub mod activation;
use std::path::Path;
use std::os::unix::ffi::OsStringExt;
use activation::Mode as ProfileMode;
struct Context;
struct Capture;
thread_local! {
    static ROOMS:Cell<usize>=const{Cell::new(0)};
    static CALLS:Cell<usize>=const{Cell::new(0)};
    static BAD:Cell<bool>=const{Cell::new(false)};
    static DRAWS:Cell<usize>=const{Cell::new(0)};
    static FAULT:Cell<&'static str>=const{Cell::new("")};
}
fn ensure(ok:bool)->io::Result<()>{
    if ok { Ok(()) } else { Err(io::ErrorKind::PermissionDenied.into()) }
}
mod core {
    @CONTRACTS@
    pub mod services { pub mod telemetry { pub use crate::activation; } }
    pub mod app { pub use crate::profile; }
}
pub mod profile {
    use super::*;
    pub(crate) fn reservations<'a>(root:&'a File,authorize:&'a dyn Fn()->io::Result<Binding>)->Store<'a>{
        let s=@STORE@
        s
    }
    fn start(_:Context,_:Mode)->io::Result<Capture>{
        event("start");ensure(FAULT.get()!="start")?;Ok(Capture)
    }
    @BEGIN@
}
#[derive(Clone,Copy)] struct App;
impl App{fn package(self)->&'static str{"pkg"}}
struct Held(File);
struct Room{reservation:Held,lease:Lease}
struct Lease{root:File}
impl Room{
    fn open(_: &Path)->io::Result<Self>{
        ROOMS.set(ROOMS.get()+1);
        Ok(Self{reservation:Held(File::open(".")?),lease:Lease{root:File::open(".")?}})
    }
}
mod container{
    use super::*;
    pub fn path(_:App)->io::Result<std::path::PathBuf>{Ok(".".into())}
    use std::io::ErrorKind;
    type AdmittedApp=App;
    impl App { fn all()->std::iter::Empty<App>{std::iter::empty()} }
    impl Held { fn shared(f:File)->io::Result<Self>{event("hold");Ok(Self(f))} }
    fn home()->io::Result<()>{Ok(())}
    fn root(_:&(),create:bool)->io::Result<File>{assert!(!create);File::open(".")}
    fn busy(e:io::Error)->io::Error{e}
    fn locate(_:&File,name:&str)->io::Result<File>{event("locate");assert_eq!(name,"pkg");File::open(".")}
    fn remember(_:&File,_:&str,_:&File)->io::Result<()>{event("remember");Ok(())}
    fn external_app_with_data(_:&File,_:&str)->io::Result<(App,(),())>{event("authenticate");Ok((App,(),()))}
    mod files{
        use super::*;
        pub fn same_directory(_:&fs::Metadata,_:&fs::Metadata)->bool{FAULT.get()!="moved"}
    }
    @HELPERS@
}
mod administration{
    use super::*;
    pub fn checked(name:&str)->io::Result<&str>{ensure(name=="pkg")?;Ok(name)}
}
fn selection(_: &str)->io::Result<Option<App>>{ensure(!Path::new("pkg").exists())?;Ok(Some(App))}
mod pending{
    use super::*;
    pub fn reject_pending(_: &File)->io::Result<()>{ensure(!BAD.get())}
}
mod catalog{
    use super::*;
    #[derive(Clone,Copy)] pub struct Entry{pub app:App}
    impl Entry{
        pub fn recorded(_: &File,_:&File,app:App)->io::Result<Entry>{Ok(Entry{app})}
    }
}
mod private_files{
    use super::*;
    pub fn path_of(_:&File)->io::Result<Vec<u8>>{Ok(b".".to_vec())}
    pub fn status_of_component(_: &File,name:&std::ffi::CStr)->io::Result<()>{
        event("probe");fs::symlink_metadata(name.to_str().unwrap()).map(drop)
    }
    pub fn publish(_: &File,name:&[u8],data:&[u8],_:bool)->io::Result<u64>{
        event("report");ensure(FAULT.get()!="report")?;
        fs::write(std::str::from_utf8(name).unwrap(),data)?;
        Ok(1)
    }
    pub fn remove(_: &File,name:&[u8])->io::Result<()>{
        fs::remove_file(std::str::from_utf8(name).unwrap())
    }
}
mod profiling{
    use super::*;
    pub struct Ticket;
    pub use crate::activation::Mode as ProfileMode;
    pub fn installation(_: &Room,_:catalog::Entry,_:&File)->io::Result<Binding>{
        event("auth");
        ensure(FAULT.get()!="resolve")?;
        Ok(Binding{owner:File::open(".")?.metadata()?.uid(),volume:(2,3),instance:[5;16],generation:3,session:None})
    }
    pub fn session()->io::Result<([u8;16],u64)>{
        DRAWS.set(DRAWS.get()+1);Ok(([9;16],7))
    }
    pub fn context(_:Binding,_:u64)->Context{Context}
    pub fn measure<T>(_:Capture,work:impl FnOnce()->io::Result<T>)->(io::Result<T>,io::Result<Vec<u8>>){
        event("observe");let value=work();event("finish");(value,Ok(b"{}".to_vec()))
    }
}
"""
MAIN = r"""
fn main()->io::Result<()>{
    use next_profile::{profile_next,NextProfile::*};
    use ProfileMode::*;
    fs::set_permissions(".",fs::Permissions::from_mode(0o700))?;
    let room=Room::open(Path::new("."))?;
    ROOMS.set(0);
    #[allow(unused_variables)]
    let run=||next_profile::open(&room,catalog::Entry{app:App},&room.reservation.0,|id|{
        CALLS.set(CALLS.get()+1);
        if let Some(token)=id {assert_eq!(token,[9;16]);event("dispatch")}else{event("plain")}
        ensure(FAULT.get()!="app")?;
        Ok(true)
    });
"""
