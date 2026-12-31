"""Focused probes of the direct scope, grants and fresh-volume admission."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot
from .proof_inputs import ALLOC
from .unix_retire import host

ACTIVITY = ROOT / "src/core/app/activity"


def audio_scope():
    source = (ACTIVITY / "binder_domain/direct/mod.rs").read_text()
    scope = source[source.index("let open = move || {"):source.index("// SAFETY: the owning session")]
    # Keep the real scope, joins, shutdown and result combination. Substitute
    # the activity's provider callbacks and the destination of diagnostics.
    return (scope[:scope.index("let mut provider = None;")]
            + scope[scope.index("let stop = "):scope.index("let activity = launch.open(")]
            + PROVIDER + scope[scope.index("// The command"):]).replace("io::stderr()", "Sink")


class WorkerDomains(unittest.TestCase):
    def test_cleanup(self):
        pilot(host() + AUDIO + audio_scope() + END + r"""
fn main() {
    for mode in 0..=7 {
        let result = run(mode);
        assert_eq!(EOF.swap(0, SeqCst), 2, "channels, mode {mode}");
        if mode == 4 { assert!(result.is_err()); continue; }
        let result = result.unwrap();
        match mode {
            1 => assert_eq!(result.unwrap_err().to_string(), "ANGLE supervisor"),
            2 => assert_eq!(result.unwrap_err().to_string(), "angle"),
            3 => assert_eq!(result.unwrap_err().to_string(), "child"),
            5 => assert_eq!(result.unwrap_err().to_string(), "activity"),
            7 => assert_eq!(result.unwrap_err().to_string(), "silent audio services"),
            _ => result.unwrap(),
        }
    }
}
""")

    def test_diagnostic(self):
        pilot(host() + AUDIO + audio_scope() + END + r"""
fn main() {
    FAULT.store(true, SeqCst);
    run(0).unwrap().unwrap();
    assert_eq!(&*LOG.lock().unwrap(), b"audio: silent services ended: test audio\n");
    BROKEN.store(true, SeqCst);
    run(0).expect("secondary diagnostic masked success").unwrap();
    for (mode, expected) in [(2,"angle"),(3,"child"),(5,"activity")] {
        assert_eq!(run(mode).unwrap().unwrap_err().to_string(), expected);
    }
}
""")

    def test_mounts(self):
        source = (ACTIVITY / "binder_domain/grants.rs").read_text()
        pilot(MOUNTS + function(source, "validate_mounts"))

    def test_settings(self):
        source = (ACTIVITY / "volume.rs").read_text()
        keys = source[source.index("fn key("):source.index("impl Binding")]
        host_files = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        check = function(host_files, "is_private_directory").replace("std::fs::Metadata", "Metadata")
        settings = SETTINGS.replace("mod private_files{\n use super::*;",
                                    "mod private_files{\n use super::*;\n" + check)
        method = source[source.index("    pub(super) fn native_fresh_settings("):
                        source.index("    /// Only the admitted session")]
        pilot("mod allocations {\n" + ALLOC + """
pub fn count()->usize { ALLOCS.load(SeqCst) }
}
""" + settings + keys.replace("std::fs::Metadata", "Metadata")
              + "impl Lease {\n" + method + "}\n}")


AUDIO = r"""
use std::{io::{self,Read,Write},os::unix::net::UnixStream,time::Duration,
          sync::{Mutex,atomic::{AtomicUsize,AtomicBool,Ordering::SeqCst}}};
static EOF: AtomicUsize = AtomicUsize::new(0);
static FAULT: AtomicBool = AtomicBool::new(false);
static BROKEN: AtomicBool = AtomicBool::new(false);
static PANIC: AtomicBool = AtomicBool::new(false);
static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());
struct Sink;
impl Write for Sink {
    fn write(&mut self, b:&[u8])->io::Result<usize>{
        if BROKEN.load(SeqCst) { return Err(io::ErrorKind::BrokenPipe.into()); }
        LOG.lock().unwrap().extend_from_slice(b); Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
#[allow(unused_macros)]
macro_rules! eprintln { ($($x:tt)*) => { writeln!(Sink,$($x)*).unwrap() } }
// No diagnostic sink in this probe. Run the callback in the original thread.
mod stages {
    pub struct Link;
    pub fn link() -> Link { Link }
    impl Link {
        pub fn run<T>(self, work: impl FnOnce() -> T) -> T { work() }
    }
}
mod android {pub mod audio {
    use super::super::*;
    pub fn serve_silent(a:UnixStream,b:UnixStream)->io::Result<()> {
        for mut channel in [a,b] {
            if let Ok(0) = channel.read(&mut [0]) { EOF.fetch_add(1,SeqCst); }
        }
        if PANIC.load(SeqCst) {panic!("audio");}
        if FAULT.load(SeqCst) {return Err(io::Error::other("test audio"));}
        Ok(())
    }
}}
struct Session {drain_timeout:Duration}
struct Child;
impl Child {fn wait_success(self,_:&str,_:Duration)->io::Result<()>{ Err(io::Error::other("child")) }}
fn run(mode:usize)->std::thread::Result<io::Result<()>> {
    let session = Session{drain_timeout:Duration::ZERO};
    let (audio,_a) = UnixStream::pair().unwrap();
    let (media,_b) = UnixStream::pair().unwrap();
    for c in [&audio,&media] {c.set_read_timeout(Some(Duration::from_millis(200))).unwrap();}
    PANIC.store(mode==7,SeqCst);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_|{}));
"""
PROVIDER = r"""
    let provider = match mode {
        0|4|7 => None,
        _ => Some(scope.spawn(move || match mode {
            1=>panic!("provider"), 2=>Err(io::Error::other("angle")),
            3|5=>Ok(Some(Child)), _=>Ok(None)
        })),
    };
    if mode==4 {panic!("launch");}
    let operation = if mode==5 { Err(io::Error::other("activity")) } else { Ok(()) };
"""
END = r"""
    let result = std::panic::catch_unwind(open);
    std::panic::set_hook(hook);
    result
}
"""

MOUNTS = r"""
use std::{io::{self, ErrorKind::{InvalidData,PermissionDenied}},sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static LISTS:AtomicUsize=AtomicUsize::new(0);
struct Vec<T>(std::vec::Vec<T>);
impl<T> FromIterator<T> for Vec<T>{
 fn from_iter<I:IntoIterator<Item=T>>(iter:I)->Self{
    LISTS.fetch_add(1,SeqCst);Self(iter.into_iter().collect())
 }
}
impl<T> std::ops::Deref for Vec<T>{type Target=[T];fn deref(&self)->&[T]{&self.0}}
impl<T:PartialEq,const N:usize> PartialEq<[T;N]> for Vec<T>{
 fn eq(&self,rhs:&[T;N])->bool{self.0.as_slice()==rhs.as_slice()}
}
fn sha256_hex(b:&[u8])->String{format!("{b:?}").replace(' ',"")}
fn check(rows:&str)->Result<(),io::ErrorKind>{
 let manifest=format!("file /proc/mounts {} 0 0",sha256_hex(rows.as_bytes()));
 validate_mounts(&manifest,rows).map_err(|e|e.kind())
}
fn main(){
 let d="data /data ext4 rw 0 0";
 let r="sys\t/system\u{2003}ext4 ro,noexec 0 0";
 for bad in ["","data /data ext4 rw 0","data /data ext4 rw 0 0 0",
             "data /data ext4 ro 0 0","other /data ext4 rw 0 0"] {
    assert_eq!(check(&format!("{bad}\n{r}")),Err(InvalidData));
 }
 assert_eq!(check(d),Err(InvalidData)); assert_eq!(check(r),Err(InvalidData));
 assert_eq!(check(&format!("{d}\n{d}\n{r}")),Err(InvalidData));
 assert_eq!(check("s /system ext4 root 0 0\nshort"),Err(PermissionDenied));
 for p in ["/metadata","/metadata/x","/dev/block1","/sys/firmware","/vendor/bin/hw/android.hardware.boot","/data/misc/vold/x","/etc/fstab.x"] {
    assert_eq!(validate_mounts(&format!("file {p}"),"short").unwrap_err().kind(),PermissionDenied);
 }
 assert_eq!(validate_mounts("file /proc/mounts wrong 0 0",&format!("{d}\n{r}")).unwrap_err().kind(),InvalidData);
 LISTS.store(0,SeqCst);
 check(&format!("{d}\n{r}\n{r}")).unwrap();
 assert_eq!(LISTS.load(SeqCst),0,"mount row Vec");
}
"""

SETTINGS = r"""
use std::{io::{self,ErrorKind::*},path::Path,sync::atomic::{AtomicUsize,Ordering::SeqCst}};
const DENIED:io::ErrorKind=PermissionDenied;
static MODE:AtomicUsize=AtomicUsize::new(0);
static STATS:AtomicUsize=AtomicUsize::new(0);
static SCAN:AtomicUsize=AtomicUsize::new(0);
static BIND:AtomicUsize=AtomicUsize::new(0);
static PROOF:AtomicUsize=AtomicUsize::new(0);
fn mode()->usize{MODE.load(SeqCst)}
struct Metadata(usize);
impl Metadata {
 fn is_dir(&self)->bool{self.0!=1}
 fn mode(&self)->u32{if self.0==2 {0o770} else {0o700}}
 fn uid(&self)->u32{if self.0==3 {11} else {10}}
 fn dev(&self)->u64{42}
 fn ino(&self)->u64{if self.0==4 {100} else {99}}
}
mod libc {pub unsafe fn geteuid()->u32{10}}
struct File;
impl File {fn metadata(&self)->io::Result<Metadata>{
 STATS.fetch_add(1,SeqCst);
 if SCAN.load(SeqCst)==16 {return Ok(Metadata(mode()));}
 Ok(Metadata(if mode()<=3 {mode()} else {0}))
}}
fn user_directory(_:&File)->io::Result<File>{Ok(File)}
struct Binding;
impl Binding {fn checked(&self,_:&Path)->io::Result<File>{
 if BIND.fetch_add(1,SeqCst)==1 && mode()==6 {return Err(DENIED.into());}
 Ok(File)
}}
mod visual {
 use super::*;
 pub struct NativeFreshSettingsProof;
 impl NativeFreshSettingsProof {pub fn check_volume(&self,_:&File)->io::Result<()>{
    if PROOF.fetch_add(1,SeqCst)==1 && mode()==7 {return Err(DENIED.into());}
    Ok(())
 }}
}
mod private_files{
 use super::*;
 pub fn entry_exists(_:&File,name:&[u8])->io::Result<bool>{
    let i=SCAN.fetch_add(1,SeqCst);
    let table=["global","secure","system","config"][i/4];
    let suffix=["",".bak",".new",".fallback"][i%4];
    let ending=name.strip_prefix(b"settings_").unwrap()
        .strip_prefix(table.as_bytes()).unwrap().strip_prefix(b".xml").unwrap();
    assert_eq!(ending,suffix.as_bytes());
    if mode()==8 {return Err(DENIED.into());}
    if mode()==10+i {return Ok(true);}
    Ok(false)
 }
 pub fn same_version(a:&Metadata,b:&Metadata)->io::Result<()>{
    assert_eq!(SCAN.load(SeqCst),16);
    if a.ino()!=b.ino() || b.0==5 {return Err(InvalidData.into());}
    Ok(())
 }
}
struct Lease {binding:Binding,root:File}
struct SettingsTables;
impl SettingsTables { fn fresh()->Self{Self} }
fn main(){
 let lease=Lease{binding:Binding,root:File};
 for m in (1..=8).chain(10..26).chain([0]){
    MODE.store(m,SeqCst);
    for c in [&SCAN,&STATS,&BIND,&PROOF]{c.store(0,SeqCst);}
    let before=allocations::count();
    let r=lease.native_fresh_settings(Path::new("."),&visual::NativeFreshSettingsProof);
    let allocated=allocations::count()-before;
    if m==0 {assert_eq!(allocated,0,"allocations for 16 name checks");}
    let expected=match m {0=>None,4|5=>Some(InvalidData),10.. =>Some(Unsupported),_=>Some(DENIED)};
    assert_eq!(r.err().map(|e|e.kind()),expected);
    assert_eq!(SCAN.load(SeqCst),match m{1..=3=>0,8=>1,10.. =>m-9,_=>16});
    assert_eq!(BIND.load(SeqCst),if matches!(m,0|6|7){2}else{1});
    assert_eq!(PROOF.load(SeqCst),if matches!(m,0|7){2}else{1});
 }
 assert_eq!(STATS.load(SeqCst),2,"user metadata");
}
mod volume {
use super::*;
"""
