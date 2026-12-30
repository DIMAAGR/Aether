"""AET-165. Diagnostic sinks can fail together while Health is serving."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot


class Loss(unittest.TestCase):
    def test_failed_reporter(self):
        source = (ROOT / "src/core/app/activity/gate_trace.rs").read_text()
        # Run the complete worker entry point with a deterministic service
        # and replace only the clock and output device. stderr really fails.
        entry = source[source.index("pub fn traced_health("):source.index("#[cfg(test)]")]
        pilot(r"""
use std::{io::{self, Write}, os::{fd::OwnedFd, unix::net::UnixStream},
          process::{Command, Stdio}, sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static CLOCK: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
static CLOSED: AtomicUsize = AtomicUsize::new(0);
pub struct File;
impl Write for File {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        WRITES.fetch_add(1,SeqCst);
        if mode() == "short" { Ok(bytes.len()-1) } else { Err(io::ErrorKind::BrokenPipe.into()) }
    }
    fn flush(&mut self) -> io::Result<()> { unreachable!() }
}
impl Drop for File {
    fn drop(&mut self) { CLOSED.fetch_add(1,SeqCst); }
}
struct Observation { consumers: usize, generation: u64, resources: usize }
fn mode() -> String { std::env::args().nth(1).unwrap() }
fn uptime_ns() -> io::Result<i64> {
    CLOCK.fetch_add(1,SeqCst);
    if mode() == "clock" { Err(io::ErrorKind::InvalidData.into()) } else { Ok(7) }
}
mod process { pub fn pid() -> i32 { 42 } }
mod health {
    use super::*;
    pub fn serve_observed(_:UnixStream,mut observer: impl FnMut(Observation)) -> io::Result<()> {
        let mut delivered = 0;
        for (generation,consumers) in [(0,0),(1,1),(1,2),(1,1),(1,0),(2,1),(2,0)] {
            observer(Observation{consumers,generation,resources:usize::from(consumers>0)});
            assert_eq!(CLOSED.load(SeqCst),1);
            delivered += 1;
        }
        assert_eq!(delivered,7);
        Err(io::ErrorKind::ConnectionReset.into())
    }
}
""" + function(source, "append").replace("pub(super) fn", "fn") + "\n" + function(source, "emit") + "\n" + entry + r"""
fn main() {
    if std::env::args().len()==1 {
        for failure in ["short","broken","clock"] {
            let captured = Command::new(std::env::current_exe().unwrap())
                .arg(failure).arg("capture").output().unwrap();
            assert!(captured.status.success());
            let text = String::from_utf8(captured.stderr).unwrap();
            assert_eq!(text.lines().count(),1);
            assert!(text.starts_with("health: qgk trace lost: "));
            let (rx,tx) = UnixStream::pair().unwrap();
            drop(rx);
            let status = Command::new(std::env::current_exe().unwrap())
                .arg(failure).stderr(Stdio::from(OwnedFd::from(tx))).status().unwrap();
            assert!(status.success(), "Health failed after {failure} and a closed stderr: {status}");
        }
    } else {
        let (_peer, channel) = UnixStream::pair().unwrap();
        if std::env::args().len()==2 {
            assert!(writeln!(io::stderr(), "probe").is_err());
        }
        let err = traced_health(channel, File).unwrap_err();
        assert_eq!(err.kind(),io::ErrorKind::ConnectionReset);
        assert_eq!(CLOCK.load(SeqCst),1);
        assert_eq!(WRITES.load(SeqCst),usize::from(mode()!="clock"));
        assert_eq!(CLOSED.load(SeqCst),1);
    }
}
""")
