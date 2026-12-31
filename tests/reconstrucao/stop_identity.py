"""AET-248 OCL1-5. A stop completes only for the directory that received Close.

Real FIFO, flock, Lease, Room and control functions. Doubles only choose the
app and drive the clock, so a replacement lands between two exact steps.
"""
import os
import re
import unittest

from .selecao import ROOT, function, pilot
from .session_close import source as fifo_source

MAC = ROOT / "src/platforms/macos"
ACTIVITY = ROOT / "src/core/app/activity"


def block(text, start, end="\n}\n"):
    at = text.index(start)
    return text[at:text.index(end, at) + len(end)]


def room():
    """The Room, however its opening is split, with real leases beneath it."""
    visual = (ACTIVITY / "visual/mod.rs").read_text()
    volume = (ACTIVITY / "volume.rs").read_text()
    reservation = (ACTIVITY / "visual/reservation.rs").read_text()
    lease = volume[volume.index("    pub(super) fn acquire(parent:"):
                   volume.index("    // The adapter must keep")]
    reserve = reservation[reservation.index("pub(super) fn reserve("):
                          reservation.index("pub(super) fn resolve_locked(")]
    return (visual[visual.index("struct Room {"):visual.index("/// Installation state")]
            + reserve.replace("pub(super) ", "")
            + "mod volume { use super::*;\n const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;\n"
            + "\n".join(function(volume, n) for n in ("key", "checked_key"))
            + "\n#[derive(Clone,Copy)]\n" + block(volume, "pub(super) struct Binding {")
            + block(volume, "impl Binding {")
            + block(volume, "pub(super) struct Lease {") + "impl Lease {\n" + lease + "}\n}\n")


def source():
    text = fifo_source()
    directory = (MAC / "private_files/directory.rs").read_text()
    front = (MAC / "private_files/mod.rs").read_text()
    memory = (MAC / "memory/file.rs").read_text()
    held = front[front.index("#[derive(Debug)]\npub(crate) struct Held"):front.index("fn read_attribute(")]
    imports = "use std::{fs::File, io};"
    locks = memory[memory.index(imports) + len(imports):memory.index("/// Exclusive ownership")]
    unlock = memory[memory.index("pub(crate) fn unlock("):]
    unlock = unlock[:unlock.index("/// # Safety")]
    text = text.replace("pub fn write(", "pub fn flock(fd:i32, op:i32)->i32; pub fn geteuid()->u32;"
                        " pub fn mkdirat(fd:i32, name:*const std::ffi::c_char, mode:u32)->i32;\n pub fn fcntl(fd:i32, op:i32, ...)->i32;\n pub fn write(")
    text = text.replace("pub const O_RDWR", f"pub const O_DIRECTORY: i32 = {os.O_DIRECTORY};\n"
                        "pub const O_SEARCH: i32 = 0x40100000;\npub const EPERM: i32 = 1;\npub const F_GETPATH: i32 = 50; pub const PATH_MAX: i32 = 1024;\n"
                        "pub const LOCK_SH: i32 = 1; pub const LOCK_EX: i32 = 2;\n"
                        "pub const LOCK_NB: i32 = 4; pub const LOCK_UN: i32 = 8;\npub const O_RDWR", 1)
    tree = "\n".join(function(directory, n) for n in
                     ("path_of", "open_directory", "directory_at", "make_directory", "same_directory"))
    if "fn open_component(" not in text:
        tree += "\n" + function(directory, "open_component")
    tree += "\n" + function(front, "is_private_directory")
    text = text.replace("\n}\nmod fd_events", "\n" + tree + "\nuse super::memory;\n"
                        + held.replace("super::memory", "memory") + "\n}\nmod fd_events", 1)
    control = (ACTIVITY / "visual/control.rs").read_text()
    closing = control[control.index("/// Asks the open session"):]
    closing = closing.replace("std::time::Instant::now()", "now()").replace("std::thread::sleep(", "pause(")
    cache = (ACTIVITY / "package_cache/mod.rs").read_text()
    session = text[text.index("const NAME:"):]
    text = text[:text.index("const NAME:")] + (
        "mod session_control { use super::*;\n" + session + "\n}\nuse session_control::{Request};\n")
    text = text.replace("use std::{ffi", "use std::os::unix::fs::OpenOptionsExt;\nuse std::{ffi", 1)
    return (text + "mod memory { pub mod file { use super::super::*;" + locks + unlock + "}}\n"
            + "mod platforms { pub(crate) use super::memory; }\n"
            + "mod package_cache { use super::*;\n" + function(cache, "directory") + "\n}\n"
            + "use private_files::Held as Reservation;\n" + room() + DOUBLES
            + "mod control { use super::*;\n" + closing + "\n}\nuse control::{stop, end_background};\n")


DOUBLES = r"""
use std::{cell::{Cell,RefCell},path::{Path,PathBuf},rc::Rc,time::Duration,fs};
#[derive(Clone,Copy)] struct App;
fn selection(_:&str)->io::Result<Option<App>>{Ok(Some(App))}
fn installed(_:App)->io::Result<PathBuf>{Ok("app/runtime".into())}
fn read_source(_:&Path)->io::Result<Vec<u8>>{panic!()}
// These stop requests must never enter the APK admission path.
fn sha256_hex(_:&[u8])->String{panic!()}
fn admitted(_:&[u8],_:&str)->io::Result<App>{panic!()}
mod environment { use super::*;
    pub struct Area{pub path:PathBuf}
    impl Area{pub fn open(name:&str,_:App,_:bool)->io::Result<Self>{Ok(Self{path:name.into()})}}
}
// Virtual clock. Each read and each pause is an exact step of the operation.
thread_local!{
    static CLOCK:Cell<Duration>=Cell::default();
    static PAUSES:Cell<usize>=Cell::default();
    static NOW:RefCell<Option<Box<dyn FnMut()>>> =RefCell::default();
    static PAUSE:RefCell<Option<Box<dyn FnMut(usize)>>> =RefCell::default();
}
#[derive(Clone,Copy,PartialEq,PartialOrd)] struct Moment(Duration);
impl std::ops::Add<Duration> for Moment{type Output=Self;fn add(self,d:Duration)->Self{Self(self.0+d)}}
fn now()->Moment{
    if let Some(mut f)=NOW.take(){f()}
    Moment(CLOCK.get())
}
fn pause(d:Duration){
    CLOCK.set(CLOCK.get()+d);
    PAUSES.set(PAUSES.get()+1);
    PAUSE.with_borrow_mut(|f|if let Some(f)=f{f(PAUSES.get())});
}
fn tree(name:&str,split:bool){
    use std::os::unix::fs::DirBuilderExt;
    let volume=if split{"data/volume/data"}else{"runtime/volume/data"};
    for part in ["runtime",volume]{
        fs::DirBuilder::new().recursive(true).mode(0o700).create(format!("{name}/{part}")).unwrap();
    }
}
fn volume(name:&str,split:bool)->String{format!("{name}/{}/volume",if split{"data"}else{"runtime"})}
fn taken(path:&str)->Reservation{Reservation::exclusive(File::open(path).unwrap()).unwrap()}
fn free(path:&str)->bool{Reservation::exclusive(File::open(path).unwrap()).is_ok()}
fn fifo(name:&str,channel:&str)->File{
    let path=format!("{name}/runtime/{channel}");
    assert!(std::process::Command::new("mkfifo").args(["-m","600",&path]).status().unwrap().success());
    let dir=File::open(format!("{name}/runtime")).unwrap();
    private_files::open(&dir,channel.as_bytes(),true,true,false).unwrap()
}
fn drain(f:&mut File)->Vec<u8>{
    let mut bytes=Vec::new();
    assert_eq!(f.read_to_end(&mut bytes).unwrap_err().kind(),ErrorKind::WouldBlock);
    bytes
}
fn fds()->usize{fs::read_dir("/dev/fd").unwrap().count()}
fn replace(whole:bool){
    let part=if whole{""}else{"/runtime"};
    fs::rename(format!("app{part}"),format!("{}{part}",if whole{"gone"}else{"kept"})).unwrap();
    fs::rename(format!("other{part}"),format!("app{part}")).unwrap();
}
fn stopped()->io::Result<bool>{stop("app",None).map(|()|true)}
fn named()->io::Result<bool>{stop("app",Some("app")).map(|()|true)}
fn background()->io::Result<bool>{end_background(Path::new("app/runtime"))}
"""

REPLACED = r"""
/// `late` replaces A after an attempt that found it locked. `busy` keeps B in use.
fn replaced(call:fn()->io::Result<bool>,channel:&'static str,whole:bool,late:bool,busy:bool){
    for d in ["app","other","gone","kept"]{let _=fs::remove_dir_all(d);}
    CLOCK.set(Duration::ZERO);PAUSES.set(0);
    tree("app",whole);tree("other",whole);tree("kept",true);
    fs::remove_dir("kept/runtime").unwrap();
    let mut asked=fifo("app",channel);
    let mut strangers=[fifo("other","control"),fifo("other","background")];
    let leases=[taken("app/runtime"),taken(&volume("app",whole))];
    let b=busy.then(||taken("other/runtime"));
    let before=fds();
    if late {
        let mut once=true;
        PAUSE.set(Some(Box::new(move|_|if std::mem::take(&mut once){replace(whole)})));
    } else {NOW.set(Some(Box::new(move||replace(whole))));}
    let result=call();
    PAUSE.set(None);
    eprintln!("{channel} whole={whole} late={late} busy={busy} pauses={} {result:?}",PAUSES.get());
    // A took one Close, whatever the answer was. Nobody else was asked.
    assert_eq!(drain(&mut asked),b"c");
    for f in &mut strangers{assert_eq!(drain(f),b"");}
    let place=if whole{"gone"}else{"kept"};
    assert!(!free(&format!("{place}/runtime")));
    assert_eq!(result.unwrap_err().kind(),ErrorKind::PermissionDenied);
    // Refused at once, without waiting for the substitute or keeping it locked.
    assert_eq!(PAUSES.get(),usize::from(late));
    assert_eq!(free("app/runtime"),!busy);
    assert_eq!(fds(),before);
    drop((leases,b));
}
"""


class StopIdentity(unittest.TestCase):
    def test_foreground_replaced(self):
        pilot(source() + REPLACED + r"""
fn main(){
    for whole in [false,true]{for busy in [false,true]{for late in [false,true]{
        replaced(stopped,"control",whole,late,busy);
        replaced(named,"control",whole,late,busy);
    }}}
}""")

    def test_volume_replaced(self):
        # Between the two locks. The runtime of A is free and its volume is not.
        step = "Room::reserved(dir, reservation)"
        text = source()
        self.assertEqual(text.count(".and_then(|reservation| " + step + ")"), 1)
        pilot(text.replace(step, "{replace(true);" + step + "}") + r"""
fn main(){
    tree("app",true);tree("other",true);
    let mut asked=fifo("app","control");
    let _data=taken(&volume("app",true));
    let result=stop("app",None);
    assert_eq!(drain(&mut asked),b"c");
    assert!(!free(&volume("gone",true)));
    assert_eq!(result.unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert!(free(&volume("app",true)));
}""")

    def test_background_replaced(self):
        pilot(source() + REPLACED + r"""
fn main(){
    for call in [stopped as fn()->io::Result<bool>,background]{
        for whole in [false,true]{for busy in [false,true]{for late in [false,true]{
            replaced(call,"background",whole,late,busy);
        }}}
    }
}""")

    def test_volume_release(self):
        pilot(source() + r"""
fn main(){
    for split in [false,true]{for broken in [false,true]{
        let _=fs::remove_dir_all("app");
        CLOCK.set(Duration::ZERO);PAUSES.set(0);
        tree("app",split);
        let mut asked=fifo("app","control");
        let mut runtime=Some(taken("app/runtime"));
        let mut data=Some(taken(&volume("app",split)));
        PAUSE.set(Some(Box::new(move|n|match n {
            // The session removes its own FIFO, which touches the directory.
            1=>fs::remove_file("app/runtime/control").unwrap(),
            2=>drop(runtime.take()),
            4=>{
                if broken {fs::remove_dir(format!("{}/data",volume("app",split))).unwrap();}
                drop(data.take());
            }
            _=>assert_eq!(n,3),
        })));
        let result=stop("app",None);
        PAUSE.set(None);
        assert_eq!(PAUSES.get(),4,"the first lock is not enough");
        assert_eq!(drain(&mut asked),b"c");
        if broken {assert_eq!(result.unwrap_err().kind(),ErrorKind::NotFound);}
        else {result.unwrap();}
    }}
}""")

    def test_pressure_and_show(self):
        pilot(source() + r"""
fn main(){
    tree("app",false);
    let dir=File::open("app/runtime").unwrap();
    assert_eq!(stop("app",None).unwrap_err().kind(),ErrorKind::NotConnected);
    assert!(!end_background(Path::new("app/runtime")).unwrap());
    let mut asked=fifo("app","control");
    let mut other=fifo("app","background");
    let mut count=0;
    loop {match fd_events::write_pipe(asked.as_fd(),b"s"){
        Ok(1)=>count+=1,
        Err(e) if e.kind()==ErrorKind::WouldBlock=>break,
        r=>panic!("{r:?}"),
    }}
    for _ in 0..2 {assert_eq!(stop("app",None).unwrap_err().kind(),ErrorKind::ResourceBusy);}
    assert_eq!(PAUSES.get(),0);
    assert!(session_control::ask(&dir,Request::Show).unwrap());
    assert_eq!(drain(&mut asked),vec![b's';count]);
    stop("app",None).unwrap();
    assert_eq!(drain(&mut asked),b"c");
    assert_eq!(drain(&mut other),b"");
}""")

    def test_generation(self):
        pilot(source() + r"""
fn main(){
    for leaves in [true,false]{
        let _=fs::remove_dir_all("app");
        CLOCK.set(Duration::ZERO);PAUSES.set(0);
        tree("app",false);
        let mut asked=fifo("app","control");
        let mut first=Some(taken("app/runtime"));
        let next:Rc<RefCell<Option<(File,Reservation)>>> =Rc::default();
        let slot=next.clone();
        PAUSE.set(Some(Box::new(move|n|match n {
            // Another owner takes the same directory before the client looks.
            1=>{
                drop(first.take());
                fs::remove_file("app/runtime/control").unwrap();
                *slot.borrow_mut()=Some((fifo("app","control"),taken("app/runtime")));
            }
            9 if leaves=>slot.borrow_mut().as_mut().unwrap().1=taken("app/runtime/volume/data"),
            _=>(),
        })));
        let result=stop("app",None);
        PAUSE.set(None);
        assert_eq!(drain(&mut asked),b"c");
        assert_eq!(drain(&mut next.borrow_mut().as_mut().unwrap().0),b"","no second request");
        if leaves {result.unwrap();assert_eq!(PAUSES.get(),9);}
        else {
            assert_eq!(result.unwrap_err().kind(),ErrorKind::TimedOut);
            assert!(CLOCK.get()>Duration::from_secs(40) && CLOCK.get()<Duration::from_secs(41));
        }
    }
}""")
