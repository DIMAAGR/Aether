"""AET-251. Run the actual Darwin adapter in a process with its own FD limit."""

import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

from .allocations import FRESH_COUNTER
from .selecao import function

ROOT = Path(__file__).resolve().parents[2]
MAC = ROOT / "src/platforms/macos"


def probe(body):
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    version, = [item["version"] for item in packages if item["name"] == "libc"]
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp)
        (directory / "Cargo.toml").write_text(f"""
[workspace]
[package]
name = "rights_probe"
version = "0.0.0"
edition = "2024"
[features]
keystore = []
counter-audit = []
[dependencies]
libc = "={version}"
[[bin]]
name = "rights_probe"
path = "main.rs"
""")
        for module in ["fd_events", "in_transit", "unix_rights", "inet", "unix_stream", "directory_changes"]:
            (directory / f"{module}.rs").symlink_to(MAC / f"{module}.rs")
        # Count growth separately. Fresh allocation counts stay comparable to
        # the other probes, which intentionally do not count realloc.
        counter = FRESH_COUNTER.replace(
            "unsafe { System.realloc(ptr, layout, size) }",
            "GROW.fetch_add(1, Relaxed); unsafe { System.realloc(ptr, layout, size) }",
        )
        assert counter != FRESH_COUNTER
        (directory / "main.rs").write_text("#![allow(dead_code, unused_imports, unused_variables)]\n" + counter + r"""
static GROW: AtomicUsize = AtomicUsize::new(0);
mod inet;
mod unix_stream;
mod directory_changes;
mod fd_events;
mod in_transit;
mod unix_rights;
use std::{fs::File, io::{self, Read, Write}, os::{fd::{AsFd, OwnedFd, AsRawFd}, unix::net::UnixStream}};
use unix_rights::*;
fn main() -> io::Result<()> {
    let (tx, rx) = UnixStream::pair()?;
    rx.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    let file = File::open("/dev/null")?;
""" + body + "\n    Ok(())\n}\n")
        subprocess.run(
            ["cargo", "run", "--offline", "--quiet", "--target-dir", "target"],
            cwd=directory, check=True, timeout=45,
        )


class RightsCost(unittest.TestCase):
    def test_no_inspection_slot(self):
        probe(r"""
    let (mut peer, sent) = UnixStream::pair()?;
    let sent = File::from(OwnedFd::from(sent));
    let (read, receipt) = std::io::pipe()?;
    assert_eq!(send(tx.as_fd(), &[1], &[sent.as_fd(), receipt.as_fd()])?, 1);
    // SAFETY: change the limit of this disposable single-threaded probe only.
    let limit = libc::rlimit { rlim_cur: 64, rlim_max: 64 };
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) }, 0);
    let mut held = Vec::new();
    loop {
        match file.try_clone() {
            Ok(f) => held.push(f),
            Err(e) if e.raw_os_error() == Some(libc::EMFILE) => break,
            Err(e) => return Err(e),
        }
    }
    let regular = send_marked_file(tx.as_fd(), &file);
    drop(held.pop().unwrap());
    drop(held.pop().unwrap());
    let pair = receive_marked_descriptor(rx.as_fd());
    drop(held);
    eprintln!("full table send {regular:?}, two free slots receive {pair:?}");
    regular?;
    let mut delivered = pair?;
    delivered.write_all(b"x")?;
    let mut byte = [0];
    peer.read_exact(&mut byte)?;
    assert_eq!(byte, *b"x");
    drop(receipt);
    drop(read);
    assert!(receive_marked_descriptor(rx.as_fd()).is_ok());
""")

    def test_control_cost_and_limits(self):
        probe(r"""
    for count in [1, 2, LIMIT] {
        let files = vec![file.as_fd(); count];
        FRESH.store(0, Relaxed);
        let n = send(tx.as_fd(), &[1], &files)?;
        let sending = FRESH.load(Relaxed);
        assert_eq!(n, 1);
        FRESH.store(0, Relaxed);
        let (marker, got) = receive_marker(rx.as_fd())?.unwrap();
        let receiving = FRESH.load(Relaxed);
        eprintln!("fds={count} send={sending} recv={receiving}");
        assert_eq!((marker, got.len()), (1, count));
        for item in got {
            // SAFETY: fcntl only reads flags on this live file.
            let flags = unsafe { libc::fcntl(item.as_raw_fd(), libc::F_GETFD) };
            assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0);
        }
        assert_eq!((sending, receiving), (0, 1));
    }
    let extra = [file.as_fd(); LIMIT + 1];
    let error = send(tx.as_fd(), &[1], &extra).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    rx.set_nonblocking(true)?;
    assert_eq!(receive_marker(rx.as_fd()).unwrap_err().kind(), io::ErrorKind::WouldBlock);
""")

    def test_receipt_keeps_sender_alive(self):
        probe(r"""
    let (mut peer, sent) = UnixStream::pair()?;
    peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    send_marked_file(tx.as_fd(), &File::from(OwnedFd::from(sent)))?;
    let mut got = receive_marked_descriptor(rx.as_fd())?;
    got.write_all(b"!")?;
    let mut byte = [0];
    peer.read_exact(&mut byte)?;
    assert_eq!(byte, *b"!");
    drop(got);
    assert_eq!(peer.read(&mut byte)?, 0);
    assert_eq!(send(tx.as_fd(), &[1], &[file.as_fd(), file.as_fd()])?, 1);
    assert_eq!(receive_marked_descriptor(rx.as_fd()).unwrap_err().kind(), io::ErrorKind::InvalidData);
""")

    def test_one_block_per_header(self):
        probe(r"""
    let [tx, rx] = unix_stream::Connected::pair()?;
    let files = [file.as_fd(); LIMIT];
    assert_eq!(tx.send_files(b"y", &files)?, 1);
    GROW.store(0, Relaxed);
    let mut byte = [0];
    let message = rx.receive(&mut byte, false, true)?;
    let growth = GROW.load(Relaxed);
    assert!(!message.truncated && !message.control_truncated);
    assert_eq!((message.count, byte, message.files.len()), (1, *b"y", LIMIT));
    assert_eq!(tx.send_files(b"z", &[])?, 1);
    let plain = rx.receive(&mut byte, false, false)?;
    assert!(plain.files.is_empty());
    assert_eq!(byte, *b"z");
    assert_eq!(growth, 0);
""")

    def test_private_descriptor_owner(self):
        probe(r"""
    let [tx, rx] = unix_stream::Connected::pair()?;
    let queue = directory_changes::DirectoryChanges::new()?;
    let other = fd_events::new_queue()?;
    for fd in [tx.as_fd(), rx.as_fd(), queue.as_fd(), other.as_fd()] {
        // SAFETY: inspect the FD flag of each live borrowed descriptor.
        let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0);
    }
""")
        sources = ["fd_events", "directory_changes", "inet", "unix_stream", "unix_rights", "memory/file"]
        for function in ["libc::kqueue()", "libc::F_SETFD"]:
            owners = [path for path in sources if function in (MAC / f"{path}.rs").read_text()]
            self.assertEqual(owners, ["fd_events"])

    def test_backing_is_private_from_open(self):
        memory = (MAC / "memory/file.rs").read_text()
        code = memory[memory.index("pub(crate) fn temporary_directory()"):]
        code = code[:code.index("#[cfg(test)]")]
        digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
        hex_fn = digest[digest.index("pub(crate) fn append_hex("):].split("\n}", 1)[0] + "\n}"
        entropy = function((MAC / "process/mod.rs").read_text(), "entropy")
        probe("""
    use std::os::{fd::FromRawFd, unix::{ffi::OsStrExt, fs::MetadataExt}};
    mod shared { pub mod algorithms { pub mod digest { """ + hex_fn + """ } } }
    mod platforms { pub mod process { """ + entropy + """ } }
""" + code.replace("crate::shared::", "shared::").replace("crate::platforms::", "platforms::") + r"""
    let file = empty_backing()?;
    assert_eq!(file.metadata()?.nlink(), 0);
    // SAFETY: the backing is still owned here.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) };
    assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0);
""")
        self.assertIn("libc::O_CLOEXEC", code)
        self.assertNotIn("libc::F_SETFD", code)
