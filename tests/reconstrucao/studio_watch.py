"""AET-241. Darwin file subscriptions and the Studio reacquisition decision."""
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

from .selecao import ROOT, pilot


WATCH = ROOT / "interfaces/admin/src/watch.rs"
STUDIO = ROOT / "interfaces/studio/src/studio/updates.rs"


def native(body, *, fail_wait=False):
    source = WATCH.read_text()
    if fail_wait:
        begin = source.index("fn wait(")
        end = source.index("\n}", begin) + 2
        source = source[:begin] + "fn wait(_: &OwnedFd) -> Option<libc::kevent> { None }" + source[end:]
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text())
    version, = [p["version"] for p in lock["package"] if p["name"] == "libc"]
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        (folder / "Cargo.toml").write_text(f"""
[workspace]
[package]
name = "watch_probe"
version = "0.0.0"
edition = "2024"
[[bin]]
name = "watch_probe"
path = "main.rs"
[profile.dev]
debug = 0
[dependencies]
libc = "={version}"
""")
        (folder / "watch.rs").write_text(source)
        (folder / "main.rs").write_text(r"""
#![allow(dead_code, unused_imports)]
use std::{fs::{self,File}, io::{self,Write}, os::fd::AsRawFd,
          path::PathBuf, sync::mpsc, time::{Duration,Instant}};
mod watch;
use watch::Watch;
const MAX: i32 = 128;
const TIMEOUT: Duration = Duration::from_secs(3);

fn descriptors() -> Vec<i32> {
    // F_GETFD queries the isolated process only and never takes ownership.
    (0..MAX).filter(|fd| unsafe {libc::fcntl(*fd,libc::F_GETFD)} >= 0).collect()
}
fn settled(before:&[i32]) {
    let until=Instant::now()+TIMEOUT;
    loop {
        let after=descriptors();
        if before==after {return;}
        assert!(Instant::now()<until,"residual descriptors {before:?} -> {after:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn main()->io::Result<()> {
""" + body + "\nOk(())\n}\n")
        subprocess.run(["cargo", "run", "--offline", "-j1", "--quiet", "--target-dir", "target"],
                       cwd=folder, check=True, timeout=60)


class StudioWatch(unittest.TestCase):
    def test_install_failure(self):
        src = STUDIO.read_text().split("async fn pump(", 1)[1]
        start = src.index("        if watch.as_ref()")
        install = src[start:src.index("        let count = watch.", start)]
        pilot(r"""
use std::sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}};
#[derive(Clone,Default)]
struct Wake(Arc<AtomicUsize>);
impl Wake {
    fn try_send(&self,_:())->Result<(),()>{self.0.fetch_add(1,Relaxed);Ok(())}
}
mod aether_admin {pub mod watch {
    pub struct Watch(pub usize);
    impl Watch {
        pub fn new(paths:&[usize],_:impl Fn()+Send+'static)->Result<Self,()>{
            if paths[0]==0 {Err(())} else {Ok(Self(paths[0]))}
        }
        pub fn failed(&self)->bool {self.0==9}
        pub fn covers(&self,paths:&[usize])->bool {self.0==paths[0]}
    }
}}
fn main(){
    let wake=Wake::default();
    let mut watch:Option<aether_admin::watch::Watch>=None;
    let mut total=vec![];
    for item in [0,0,0,0,0,1,1,0,2] {
        let paths=vec![item];
""" + install + r"""
        total.push(wake.0.load(Relaxed));
        assert_eq!(watch.is_some(),item!=0);
    }
    println!("compensating wakes {total:?}");
    assert_eq!(total,[0,0,0,0,0,1,1,1,2]);
    watch=Some(aether_admin::watch::Watch(9));
    let paths=vec![9];
""" + install + r"""
    assert!(watch.is_none());
    assert_eq!(wake.0.load(Relaxed),2);
}
""")
        # An already queued signal from a retired watcher must not defeat
        # the recovery delay on a failed installation or dead listener.
        retry = src.split("let count = watch.", 1)[1].split("woken.recv()", 1)[0]
        self.assertIn("watch.is_none()", retry)
        self.assertIn(".await;", retry)
        self.assertIn("continue;", retry)

    @unittest.skipUnless(sys.platform == "darwin", "Darwin kqueue")
    def test_partial(self):
        native(r"""
    let paths:Vec<_>=(0..8).map(|i|PathBuf::from(format!("own-{i}"))).collect();
    for p in &paths {File::create(p)?;}
    let file=File::open(&paths[0])?;
    // Only this disposable child is restricted, before the first watcher.
    let cap=libc::rlimit{rlim_cur:MAX as _,rlim_max:MAX as _};
    assert_eq!(unsafe{libc::setrlimit(libc::RLIMIT_NOFILE,&cap)},0);
    let baseline=descriptors();
    let mut full=vec![];
    loop {
        match file.try_clone(){
            Ok(f)=>full.push(f),
            Err(e) if e.raw_os_error()==Some(libc::EMFILE)=>break,
            Err(e)=>return Err(e),
        }
    }
    full.truncate(full.len()-4);
    let constrained=descriptors();
    let result=Watch::new(&paths,||{});
    assert_eq!(result.err().and_then(|e|e.raw_os_error()),Some(libc::EMFILE));
    settled(&constrained);
    drop(full);
    settled(&baseline);
    let recovered=Watch::new(&paths,||{})?;
    assert_eq!(recovered.files(),paths.len());
    assert!(recovered.covers(&paths));
    drop(recovered);
    settled(&baseline);
""")

    @unittest.skipUnless(sys.platform == "darwin", "Darwin kqueue")
    def test_missing_root(self):
        native(r"""
    let absent=PathBuf::from("new-root");
    let journal=absent.join("journal");
    let targets=[absent.clone(),journal.clone()];
    let before=descriptors();
    assert!(Watch::new(&targets,||{}).is_err());
    settled(&before);
    fs::create_dir(&absent)?;
    let (tx,rx)=mpsc::channel();
    let watch=Watch::new(&targets,move || {let _=tx.send(());})?;
    assert_eq!(watch.files(),1);
    assert!(watch.covers(&targets));
    File::create(&journal)?;
    rx.recv_timeout(TIMEOUT).unwrap();
    assert!(!watch.covers(&targets));
    drop(watch);
    settled(&before);
""")

    @unittest.skipUnless(sys.platform == "darwin", "Darwin kqueue")
    def test_lifetime(self):
        native(r"""
    let a=PathBuf::from("a");
    let b=PathBuf::from("b");
    let mut output=File::create(&a)?;
    File::create(&b)?;
    let before=descriptors();
    let (tx,rx)=mpsc::channel();
    let watch=Watch::new(&[a.clone(),b.clone(),a.clone()],move || {let _=tx.send(());})?;
    assert_eq!(watch.files(),2);
    assert!(watch.covers(&[b.clone(),a.clone()]));
    assert_eq!(descriptors().len(),before.len()+3);
    output.write_all(b"event\n")?;
    rx.recv_timeout(TIMEOUT).unwrap();
    assert!(watch.covers(&[a.clone(),b.clone()]));
    for _ in 0..8 {output.write_all(b"burst\n")?;}
    File::create("tmp")?;
    fs::rename("tmp",&a)?;
    assert!(!watch.covers(&[a,b]));
    drop(watch);
    let until=Instant::now()+TIMEOUT;
    while rx.recv_timeout(TIMEOUT).is_ok(){assert!(Instant::now()<until);}
    assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    settled(&before);
""")

    @unittest.skipUnless(sys.platform == "darwin", "Darwin kqueue")
    def test_wait_failure(self):
        native(r"""
    let path=PathBuf::from("observed");
    File::create(&path)?;
    let paths=[path];
    let before=descriptors();
    let (tx,rx)=mpsc::channel();
    let watch=Watch::new(&paths,move ||{let _=tx.send(());})?;
    assert_eq!(rx.recv_timeout(TIMEOUT),Ok(()));
    assert!(!watch.covers(&paths));
    assert_eq!(watch.files(),0);
    drop(watch);
    settled(&before);
""", fail_wait=True)
