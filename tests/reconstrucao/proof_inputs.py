"""Allocation and boundary probes for Core inputs, with no external artifacts."""
import unittest

from .selecao import ROOT, function, pilot
from .constant_modules import CONSTANTS, pilot as snapshot_pilot
from .visual_request import LAUNCH_SLOT

CORE = ROOT / "src/core"
ACTIVITY = CORE / "app/activity"


def snapshot():
    source = (ACTIVITY / "snapshot.rs").read_text()
    section = source[source.index("const ZONE:"):source.index("fn areas(")]
    return (section.replace("pub(super) fn", "fn")
            .replace("io::stderr()", "Sink")
            .replace("manifest\n        .lines()", "manifest.lines()")
            .replace("manifest.lines()", "inspect_lines(&manifest)"))


class ProofInputs(unittest.TestCase):
    def test_receipt_layout(self):
        snapshot_pilot(r"""
use crate::core::contracts::install_receipt as wire;
fn main() {
    let first = 0x0807060504030201;
    let second = 0x1817161514131211;
    let data = wire::registration(first, second);
    assert_eq!(&data, b"ICE1\x01\x02\x03\x04\x05\x06\x07\x08\x11\x12\x13\x14\x15\x16\x17\x18");
    for tag in [b"APP1", b"OPN1"] {
        let app = wire::receipt(tag, 0x44332211, -2, first, second, "org.test");
        assert_eq!(&app[..4], tag);
        assert_eq!(&app[4..12], b"\x11\x22\x33\x44\xfe\xff\xff\xff");
        assert_eq!(&app[12..28], &data[4..]);
        assert_eq!(&app[28..], b"org.test");
    }
}
""")

    def test_engine(self):
        source = (CORE / "contracts/graphics.rs").read_text()
        start = source.index("impl GraphicsEngine")
        pilot(ALLOC + ENGINE + source[start:source.index("\n}", start) + 2])

    def test_receipts(self):
        source = (ACTIVITY / "install_receipt.rs").read_text()
        # Use real sockets and protocol. Descriptor identity and readiness
        # are the only platform seams, with all data queued before reading.
        body = source[source.index("use super::*;"):source.index("#[cfg(test)]")]
        body = body.replace(function(source, "data_id"), IDENTITY)
        contract = CORE / "contracts/install_receipt.rs"
        slot = LAUNCH_SLOT.replace(
            "mod core {", f'mod core {{ #[path="{CONSTANTS}"] pub mod constants; ', 1)
        slot = slot.replace("pub mod contracts {",
                            f'pub mod contracts {{ #[path="{contract}"] pub mod install_receipt;', 1)
        pilot(ALLOC + slot + RECEIPTS + "mod receipt {\n" + body + "\n}")

    def test_manifest(self):
        snapshot_pilot(ALLOC + FILES + snapshot() + MANIFEST)

    def test_timezone_diagnostic(self):
        snapshot_pilot(ALLOC + FILES + snapshot() + DIAGNOSTIC)


ALLOC = r"""
use std::{alloc::{GlobalAlloc,Layout,System},sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static ALLOCS:AtomicUsize=AtomicUsize::new(0);
struct Counter;
// SAFETY: forward every allocation and matching layout to System unchanged.
// Counting is atomic and never allocates or calls a logging sink.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        ALLOCS.fetch_add(1,SeqCst);
        unsafe {System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) {unsafe {System.dealloc(p,l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8 {
        ALLOCS.fetch_add(1,SeqCst);
        unsafe {System.realloc(p,l,n)}
    }
}
#[global_allocator]
static COUNT:Counter=Counter;
"""

ENGINE = r"""
#[derive(Debug,PartialEq,Eq,Clone,Copy)]
enum GraphicsEngine {Legacy,Zephyr}
fn main(){
    let mut total=0;
    for raw in ["legacy","ZEPHYR","  Legacy\t","\u{2003}zEpHyR\u{a0}","K","İ","ſ","ℓegacy",
                "LegＡcy","Ｚephyr","zeph yr","legacy\0","", " \n", "ß", "LEGACY!"] {
        let expected=match raw.trim().to_ascii_lowercase().as_str(){
            "legacy"=>Some(GraphicsEngine::Legacy),
            "zephyr"=>Some(GraphicsEngine::Zephyr),_=>None,
        };
        ALLOCS.store(0,SeqCst);
        let result=GraphicsEngine::parse(raw);
        total+=ALLOCS.load(SeqCst);
        assert_eq!(result,expected,"{raw:?}");
        if let Some(v)=result {assert!(raw.trim().eq_ignore_ascii_case(v.as_str()));}
    }
    assert_eq!(total,0,"case-fold copies");
}
"""

IDENTITY = r"""
fn data_id(volume:&File)->io::Result<(u64,u64)> {
    let n=volume.0.fetch_add(1,SeqCst);
    Ok((11,if n==volume.1 {99} else {22}))
}
"""
RECEIPTS = r"""
use std::{io::{self,Read,Write,ErrorKind::*},os::unix::net::UnixStream,time::Duration};
struct File(AtomicUsize,usize);
#[derive(Clone,Copy)]
struct AdmittedApp;
impl AdmittedApp {
    fn package(self)->&'static str{"dev.example.synthetic.application.long.package.name"}
    fn target_sdk(self)->u16{33}
}
mod android {pub mod binder {
    pub enum FixturePrincipal{VisualProbe(super::super::AdmittedApp)}
    impl FixturePrincipal {pub fn uid(self)->u32{10001}}
}}
mod platforms {pub mod fd_events{
    use super::super::*;
    pub struct Interest<'a>{pub fd:std::os::fd::BorrowedFd<'a>,pub read:bool,pub write:bool}
    pub struct Event{pub invalid:bool}
    pub fn poll_one(i:Interest,t:Option<Duration>)->io::Result<Event>{
        assert!(i.read && !i.write && t.unwrap()<=Duration::from_secs(1));
        Err(TimedOut.into())
    }
}}
fn main(){
    let mut costs=Vec::new();
    // Darwin may allocate the lock on first use. Measure the exact same
    // channel handoff independently, without the ICE1 buffer or read.
    let lock=std::sync::Mutex::new(Some(UnixStream::pair().unwrap().0));
    ALLOCS.store(0,SeqCst);
    let _stream=lock.lock().unwrap().take().unwrap();
    let lock_cost=ALLOCS.load(SeqCst);
    for mode in 0..=11 {
        let open=matches!(mode,1|8|9);
        let change=match mode{6=>1,7|8=>2,9=>3,_=>usize::MAX};
        let volume=File(AtomicUsize::new(0),change);
        let grant=receipt::Grant::default();
        let mut writer=grant.issue().unwrap();
        assert!(grant.issue().is_err());
        let mut bytes=b"ICE1".to_vec();
        bytes.extend(11u64.to_le_bytes());bytes.extend(22u64.to_le_bytes());
        bytes.extend(if open || mode==2 {b"OPN1"}else{b"APP1"});
        bytes.extend(10001u32.to_le_bytes());
        bytes.extend(33i32.to_le_bytes());
        bytes.extend(35u64.to_le_bytes());bytes.extend(39u64.to_le_bytes());
        bytes.extend(AdmittedApp.package().as_bytes());
        match mode {
            3=>bytes.push(0),4=>{bytes.pop();},5=>bytes[48]^=1,
            8=>bytes.truncate(20),10=>bytes[4]^=1,_=>()
        }
        writer.write_all(&bytes).unwrap();
        if mode!=11 {writer.shutdown(std::net::Shutdown::Write).unwrap();}
        ALLOCS.store(0,SeqCst);
        let witness=grant.register(&volume);
        let first=ALLOCS.load(SeqCst);
        assert!(grant.register(&volume).is_err());
        if mode==6 || mode==10 {
            assert_eq!(witness.err().unwrap().kind(),PermissionDenied);continue;
        }
        let witness=witness.unwrap();
        ALLOCS.store(0,SeqCst);
        let result=if open {witness.open(&volume,AdmittedApp,35,39)}
                   else {witness.consume(&volume,AdmittedApp,35,39)};
        let last=ALLOCS.load(SeqCst);
        if open {
            let mut sent=Vec::new();writer.read_to_end(&mut sent).unwrap();
            if mode==8 {assert!(sent.is_empty());} else {assert_eq!(sent,b"O");}
        }
        match mode {
            0|1=>{result.unwrap();costs.push((first-lock_cost,last));}
            11=>assert_eq!(result.unwrap_err().kind(),TimedOut),
            _=>assert_eq!(result.unwrap_err().kind(),PermissionDenied)
        }
    }
    assert_eq!(costs,[(0,1),(0,1)],"ICE1 and final allocations");
}
"""

FILES = r"""
use std::{io::{self,Read,Write,ErrorKind::*},path::{Path,PathBuf},sync::{Mutex,atomic::AtomicBool}};
static LINES:AtomicUsize=AtomicUsize::new(0);
static HASHES:AtomicUsize=AtomicUsize::new(0);
static ATTEMPTS:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
static SOURCE:Mutex<String>=Mutex::new(String::new());
static OUTPUT:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static LOG:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static ZONED:AtomicBool=AtomicBool::new(true);
static BROKEN:AtomicBool=AtomicBool::new(false);
fn inspect_lines(value:&str)->std::str::Lines<'_>{
    LINES.fetch_add(1,SeqCst);
    value.lines()
}
struct Sink;
impl Write for Sink {
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        if BROKEN.load(SeqCst) {return Err(BrokenPipe.into());}
        LOG.lock().unwrap().extend_from_slice(b);Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
#[allow(unused_macros)]
macro_rules! eprintln { ($($x:tt)*) => { writeln!(Sink,$($x)*).unwrap() } }
mod fs {
    use super::*;
    pub fn read_link(path:&str)->io::Result<PathBuf>{
        assert_eq!(path,"/etc/localtime");
        if ZONED.load(SeqCst) {Ok("/zoneinfo/UTC".into())} else {Err(NotFound.into())}
    }
}
mod package_cache {
    use super::*;
    pub fn directory(_:&Path)->io::Result<u8>{assert!(ZONED.load(SeqCst));Ok(1)}
}
mod app_snapshot {
    use super::*;
    pub fn source(root:&u8,p:&str)->io::Result<io::Cursor<Vec<u8>>>{
        assert_eq!((*root,p),(2,"/manifest.txt"));
        Ok(io::Cursor::new(SOURCE.lock().unwrap().as_bytes().to_vec()))
    }
}
mod private_files {
    use super::*;
    pub fn open_directory(dir:&u8,n:&[u8])->io::Result<u8>{
        assert_eq!(*dir,1);assert_eq!(n,b"app-session");Ok(2)
    }
    pub fn publish(dir:&u8,name:&[u8],data:&[u8],replace:bool)->io::Result<()>{
        let n=ATTEMPTS.fetch_add(1,SeqCst)+1;
        assert!(replace);
        match n {
            1=>{assert_eq!(*dir,3);assert_eq!(name,ZONE.as_bytes());assert_eq!(data,b"new");}
            2=>{assert_eq!(*dir,2);assert_eq!(name,b"manifest.txt");}
            _=>panic!("extra publish")
        }
        if FAIL.load(SeqCst)==n {return Err(PermissionDenied.into());}
        if n==2 {*OUTPUT.lock().unwrap()=data.to_vec();}
        Ok(())
    }
}
mod android {pub mod properties{
    use super::super::*;
    pub fn with_property(a:&[u8],k:&str,v:&str)->io::Result<Vec<u8>> {
        assert_eq!(a,b"old");assert_eq!((k,v),("persist.sys.timezone","UTC"));Ok(b"new".to_vec())
    }
}}
fn areas(root:&u8)->io::Result<u8>{assert_eq!(*root,2);Ok(3)}
fn read_area(dir:&u8,name:&[u8])->io::Result<Vec<u8>>{
    assert_eq!(*dir,3);assert_eq!(name,ZONE.as_bytes());Ok(b"old".to_vec())
}
fn sha256_hex(area:&[u8])->String{
    assert_eq!(area,b"new");HASHES.fetch_add(1,SeqCst);"a".repeat(64)
}
"""

MANIFEST = r"""
fn run(source:String, fail:usize)->(io::Result<()>,usize,usize){
    *SOURCE.lock().unwrap()=source;
    FAIL.store(fail,SeqCst);
    HASHES.store(0,SeqCst);ATTEMPTS.store(0,SeqCst);LINES.store(0,SeqCst);
    ALLOCS.store(0,SeqCst);
    let result=set_time_zone(Path::new("."));
    (result,ALLOCS.load(SeqCst),LINES.load(SeqCst))
}
fn main(){
    let row=format!("file /dev/__properties__/{ZONE} old 0 0");
    let changed=format!("file /dev/__properties__/{ZONE} {} 0 0\n","a".repeat(64));
    let alias="alias /apex/com.android.tzdata/etc/tz/versioned/8/tzdata /apex/com.android.tzdata/etc/tz/tzdata\n";
    for source in ["".to_owned(),format!(" {row}\n"),format!("{row}\n{row}")]{
        assert_eq!(run(source,0).0.unwrap_err().kind(),InvalidData);
        assert_eq!(ATTEMPTS.load(SeqCst),0);
        assert_eq!(HASHES.load(SeqCst),0);
    }
    for fail in [1,2]{
        assert_eq!(run(row.clone(),fail).0.unwrap_err().kind(),PermissionDenied);
        assert_eq!(ATTEMPTS.load(SeqCst),fail);
    }
    let mut metrics=Vec::new();
    for n in [0,512] {
        let prefix="ação  \r\n".repeat(n);
        let (result,cost,passes)=run(format!("{prefix}{row}\r\n\r\nfinal"),0);
        result.unwrap();
        assert_eq!(*OUTPUT.lock().unwrap(),format!("{}{changed}\nfinal\n{alias}","ação  \n".repeat(n)).as_bytes());
        assert_eq!(ATTEMPTS.load(SeqCst),2);
        assert_eq!(HASHES.load(SeqCst),1);
        metrics.push((cost,passes));
    }
    assert!(metrics[1].0<=metrics[0].0+1,"per-row allocations: {metrics:?}");
    assert_eq!((metrics[0].1,metrics[1].1),(1,1));
}
"""

DIAGNOSTIC = r"""
fn main(){
    ZONED.store(false,SeqCst);
    set_time_zone(Path::new(".")).unwrap();
    assert_eq!(&*LOG.lock().unwrap(),b"activity: host time zone unknown, the app stays in GMT\n");
    BROKEN.store(true,SeqCst);
    set_time_zone(Path::new(".")).unwrap();
    assert_eq!(ATTEMPTS.load(SeqCst),0);
    assert_eq!(HASHES.load(SeqCst),0);
}
"""
