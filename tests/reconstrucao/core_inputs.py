"""Scoped Core input tests, with synthetic data and no execution of guest code."""
import os
import unittest

from .allocations import FRESH_COUNTER
from .shared_hex import hex_module
from .path_open import path_reader
from .selecao import ROOT, function
from .constant_modules import pilot

ACTIVITY = ROOT / "src/core/app/activity"
IDENTITY = hex_module() + f'#[path="{ROOT}/src/core/foundation/identity.rs"] mod identity;\n'


def memory():
    text = (ACTIVITY / "startup/memory.rs").read_text()
    text = text[text.index("#[derive("):text.index("#[cfg(test)]")]
    text = text.replace("pub(in crate::core::app::activity)", "pub")
    # No observer thread: drive each recorded observation directly.
    text = text[:text.index("    pub(super) fn launch(")] + text[text.index("    pub(super) fn finish("):]
    a = text.index("impl Snapshot")
    b = text.index("\n}", a)
    text = text[:a] + text[a:b].replace("processes.iter()", "counted(&processes)") + text[b:]
    return text.replace("io::stderr()", "Sink")


def fifo(directory):
    os.mkfifo(directory / "pipe", mode=0o600)


class CoreInputs(unittest.TestCase):
    def test_session_roots(self):
        source = (ACTIVITY / "snapshot.rs").read_text()
        child = function(source, "open_session_at")
        root = function(source, "open_session")
        self.assertNotIn("fn session(", (ACTIVITY / "package_cache/mod.rs").read_text())
        for path, count in (("boot_files.rs", 3), ("system_profile/staging.rs", 1),
                            ("package_cache/product.rs", 3), ("package_list.rs", 1)):
            self.assertEqual((ACTIVITY / path).read_text().count("snapshot::open_session(logs)"), count, path)
        for path in ("app_snapshot.rs", "role_apex.rs"):
            self.assertIn("snapshot::open_session_at(&parent)", (ACTIVITY / path).read_text())
        pilot(r"""
use std::{io, path::Path};
type File = u8;
mod private_files {
    use super::*;
    pub fn open_directory_nofollow(path: &Path) -> io::Result<File> {
        if path == Path::new("logs") { Ok(7) } else { Err(io::ErrorKind::NotFound.into()) }
    }
    pub fn open_directory(parent: &File, name: &[u8]) -> io::Result<File> {
        assert_eq!(name, b"session");
        if *parent == 7 { Ok(9) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }
}
mod snapshot {
    use super::*;
""" + child + "\n" + root + r"""
}
fn main() {
    assert_eq!(snapshot::open_session(Path::new("logs")).unwrap(), 9);
    assert_eq!(snapshot::open_session_at(&7).unwrap(), 9);
    assert_eq!(snapshot::open_session_at(&8).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(snapshot::open_session(Path::new("absent")).unwrap_err().kind(), io::ErrorKind::NotFound);
}
""")

    def test_package_rows(self):
        text = (ACTIVITY / "package_list.rs").read_text()
        body = text[text.index("const LIMIT:"):text.index("pub(super) fn verify(")]
        pilot(FRESH_COUNTER + IDENTITY + "use crate::core::constants::units::MIB;\n" + PACKAGE
              + "\nmod package {use super::*; use crate::identity::matches_decimal;\n" + body + "}")

    def test_memory(self):
        pilot(MEMORY + memory() + MEMORY_CASE + "}")

    def test_startup_decimal(self):
        receipt = (ACTIVITY / "startup/receipt.rs").read_text()
        receipt = receipt.replace("crate::core::foundation::identity", "crate::identity")
        pilot(FRESH_COUNTER + IDENTITY + r"""
use std::io;
fn invalid() -> io::Error { io::ErrorKind::InvalidData.into() }
mod receipt {
""" + receipt + r"""
}
fn main() {
    let broker = "startup 7 attach 1\nstartup 7 bind 2\nstartup 7 bound 3\nstartup 7 schedule 4\n";
    let preview = "startup pid=7 frame=3 received=5 presented=100\npresented=3 time=0.0000001\nbench idle completed\nclose sent\nrevoked\n";
    for bad in ["07", "+7", "-7", "8", "4294967303", ""] {
        assert!(receipt::parse(7, &broker.replace("7 attach",&format!("{bad} attach")), preview).is_err());
        assert!(receipt::parse(7, broker, &preview.replace("pid=7",&format!("pid={bad}"))).is_err());
    }
    for bad in ["03", "+3", "-3", "4", "18446744073709551619", ""] {
        assert!(receipt::parse(7, broker, &preview.replace("presented=3",&format!("presented={bad}"))).is_err());
    }
    FRESH.store(0,Relaxed);
    let marks = receipt::parse(7,broker,preview).unwrap();
    let count = FRESH.load(Relaxed);
    assert_eq!(marks,[1,2,3,4,5,100]);
    assert_eq!(count,0);
}
""")

    def test_idle_errors(self):
        pilot(MEMORY + memory() + IDLE_CASE + "}")

    def test_asset(self):
        text = (ACTIVITY / "session/assets.rs").read_text()
        body = text[text.index("impl Asset {"):].replace("pub(in super::super)", "pub(crate)")
        pilot("use crate::core::constants::units::KIB;\n" + FIFO + ASSET + body, fifo)

    def test_installed_asset(self):
        text = (ACTIVITY / "session/assets.rs").read_text()
        asset = text[text.index("pub(in super::super) struct Asset"):text.index("macro_rules! asset")]
        body = text[text.index("impl Asset {"):]
        pilot(FIFO + r'''
fn runtime_root() -> &'static Path { Path::new("installation") }
mod session {
    pub mod assets {
        use crate::core::constants::units::KIB;
        use crate::libc;
        use std::{fs, io, path::{Path, PathBuf}, sync::OnceLock};
''' + asset + body + r'''
        pub static IMAGE: Asset = Asset {
            build: "local/aether-window", expected: b"correct",
            installed: Some("aether-window"), path: OnceLock::new(),
        };
    }
}
fn main() -> std::io::Result<()> {
    use session::assets::IMAGE;
    use std::{fs,io::ErrorKind};
    fs::create_dir("local")?;
    fs::write("local/aether-window", b"correct")?;
    let path = Path::new("installation/host/aether-window");
    assert_eq!(IMAGE.path(), path);
    let missing = IMAGE.verified_path().unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert!(missing.to_string().contains("instalação"));
    assert!(!missing.to_string().contains("OUT_DIR"));
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, b"correct")?;
    assert_eq!(IMAGE.verified_path()?, path);
    fs::write(path, b"changed")?;
    assert_eq!(IMAGE.verified_path().unwrap_err().kind(), ErrorKind::InvalidData);
    Ok(())
}
''', features=("bundled-runtime",))

    def test_fonts(self):
        text = (ACTIVITY / "system_fonts.rs").read_text()
        pilot(path_reader() + "use crate::core::constants::android::memory::SHM_ALIGNMENT;\n"
              + FIFO + FONTS + function(text, "share"), fifo)


PACKAGE = r"""
use std::{io,collections::HashSet};
fn check(s:&[u8],debug:bool)->Result<(),String>{
    package::check_build(s,"pkg",13,32,debug).map_err(|e|{
        assert_eq!(e.kind(),io::ErrorKind::PermissionDenied);e.to_string()
    })
}
fn main(){
    let app="pkg 10009 0 /data/user/0/pkg default:targetSdkVersion=32 none 0 13 1 @null\n";
    let debug=app.replace(" 0 /data"," 1 /data");
    check(debug.as_bytes(),true).unwrap();
    let fail=|s:&str,reason:&str| assert_eq!(check(s.as_bytes(),false).unwrap_err(),format!("packages.list: {reason}"));
    fail(&debug,"debuggable package");
    fail(app.trim_end(),"truncated");
    fail("","app not recorded");
    fail("sys 0 0 a b\n","app not recorded");
    fail(&format!("{app}pkg 1 1 a b   \n"),"malformed line");
    fail(&format!("{app}pkg 1 1 a b\n"),"duplicate package");
    fail(&format!("{app}sys 0 1 a b\n"),"debuggable package");
    fail(&app.replace(" 13 "," 14 "),"unexpected app record");
    for v in ["013","+13","-0","13_0","9223372036854775808"] {
        fail(&app.replace(" 13 ", &format!(" {v} ")), "unexpected app record");
    }
    for sdk in ["032","+32","-32","65536","32:extra"] {
        fail(&app.replace("=32 ", &format!("={sdk} ")), "unexpected app record");
    }
    for (v,sdk) in [(i64::MIN,0),(0,u16::MAX),(i64::MAX,1),(-1,32)] {
        let row=app.replace(" 13 ",&format!(" {v} ")).replace("=32 ",&format!("={sdk} "));
        package::check_build(row.as_bytes(),"pkg",v,sdk,false).unwrap();
        if v==0 {
            for bad in ["-0","+0","00"] {
                let wrong=row.replace("none 0 0 ",&format!("none 0 {bad} "));
                assert!(package::check_build(wrong.as_bytes(),"pkg",v,sdk,false).is_err());
            }
        }
    }
    fail(&app.replace("/0/pkg","/0/pkgx"),"unexpected app record");
    fail(&app.replace(" @null"," @null unexpected"),"unexpected app record");
    fail(&format!("sys 0 0 a b {} \n{app}","ext ".repeat(100)),"malformed line");
    fail("sys 0 0 a\n","malformed line");
    assert_eq!(check(b"\xff\n",false).unwrap_err(),"packages.list: not UTF-8");
    assert_eq!(check(&vec![0xff;1048577],false).unwrap_err(),"packages.list: oversized");
    let mut large=String::new();
    for i in 0..256{large.push_str(&format!("system{i} 1 0 x y a b c d e f g h\r\n"));}
    large.push_str(app);
    FRESH.store(0,Relaxed);
    check(large.as_bytes(),false).unwrap();
    let calls=FRESH.load(Relaxed);
    assert!(calls<32,"one HashSet plus expected fields, observed {calls}");
    FRESH.store(0,Relaxed);
    check(app.as_bytes(),false).unwrap();
    let single=FRESH.load(Relaxed);
    println!("packages.list allocations single={single} mixed={calls}");
    assert_eq!(single,1,"only the set of package names");
}
"""

MEMORY = r"""
fn main(){test::run()}
mod test {
use std::{io::{self,Write},sync::{OnceLock,Mutex,atomic::{AtomicUsize,Ordering::SeqCst}}};
static COPIES:AtomicUsize=AtomicUsize::new(0);
static PASSES:AtomicUsize=AtomicUsize::new(0);
static SAMPLES:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
static LOG:Mutex<Vec<u8>>=Mutex::new(Vec::new());
struct Sink;
impl Write for Sink {
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        if MODE.load(SeqCst)>=2{return Err(io::ErrorKind::BrokenPipe.into());}
        LOG.lock().unwrap().extend_from_slice(b);Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
#[allow(unused_macros)]
macro_rules! eprintln {($($arg:tt)*)=>{writeln!(Sink,$($arg)*).unwrap()}}
#[derive(Debug,PartialEq)]
pub struct Process{pid:u32,start:u64,footprint:u64,threads:u32,fds:Option<u32>}
impl Clone for Process{
    fn clone(&self)->Self{
        COPIES.fetch_add(1,SeqCst);p(self.start,self.footprint,self.threads,self.fds)
    }
}
fn p(start:u64,footprint:u64,threads:u32,fds:Option<u32>)->Process{
    Process{pid:17,start,footprint,threads,fds}
}
fn counted(values:&[Process])->std::slice::Iter<'_,Process>{
    PASSES.fetch_add(1,SeqCst);values.iter()
}
fn uptime_ns()->io::Result<i64>{Ok(10_000_000_111)}
fn invalid()->io::Error{io::ErrorKind::InvalidData.into()}
#[derive(Default)]
struct Record {idle:OnceLock<Result<Idle,String>>}
mod session_usage {
    use super::*;
    pub fn snapshot()->io::Result<Vec<Process>>{
        SAMPLES.fetch_add(1,SeqCst);
        if MODE.load(SeqCst)%2==1{return Err(io::Error::other("tree"));}
        Ok(vec![p(1,9,2,None)])
    }
    pub fn shared_bytes(_:&[Process])->io::Result<u64>{Err(io::Error::other("regions"))}
}
"""
MEMORY_CASE = r"""
fn run_fixture(size:u64,identity:u64,presented:i64,threads:u32)->io::Result<Memory>{
    let mut observer=Observer::default();
    observer.add(Snapshot::new(vec![p(1,100,3,Some(0))]));
    let idle=Idle{at:10_000_000_100,end:10_000_000_117,
                  snapshot:Snapshot::new(vec![p(1,size,threads,None)]),shared:None};
    COPIES.store(0,SeqCst);
    observer.finish(idle,presented,17,identity)
}
pub fn run(){
    for (id,t,threads) in [(0,100,1),(2,100,1),(1,101,1),(1,100,0)]{
        assert!(run_fixture(50,id,t,threads).is_err());
    }
    PASSES.store(0,SeqCst);
    let sample=Snapshot::new(vec![p(1,9,2,None),p(2,11,3,Some(0))]);
    let passes=PASSES.load(SeqCst);
    assert_eq!((sample.bytes,sample.threads,sample.fds),(20,5,None));
    let mut copies=Vec::new();
    for size in [99,100,101]{
        let result=run_fixture(size,1,100,8).unwrap();
        copies.push(COPIES.load(SeqCst));
        assert_eq!((result.samples,result.fd_samples,result.max_fds),(2,1,Some(0)));
        assert_eq!((result.max_threads,result.idle.threads),(8,8));
        assert_eq!(result.peak.threads,if size>100{8}else{3});
        assert_eq!(result.individual[0].footprint,size.max(100));
        assert_eq!((result.idle_ns,result.inspection_ns),(10_000_000_000,17));
    }
    assert_eq!((passes,copies),(1,vec![0,0,2]),"aggregation and idle copies");
}
"""
IDLE_CASE = r"""
pub fn run(){
    for mode in [0,1,2,3]{
        MODE.store(mode,SeqCst);
        let r=Record::default();
        SAMPLES.store(0,SeqCst);
        LOG.lock().unwrap().clear();
        r.idle();r.idle();
        assert_eq!(SAMPLES.load(SeqCst),1);
        if mode%2==0 {
            assert_eq!(r.idle.get().unwrap().as_ref().unwrap().shared,None);
        } else {
            assert_eq!(r.idle.get().unwrap().as_ref().err().unwrap(),"tree");
        }
        let log=String::from_utf8(LOG.lock().unwrap().clone()).unwrap();
        match mode{
            0=>assert_eq!(log,"bench: regiões compartilhadas indisponíveis: regions\n"),
            1=>assert_eq!(log,"bench: repouso indisponível: tree\n".repeat(2)),
            _=>assert!(log.is_empty()),
        }
    }
}
"""

FIFO = r"""
use std::{fs::{self,File},io::{self,Read},os::unix::fs::{symlink,OpenOptionsExt},
          path::Path,sync::{Arc,atomic::{AtomicUsize,Ordering::SeqCst}}};
#[cfg(target_os="macos")]
mod libc{pub const O_NONBLOCK:i32=4;pub const O_NOFOLLOW:i32=0x100;}
#[cfg(target_os="linux")]
mod libc{pub const O_NONBLOCK:i32=0x800;pub const O_NOFOLLOW:i32=0x20000;}
fn blocked(read:impl FnOnce()->bool)->bool{
    // A private watchdog provides a byte then EOF if the implementation
    // waited for a writer. Bound this synthetic process even on missed EOF.
    std::thread::scope(|s|{
        let (finish,rx)=std::sync::mpsc::channel();
        let watcher=s.spawn(move ||{
            if rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok(){return false;}
            if let Ok(mut f)=File::options().write(true).custom_flags(libc::O_NONBLOCK).open("pipe"){
                std::io::Write::write_all(&mut f,b"x").unwrap();
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if rx.recv_timeout(std::time::Duration::from_secs(3)).is_err(){
                eprintln!("FIFO still waiting after synthetic writer");
                std::process::exit(1);
            }
            true
        });
        assert!(read());
        let _=finish.send(());
        watcher.join().unwrap()
    })
}
"""

ASSET = r"""
use std::alloc::{GlobalAlloc,Layout,System};
static MAX:AtomicUsize=AtomicUsize::new(0);
struct Counter;
// SAFETY: all requests are delegated unchanged. The allocation counter
// uses atomics only and cannot allocate while servicing the allocator.
unsafe impl GlobalAlloc for Counter{
    unsafe fn alloc(&self,l:Layout)->*mut u8{
        MAX.fetch_max(l.size(),SeqCst);
        unsafe {System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){unsafe {System.dealloc(p,l)}}
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{
        MAX.fetch_max(n,SeqCst);
        unsafe {System.realloc(p,l,n)}
    }
}
#[global_allocator] static COUNT:Counter=Counter;
struct Asset{build:&'static str,expected:&'static [u8]}
static EXPECTED:[u8;262145]=[17;262145];
static IMAGE:Asset=Asset{build:"asset",expected:&EXPECTED};
static LINK:Asset=Asset{build:"alias",expected:&EXPECTED};
static PIPE:Asset=Asset{build:"pipe",expected:&EXPECTED};
static DIRECTORY:Asset=Asset{build:".",expected:&EXPECTED};
fn main(){
    fs::write("asset",EXPECTED.as_slice()).unwrap();
    symlink("asset","alias").unwrap();
    MAX.store(0,SeqCst);
    assert_eq!(IMAGE.verified_path().unwrap(),Path::new("asset"));
    let largest=MAX.load(SeqCst);
    assert_eq!(LINK.verified_path().unwrap(),Path::new("alias"));
    fs::remove_file("asset").unwrap();
    let missing=IMAGE.verified_path().unwrap_err();
    assert_eq!(missing.kind(),io::ErrorKind::NotFound);
    let message=missing.to_string();
    assert!(message.contains("asset ausente") && message.contains("OUT_DIR"),"{message}");
    fs::write("asset",EXPECTED.as_slice()).unwrap();
    IMAGE.verified_path().unwrap();
    let mut changed=EXPECTED.to_vec();
    changed[262144]^=1;
    for bytes in [&changed[..],&EXPECTED[..262144],&[EXPECTED.as_slice(),b"!"].concat()[..]]{
        fs::write("asset",bytes).unwrap();
        let mismatch=IMAGE.verified_path().unwrap_err();
        assert_eq!(mismatch.kind(),io::ErrorKind::InvalidData);
        assert!(mismatch.to_string().contains("incompatível"));
    }
    fs::write("asset",EXPECTED.as_slice()).unwrap();
    IMAGE.verified_path().unwrap();
    assert!(DIRECTORY.verified_path().is_err());
    let waited=blocked(||PIPE.verified_path().is_err());
    assert!(!waited && largest<=65536,"waited={waited} largest={largest}");
}
"""

FONTS = r"""
static SHARES:AtomicUsize=AtomicUsize::new(0);
fn sha256_hex(bytes:&[u8])->String{if bytes==b"abcde"{"pin".into()}else{"wrong".into()}}
mod file{
    use super::*;
    pub fn shared_memory(size:u64,readonly:bool)->io::Result<(File,Option<File>)>{
        assert_eq!(size,16384);assert!(readonly);
        SHARES.fetch_add(1,SeqCst);
        Ok((File::create("writer")?,Some(File::open("writer")?)))
    }
    pub struct Pixels([u32;4096]);
    impl Pixels{
        pub fn canvas(_:&File,size:u64)->io::Result<Self>{
            assert_eq!(size,16384); Ok(Self([0;4096]))
        }
        pub fn pixels(&mut self)->&mut [u32]{&mut self.0}
    }
    impl Drop for Pixels{
        fn drop(&mut self){
            assert_eq!(self.0[0].to_ne_bytes(),*b"abcd");
            assert_eq!(self.0[1].to_ne_bytes(),[b'e',0,0,0]);
            assert!(self.0[2..].iter().all(|&x|x==0));
        }
    }
}
fn main(){
    let path=Path::new("map");
    symlink(path,"link").unwrap();
    for data in [b"abcd".as_slice(),b"abcdef",b"abXde"]{
        fs::write(path,data).unwrap();
        assert_eq!(share(path,"pin",5).unwrap_err().kind(),io::ErrorKind::InvalidData);
    }
    fs::write(path,b"abcde").unwrap();
    assert!(share(Path::new("link"),"pin",5).is_err());
    let waited=blocked(||share(Path::new("pipe"),"pin",5).is_err());
    assert_eq!(SHARES.load(SeqCst),0);
    assert_eq!(share(path,"pin",5).unwrap().1,5);
    assert_eq!(SHARES.load(SeqCst),1);
    assert!(!waited,"waited for FIFO writer");
}
"""
