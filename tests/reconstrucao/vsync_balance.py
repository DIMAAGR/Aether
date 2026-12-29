"""R165-VSB. Local ownership and collection, independent of event delivery."""
from pathlib import Path
import unittest

from .selecao import pilot


DISPLAY = Path(__file__).resolve().parents[2] / "src/subsystems/android/display"


def harness():
    def part(path, start, end):
        source = (DISPLAY / path).read_text()
        at = source.index(start)
        return source[at:source.index(end, at)]

    return r"""
use std::{fs::File, io::{self, ErrorKind, Read}, os::{fd::{AsFd, OwnedFd, BorrowedFd},
    unix::net::UnixStream}, sync::{Arc, Weak, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}},
    thread::JoinHandle, time::Duration};
struct PrivateDisplay {
    lifetime: Arc<DisplayLifetime>,
    vsync_connections: Arc<AtomicUsize>,
    reader: File,
}
struct DisplayRevocation(Weak<DisplayLifetime>);
""" + part("mod.rs", "type DisplayLifetime", "/// Immutable").replace(
        '#[cfg(any(feature = "keystore", test))]', ''
    ) + part("geometry.rs", "impl VsyncReceipt", "impl DisplayConfiguration") + """
impl PrivateDisplay {
""" + part("session.rs", "pub(crate) fn collect_vsync_on_drop", "/// Bind a host") + """
}
""" + part("session.rs", "impl Drop for PrivateDisplay", "impl DisplayView") + """
mod vsync {
use super::*;
""" + part("vsync/mod.rs", "const MAX_CONNECTIONS:", "\n") + """
""" + part("vsync/mod.rs", "struct Connection(", "\n") + """
mod subscriptions {
use super::*;
""" + part("vsync/subscriptions.rs", "impl Drop for Connection", "impl Drop for BitTubeSender") + part(
        "vsync/subscriptions.rs", "pub(in super::super) fn connect(", "fn serve("
    ) + r"""
}
pub(super) use subscriptions::connect;
}
type Connected = UnixStream;
trait Wrap: Sized { fn new(x: Self) -> io::Result<Self> { Ok(x) } }
impl Wrap for Connected {}
type Refresh = ();
type BitTubeSender = ();
const CLIENT: usize = 1;
const REVOKED: usize = 2;
static FAIL: AtomicBool = AtomicBool::new(false);
struct ReadQueue;
impl ReadQueue {
    fn new() -> io::Result<Self> {
        if FAIL.load(Relaxed) { Err(ErrorKind::InvalidData.into()) } else { Ok(Self) }
    }
    fn change(&self, _: BorrowedFd<'_>, _: Option<usize>) -> io::Result<()> { Ok(()) }
}
fn serve(_: Connected, mut revoked: File, _: Weak<DisplayLifetime>, _: ReadQueue,
         _: Refresh, _: Option<BitTubeSender>) -> io::Result<()> {
    assert_eq!(revoked.read(&mut [0u8]).unwrap(), 0);
    // A failed delivery is distinct from joining the worker.
    Err(ErrorKind::BrokenPipe.into())
}
fn display() -> PrivateDisplay {
    let (rx, tx) = UnixStream::pair().unwrap();
    rx.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    PrivateDisplay {
        lifetime: Arc::new(Mutex::new(DisplayState { writer: Some(tx.into()), vsync_workers: None })),
        vsync_connections: Arc::new(AtomicUsize::new(0)),
        reader: File::from(OwnedFd::from(rx)),
    }
}
fn open(d: &PrivateDisplay) -> io::Result<UnixStream> {
    vsync::connect(d.reader.try_clone()?, Arc::downgrade(&d.lifetime), (), &d.vsync_connections, None)
}
"""


class VsyncBalance(unittest.TestCase):
    def test_residue(self):
        pilot(harness() + r"""
fn main() {
    let mut d = display();
    let receipt = d.collect_vsync_on_drop().unwrap();
    let count = d.vsync_connections.clone();
    let _client = open(&d).unwrap();
    count.fetch_add(1, Relaxed); // simulate one missing release
    drop(d);
    assert_eq!(count.load(Relaxed), 1);
    assert!(receipt.finish().is_err(), "receipt accepted a residual reservation");
}
""")

    def test_lifetime(self):
        pilot(harness() + r"""
fn main() {
    for _ in 0..2 {
        let mut d = display();
        let receipt = d.collect_vsync_on_drop().unwrap();
        let revocation = DisplayRevocation(Arc::downgrade(&d.lifetime));
        let count = d.vsync_connections.clone();
        assert_eq!(count.load(Relaxed), 0);
        assert!(d.lifetime.lock().unwrap().vsync_workers.as_ref().unwrap().workers.is_empty());
        let _clients = [open(&d).unwrap(), open(&d).unwrap()];
        assert_eq!(count.load(Relaxed), 2);
        assert!(d.collect_vsync_on_drop().is_err());
        revocation.revoke();
        assert_eq!(open(&d).unwrap_err().kind(), ErrorKind::NotConnected);
        drop(d);
        receipt.finish().unwrap();
        assert_eq!(count.load(Relaxed), 0);
        assert!(revocation.0.upgrade().is_none());
    }
}
""")

    def test_rollback(self):
        pilot(harness() + r"""
fn main() {
    let mut d = display();
    let receipt = d.collect_vsync_on_drop().unwrap();
    let count = d.vsync_connections.clone();
    FAIL.store(true, Relaxed);
    assert_eq!(open(&d).unwrap_err().kind(), ErrorKind::InvalidData);
    assert_eq!(count.load(Relaxed), 0);
    FAIL.store(false, Relaxed);
    let _clients: Vec<_> = (0..16).map(|_| open(&d).unwrap()).collect();
    assert_eq!(open(&d).unwrap_err().kind(), ErrorKind::WouldBlock);
    assert_eq!(count.load(Relaxed), 16);
    d.lifetime.lock().unwrap().vsync_workers.as_mut().unwrap().failed = true;
    count.fetch_add(1, Relaxed);
    drop(d);
    assert_eq!(count.load(Relaxed), 1);
    assert_eq!(receipt.finish().unwrap_err().to_string(), "vsync worker panicked during collection");
}
""")
