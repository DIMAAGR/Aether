"""Exercise managed Gate OUT without starting a hosted service."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT
from .cancel import poll_impl


COMMON = r"""
#![allow(dead_code, unused_imports)]
use std::{fs::File, io::{self, Read, Write}, path::{Path, PathBuf},
          sync::{Arc, OnceLock}, time::Duration,
          os::{fd::{AsFd, BorrowedFd}, unix::net::UnixStream}};

fn scenario() -> String { std::env::args().nth(1).unwrap() }
"""

SERVER = r"""
use std::fs;
const SHUTDOWN: u8 = b'S';
struct DispatchGate;
impl DispatchGate {
    fn preflight(&self) -> io::Result<()> { Ok(()) }
    fn unlock(&self) -> io::Result<()> { Ok(()) }
}
mod volume {
    use super::*;
    pub struct Binding;
    impl Binding { pub fn checked(&self, _: &Path) -> io::Result<()> { Ok(()) } }
}
fn prepare(_: &Path) -> io::Result<()> { Ok(()) }
fn log(root: &Path, name: &str) -> io::Result<File> { File::create(root.join(name)) }
fn log_reader(root: &Path, name: &str, _: &File) -> io::Result<File> {
    File::open(root.join(name))
}
struct Command;
impl Command {
    fn env(&mut self, _: &str, _: &str) {}
    fn stdout(&mut self, _: File) -> &mut Self { self }
    fn stderr(&mut self, _: File) {}
    fn spawn(&mut self) -> io::Result<Child> {
        Ok(Child { stdin: Some(OpenPipe(Vec::new())) })
    }
}
struct OpenPipe(Vec<u8>);
impl Write for OpenPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> { self.0.write(buf) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
impl AsFd for OpenPipe { fn as_fd(&self) -> BorrowedFd<'_> { unreachable!() } }
mod unix_rights {
    use super::*;
    pub fn send_marked_file(_: BorrowedFd<'_>, _: &File) -> io::Result<()> { unreachable!() }
}
struct Child { stdin: Option<OpenPipe> }
impl Child {
    fn id(&self) -> u32 { 711 }
    fn try_wait(&self) -> io::Result<Option<()>> { Ok(None) }
}
struct Running(Child);
""" + poll_impl("()") + r"""
impl Drop for Running {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(self.0.stdin.as_ref().unwrap().0, b"\x05idPS");
            File::create_new("collected").unwrap();
        }
    }
}
mod services {
    use super::*;
    pub fn request(control: &mut UnixStream, _: &mut Running, service: bool, op: u8)
        -> io::Result<bool> {
        assert!(service && op == b'T');
        control.write_all(&(-15i32).to_le_bytes())?;
        Ok(true)
    }
}
mod child_sample {
    use super::*;
    pub fn record(_: &Path, _: &mut Running, _: ChildEvent) -> io::Result<()> { Ok(()) }
    pub fn mark(_: &Path, event: &str) -> io::Result<()> {
        if event == "session.drain.completed" {
            File::create_new("marked")?;
            if scenario() == "mark" { return Err(io::ErrorKind::PermissionDenied.into()); }
        }
        Ok(())
    }
}
static CLOSED: std::sync::Barrier = std::sync::Barrier::new(2);
fn await_power(_: &Path, _: &mut Running) -> io::Result<String> {
    if scenario() == "control" { CLOSED.wait(); }
    if scenario() == "power" { return Err(io::ErrorKind::TimedOut.into()); }
    Ok("shutdown,probe".into())
}
fn wait_for_user(_: &mut File, _: u32, _: &UnixStream,
                 _: impl FnMut(&'static str) -> io::Result<()>) -> io::Result<()> { Ok(()) }

mod managed {
    use super::*;
    /* BODY */
    pub fn run(control: UnixStream) -> io::Result<()> {
        let plan = Plan { command: Command, step: Step::Select(5), identity: b"id".to_vec(),
            cache: Some(Arc::new(OnceLock::from(false))), dispatch: DispatchGate, trace: true };
        Server { plan, control, binding: volume::Binding, logs: ".".into(), store: ".".into() }.serve()
    }
}
fn main() -> io::Result<()> {
    fs::create_dir_all("session/data/system")?;
    let mode = scenario();
    if mode == "residue" { File::create("session/data/system/blocked.tmp")?; }
    let (mut peer, control) = UnixStream::pair()?;
    peer.set_read_timeout(Some(Duration::from_secs(3)))?;
    let worker = std::thread::spawn(move || managed::run(control));
    peer.write_all(b"BVQ")?;
    let mut first = [0; 6];
    peer.read_exact(&mut first)?;
    assert_eq!(&first[..4], &711u32.to_le_bytes());
    assert_eq!(&first[4..], b"++");
    peer.write_all(b"S")?;
    if mode == "control" {
        drop(peer);
        CLOSED.wait();
        assert_eq!(worker.join().unwrap().unwrap_err().kind(), io::ErrorKind::BrokenPipe);
        assert!(Path::new("collected").exists() && Path::new("marked").exists());
        return Ok(());
    }
    let expected = match mode.as_str() {
        "power" => Some(io::ErrorKind::TimedOut),
        "residue" => Some(io::ErrorKind::Other),
        "mark" => Some(io::ErrorKind::PermissionDenied),
        _ => None,
    };
    if let Some(kind) = expected {
        assert_eq!(worker.join().unwrap().unwrap_err().kind(), kind);
        assert_eq!(peer.read(&mut [0])?, 0);
    } else {
        let mut reply = [0];
        peer.read_exact(&mut reply)?;
        assert_eq!(&reply, b"+");
        peer.write_all(b"T")?;
        let mut status = [0; 4];
        peer.read_exact(&mut status)?;
        assert_eq!(i32::from_le_bytes(status), -15);
        worker.join().unwrap()?;
    }
    assert!(Path::new("collected").exists());
    assert_eq!(Path::new("marked").exists(), !matches!(mode.as_str(), "power" | "residue"));
    Ok(())
}
"""

WALK = r"""
use std::{ffi::OsString, os::unix::{ffi::OsStringExt, fs::symlink}, sync::atomic::{AtomicUsize, Ordering}};
static PATHS: AtomicUsize = AtomicUsize::new(0);
mod fs {
    use super::*;
    pub struct Entry(std::fs::DirEntry);
    impl Entry {
        pub fn path(&self) -> PathBuf {
            if self.0.file_type().unwrap().is_file() { PATHS.fetch_add(1, Ordering::Relaxed); }
            self.0.path()
        }
        pub fn file_type(&self) -> io::Result<std::fs::FileType> { self.0.file_type() }
        pub fn file_name(&self) -> OsString {
            // APFS rejects this byte at create time. Inject at the DirEntry boundary.
            if self.0.file_name() == "bad-name" { OsString::from_vec(b"z\xff.tmp".to_vec()) }
            else { self.0.file_name() }
        }
    }
    pub fn read_dir(dir: &Path) -> io::Result<Vec<io::Result<Entry>>> {
        let mut entries = std::fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        let mut result: Vec<_> = entries.into_iter().map(|e| Ok(Entry(e))).collect();
        if dir == Path::new("late") { result.push(Err(io::ErrorKind::PermissionDenied.into())); }
        Ok(result)
    }
}
/* BODY */
fn main() -> io::Result<()> {
    let root = Path::new("system");
    std::fs::create_dir_all(root.join("a/b/c/d"))?;
    File::create(root.join("a/b/c/d/too_deep.new"))?;
    File::create(root.join("user.reservecopy"))?;
    symlink("a/b/c/d/too_deep.new", root.join("alias.tmp"))?;
    verify_drained(root)?;
    assert_eq!(PATHS.load(Ordering::Relaxed), 0);
    std::fs::create_dir("late")?;
    File::create("late/found.tmp")?;
    assert_eq!(verify_drained(Path::new("late")).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(PATHS.swap(0, Ordering::Relaxed), 1);
    File::create(root.join("a/b/c/first.new"))?;
    File::create(root.join("bad-name"))?;
    for i in 0..128 { File::create(root.join(format!("entry-{i}.tmp")))?; }
    let error = verify_drained(root).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Other);
    assert_eq!(error.to_string(), "drenagem incompleta: 130 escrita(s) interrompida(s), primeira a/b/c/first.new");
    assert_eq!(PATHS.load(Ordering::Relaxed), 1, "regular file paths materialized");
    Ok(())
}
"""


class ManagedDrain(unittest.TestCase):
    def pilot(self, template, modes):
        source = (ROOT / "src/core/app/activity/binder_domain/managed.rs").read_text()
        drain = source[source.index("fn verify_drained("):source.index("const STAGES")]
        body = drain
        if template == SERVER:
            body += source[source.index("#[derive(Debug"):source.index("fn recovery(")]
            body += source[source.index("pub(super) struct Server"):source.index("fn prepare(")]
            body += source[source.index("impl Server {"):source.index("#[cfg(test)]")]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            probe = root / "probe.rs"
            contract = ROOT / "src/core/contracts/diagnostic_event.rs"
            events = f'#[path="{contract}"] mod diagnostic_event;\nuse diagnostic_event::ChildEvent;\n'
            keys = ROOT / "src/core/constants/environment/session.rs"
            events += f'#[path="{keys}"] mod env_keys;\n'
            logs = ROOT / "src/core/constants/logs.rs"
            units = ROOT / "src/core/constants/units/mod.rs"
            events += f'#[path="{units}"] mod units;\n'
            events += f'#[path="{logs}"] mod log_files;\n'
            probe.write_text(COMMON + events + template.replace("/* BODY */", body))
            binary = root / "probe"
            subprocess.run(["rustc", "--edition=2024", probe, "-o", binary], check=True)
            for mode in modes:
                with self.subTest(mode=mode):
                    cwd = root / mode
                    cwd.mkdir()
                    if mode == "broken":
                        reader, writer = os.pipe()
                        os.close(reader)
                        with os.fdopen(writer, "wb") as sink:
                            result = subprocess.run([binary, mode], cwd=cwd, stderr=sink, timeout=8)
                    else:
                        result = subprocess.run([binary, mode], cwd=cwd, stderr=subprocess.PIPE, timeout=8)
                        expected = (b"managed: framework shutdown shutdown,probe, drain verified\n"
                                    if mode in ("normal", "control") else b"")
                        self.assertEqual(result.stderr, expected, result.stderr.decode(errors="replace"))
                    self.assertEqual(result.returncode, 0)

    def test_shutdown_ack(self):
        self.pilot(SERVER, ["normal", "power", "residue", "mark", "control", "broken"])

    def test_first_residue(self):
        self.pilot(WALK, ["walk"])
