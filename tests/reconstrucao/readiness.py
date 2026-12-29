"""AET-241. Real readiness reader and Darwin filters in a private process."""
import json
import unittest

from .selecao import ROOT
from .studio_watch import native


def run_probe(case):
    host = ROOT / "src/platforms/macos"
    core = ROOT / "src/core/app/activity"
    fd = (host / "fd_events.rs").read_text()
    fd = fd[fd.index("pub(crate) fn close_on_exec("):fd.index("impl ReadQueue {")]
    marker = (core / "trace_match.rs").read_text().split("#[cfg(test)]")[0]
    wait = (core / "readiness.rs").read_text().split("// Temporary transport")[0]
    wait = wait[wait.index("const MAX_LINE:"):]
    count = "line.extend_from_slice(bytes);"
    assert wait.count(count) == 1
    wait = wait.replace(count, "COPIED.fetch_add(bytes.len(), Relaxed); " + count)
    needle = "let mut shift ="
    assert marker.count(needle) == 1
    marker = marker.replace(needle, "super::TABLES.fetch_add(1, super::Relaxed); " + needle)
    native(r"""
mod reader {
    use std::{fs::File, io::{self, Read}, os::{fd::AsFd,unix::net::UnixStream},
              sync::atomic::{AtomicUsize, Ordering::Relaxed},time::{Duration,Instant}};
    pub static TABLES: AtomicUsize=AtomicUsize::new(0);
    pub static COPIED: AtomicUsize=AtomicUsize::new(0);
    mod fd_events {
        use std::{io, os::fd::{AsFd,AsRawFd,FromRawFd,OwnedFd,BorrowedFd}};
""" + fd + "\n}\n#[path=" + json.dumps(str(host / "trace.rs"), ensure_ascii=False) + r"""]
pub mod trace;
use trace::Watch;
mod trace_match {
""" + marker + "\n}\n" + wait + r"""
}
use std::{sync::atomic::Ordering::Relaxed,io::{ErrorKind,Read,Seek},os::{fd::AsFd,unix::net::UnixStream}};
use reader::{TABLES,COPIED};
let pid=std::process::id();
let until=||Instant::now()+TIMEOUT;
let fixture=|bytes:&[u8]| -> io::Result<File> {
    fs::write("ready",bytes)?;
    File::open("ready")
};
""" + case)


class Readiness(unittest.TestCase):
    def test_modes(self):
        run_probe(r"""
let table=||TABLES.swap(0,Relaxed);
reader::resolved(&mut fixture(b"prefix ready\nready\n")?,pid,b"ready")?;
let exact=table();
reader::wait(&mut fixture(b"prefix ready \t\r\n")?,pid,b"ready",true,true,until())?;
let suffix=table();
reader::wait(&mut fixture(b"x\nababa\n\xffababa\x80\n")?,pid,b"\xffababa",false,true,until())?;
let contains=table();
let mut empty=fixture(b"x")?;
assert_eq!(reader::wait(&mut empty,pid,b"long",false,false,Instant::now()).unwrap_err().kind(),ErrorKind::TimedOut);
let expired=table();
for (id,marker) in [(0,&b"ok"[..]),(pid,b""),(pid,b"a\n")] {
    assert_eq!(reader::wait(&mut empty,id,marker,false,false,until()).unwrap_err().kind(),ErrorKind::InvalidInput);
}
assert_eq!(reader::resolved(&mut File::open(".")?,pid,b"ok").unwrap_err().kind(),ErrorKind::InvalidInput);
let mut failed=fixture(b"Exception in thread \"main\" abort\nok\n")?;
assert_eq!(reader::resolved(&mut failed,pid,b"ok").unwrap_err().kind(),ErrorKind::Other);
assert_eq!((exact,suffix,contains,expired),(0,0,1,0));
""")

    def test_borrow(self):
        run_probe(r"""
let mut log=fixture(b"a\n\nbb\nready\n")?;
let mut seen=Vec::new();
reader::observe(&mut log,pid,None,until(),|line,deadline|{
    seen.push(line.to_vec());
    if line==b"bb" {*deadline=until();}
    Ok(line==b"ready")
})?;
assert_eq!(seen,[b"a".as_slice(),b"",b"bb",b"ready"]);
let whole=COPIED.swap(0,Relaxed);
let mut bytes=b"x\n".repeat(32767);
bytes.extend_from_slice(b"ready\nend\n");
let mut log=fixture(&bytes)?;
let mut n=0;
reader::observe(&mut log,pid,None,until(),|line,_|{
    n+=1;
    assert_eq!(line,if n<=32767 {b"x".as_slice()} else if n==32768 {b"ready".as_slice()} else {b"end"});
    Ok(line==b"end")
})?;
assert_eq!(n,32769);
assert_eq!(log.stream_position()?,bytes.len() as u64);
let split=COPIED.swap(0,Relaxed);
let mut limit=vec![b'z';1<<20];
limit.extend_from_slice(b"\n");
reader::observe(&mut fixture(&limit)?,pid,None,until(),|line,_|Ok(line.len()==1<<20))?;
limit.insert(0,b'z');
assert_eq!(reader::observe(&mut fixture(&limit)?,pid,None,until(),|_,_|Ok(true)).unwrap_err().kind(),ErrorKind::InvalidData);
assert_eq!((whole,split),(0,5));
""")

    def test_darwin(self):
        run_probe(r"""
use std::process::Command;
let initial=descriptors();
assert_ne!(pid,0);
{
    let log=fixture(b"")?;
    let (control,mut remote)=UnixStream::pair()?;
    let mut child=Command::new("/bin/cat").stdin(std::process::Stdio::piped()).spawn()?;
    let queue=reader::trace::Watch::new(&log,child.id(),Some(control.as_fd()))?;
    let mut writer=File::options().append(true).open("ready")?;
    writer.write_all(b"part")?;
    assert!(!queue.producer_exited(until())?);
    assert_eq!(queue.producer_exited(Instant::now()).unwrap_err().kind(),ErrorKind::TimedOut);
    remote.write_all(b"x")?;
    assert_eq!(queue.producer_exited(until()).unwrap_err().kind(),ErrorKind::ConnectionAborted);
    drop(queue);
    let queue=reader::trace::Watch::new(&log,child.id(),None)?;
    drop(child.stdin.take());
    let exited=queue.producer_exited(until());
    assert!(child.wait()?.success());
    assert!(exited?);
    let mut last=log;
    assert_eq!(reader::wait(&mut last,child.id(),b"part",false,false,until()).unwrap_err().kind(),ErrorKind::UnexpectedEof);
    assert_eq!(last.stream_position()?,4);
}
assert_eq!(initial,descriptors());
""")
