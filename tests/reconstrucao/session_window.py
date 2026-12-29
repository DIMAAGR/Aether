"""AET-241. Read synthetic logs through the actual Admin window, one case at a time."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ADMIN = Path(__file__).resolve().parents[2] / "interfaces/admin/src"

PROBE = r"""
use std::{alloc::{GlobalAlloc, Layout, System}, fs, io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, symlink}, path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed}};

static OPENS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static LINES: AtomicUsize = AtomicUsize::new(0);
static BIGGEST: AtomicUsize = AtomicUsize::new(0);
static MUTATE: AtomicUsize = AtomicUsize::new(0);

struct Meter;
#[global_allocator]
static ALLOC: Meter = Meter;
// SAFETY: System receives unmodified layouts and pointers. Atomics do not allocate.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        BIGGEST.fetch_max(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
const LOG: &str = "sample.stdout";
const W: usize = WINDOW as usize;
const B: usize = 1 << 16;
struct File(fs::File);
struct Options(fs::OpenOptions);
impl File {
    fn open(path: &Path) -> io::Result<Self> {
        OPENS.fetch_add(1, Relaxed);
        fs::File::open(path).map(File)
    }
    fn options() -> Options { Options(fs::File::options()) }
    fn metadata(&self) -> io::Result<fs::Metadata> { self.0.metadata() }
}
impl Options {
    fn read(&mut self, read: bool) -> &mut Self { self.0.read(read); self }
    fn custom_flags(&mut self, flags: i32) -> &mut Self { self.0.custom_flags(flags); self }
    fn open(&self, path: &Path) -> io::Result<File> {
        OPENS.fetch_add(1, Relaxed);
        self.0.open(path).map(File)
    }
}
impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match MUTATE.swap(0, Relaxed) {
            0 => (),
            1 => fs::File::options().write(true).open(LOG)?.set_len(0)?,
            2 => fs::File::options().write(true).open(LOG)?.set_len((B + 5) as u64)?,
            3 => fs::File::options().append(true).open(LOG)?.write_all(&vec![b'y'; 3*W])?,
            4 => fs::rename("fresh", LOG)?,
            _ => unreachable!(),
        }
        let n = self.0.read(buf)?;
        BYTES.fetch_add(n, Relaxed);
        Ok(n)
    }
}
// Darwin fcntl constants, for the standalone rustc pilot.
#[cfg(target_os="macos")]
mod libc { pub const O_NOFOLLOW:i32 = 0x100; pub const O_NONBLOCK:i32 = 4; }
#[cfg(target_os="linux")]
mod libc { pub const O_NOFOLLOW:i32 = 0o400000; pub const O_NONBLOCK:i32 = 0o4000; }
fn read(limit: usize) -> Vec<Line> {
    for c in [&OPENS, &BYTES, &LINES, &BIGGEST] { c.store(0, Relaxed); }
    tail(Path::new(LOG), "sample", limit)
}
fn put(data: &[u8]) { fs::write(LOG, data).unwrap(); }
fn main() {
    match std::env::args().nth(1).unwrap().as_str() {
        "boundary" => {
            for len in [W-1, W, W+1, W+B, W+2*B] {
                let start = len.saturating_sub(W);
                let mut data = vec![b'\n'; len];
                data[start..start+4].copy_from_slice(b"one\n");
                data[len-3..].copy_from_slice(b"end");
                put(&data);
                let got = read(2);
                assert_eq!(got.len(), 2, "len={len}");
                assert_eq!((got[0].number,got[0].text.as_str()), (start+1,"one"));
                assert_eq!((got[1].number,got[1].text.as_str()), (len-5,"end"));
            }
            let mut data = vec![b'x'; W+1];
            data[1..5].copy_from_slice(b"\nok\n");
            put(&data);
            assert_eq!(read(9)[0].number, 2);
        }
        "fragment" => {
            let mut data = vec![b'x'; W+8];
            data[..8].copy_from_slice(b"secret=Z");
            put(&data);
            assert!(read(1).is_empty(), "a continuation is not a line");
            *data.last_mut().unwrap() = b'\n';
            put(&data);
            assert!(read(1).is_empty());
            data.extend_from_slice(b"\n\nlast");
            put(&data);
            let lines = read(4);
            assert_eq!(lines.len(),1);
            assert_eq!((lines[0].number,lines[0].text.as_str()),(4,"last"));
            data.truncate(W+1);
            data[0] = b'\n';
            put(&data);
            assert_eq!(read(1)[0].number,2);
            put(b"\n\npassword=demo\n\nfinal");
            let lines = read(9);
            assert_eq!((lines[0].number, lines[0].text.as_str()), (3,"password=[redacted]"));
            assert_eq!(lines[1].number,5);
        }
        "snapshot" => {
            let len = W+B;
            for mode in [1,2,3,4] {
                let data = b"a\n".repeat(len/2);
                put(&data);
                fs::write("fresh", vec![b'b'; len]).unwrap();
                MUTATE.store(mode, Relaxed);
                let lines = read(9);
                assert!(lines.is_empty(), "unstable snapshot mode={mode}");
                assert!(BYTES.load(Relaxed)<=len);
                assert_eq!(MUTATE.load(Relaxed),0);
            }
            fs::rename(LOG, "old").unwrap();
            symlink("old", LOG).unwrap();
            assert!(read(1).is_empty());
            assert_eq!(BYTES.load(Relaxed),0);
            fs::remove_file(LOG).unwrap();
            assert!(std::process::Command::new("mkfifo").arg(LOG).status().unwrap().success());
            assert!(read(1).is_empty());
            assert_eq!(BYTES.load(Relaxed),0);
        }
        "budget" => {
            let count = W;
            put(&b"a\n".repeat(count));
            assert!(read(0).is_empty());
            assert_eq!(OPENS.load(Relaxed),0);
            assert_eq!(BYTES.load(Relaxed),0);
            for k in [1,400] {
                let lines = read(k);
                assert_eq!(LINES.load(Relaxed),k);
                assert_eq!(OPENS.load(Relaxed),1);
                assert_eq!(BYTES.load(Relaxed),2*count);
                assert!(BIGGEST.load(Relaxed) <= W, "allocation exceeds window");
                assert_eq!(lines.len(),k);
                for (i,l) in lines.iter().enumerate() {
                    assert_eq!(l.number,count-k+i+1);
                }
            }
            put(b"first\n\n\xff\nsecret=demo\n\n");
            let got = read(usize::MAX);
            assert_eq!(LINES.load(Relaxed),3);
            assert_eq!(got.len(),3);
            assert_eq!((got[1].number,got[1].text.as_str()),(3,"\u{fffd}"));
            assert_eq!((got[2].number,got[2].text.as_str()),(4,"secret=[redacted]"));
            put(b"");
            assert!(read(1).is_empty());
        }
        _ => unreachable!(),
    }
}
"""


class SessionWindow(unittest.TestCase):
    def pilot(self, case):
        journal = (ADMIN / "journal.rs").read_text()
        sessions = (ADMIN / "sessions/mod.rs").read_text()
        clean = journal[journal.index("pub fn clean("):journal.index("pub fn field(")]
        lines = sessions[sessions.rindex("#[derive", 0, sessions.index("pub enum Level")):
                         sessions.index("/// Milliseconds since midnight")]
        signature = "number: usize) -> Line {"
        self.assertEqual(lines.count(signature), 1)
        lines = lines.replace(signature, signature + " LINES.fetch_add(1, Relaxed);")
        limited = (ADMIN / "limited_file.rs").read_text()
        start = limited.index("struct FileVersion {")
        version = limited[limited.rindex("#[derive", 0, start):limited.index("/// A name", start)]
        # Keep the production opening code, with the same metered File as window.
        opening = limited[limited.index("pub(crate) fn regular"):limited.index("/// Standalone")]
        version += "mod limited_file { use super::*;\n" + opening + "}\n"
        begin = sessions.index("const WINDOW:")
        window = sessions[begin:sessions.index("#[cfg(test)]", begin)]
        with tempfile.TemporaryDirectory(prefix="aether-lines-") as folder:
            Path(folder, "probe.rs").write_text(PROBE + clean + lines + version + window)
            subprocess.run(["rustc", "--edition=2024", "-A", "dead_code", "probe.rs"],
                           cwd=folder, check=True, timeout=90)
            subprocess.run(["./probe", case], cwd=folder, check=True, timeout=15)

    def test_exact_boundary(self):
        self.pilot("boundary")

    def test_fragment_and_last_line(self):
        self.pilot("fragment")

    def test_snapshot_and_replacement(self):
        self.pilot("snapshot")

    def test_physical_budget(self):
        self.pilot("budget")
