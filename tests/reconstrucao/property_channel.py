"""Private property grants. Simulate only the file-rights transfer."""
import unittest

from .property_service import IMPORTS, SERVICE
from .selecao import ROOT, function, pilot
from .unix_retire import host


def channel(case, *, fail_first=False, clock=False, refused=False):
    mac = ROOT / "src/platforms/macos"
    rights = (mac / "unix_rights.rs").read_text()
    transit = (mac / "in_transit.rs").read_text().replace("pub(super) fn ", "pub(crate) fn ")
    service = SERVICE[SERVICE.index("fn read(socket:"):SERVICE.index("\n#[cfg(test)]\nmod tests")]
    if fail_first:
        # The sender keeps a duplicate right, so closing the client is not
        # a deterministic failure. Interrupt the first reply after set.
        point = "    socket.write_all(&status.to_le_bytes())"
        assert service.count(point) == 1
        service = service.replace(point, """
    static FIRST:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(true);
    if FIRST.swap(false,std::sync::atomic::Ordering::Relaxed) {
        socket.shutdown(std::net::Shutdown::Write)?;
    }
""" + point)
    if clock:
        point = "deadline.saturating_duration_since(Instant::now())"
        assert service.count(point) == 1
        service = service.replace(point, "deadline.saturating_duration_since(*NOW.get().unwrap())")
    if refused:
        point = "socket.set_read_timeout(Some(remaining))"
        assert service.count(point) == 1
        service = service.replace(point, "Err::<(),io::Error>(io::ErrorKind::InvalidInput.into())")
    platform = host() if "retire(" in service else ""
    pilot(IMPORTS + platform + r"""
mod unix_rights {
use super::*;
use std::{sync::Mutex,os::fd::BorrowedFd,collections::VecDeque};
static RIGHTS: Mutex<VecDeque<Vec<File>>>=Mutex::new(VecDeque::new());
mod in_transit{
    use super::*;
    use std::os::unix::fs::FileTypeExt;
""" + function(transit,"is_socket") + function(transit,"is_receipt") + r"""
}
pub fn send_marked_file(fd:BorrowedFd<'_>,file:&File)->io::Result<()> {
    let (mut delivered,receipt)=std::io::pipe()?;
    let retained=file.try_clone()?;
    RIGHTS.lock().unwrap().push_back(vec![file.try_clone()?,
        File::from(std::os::fd::OwnedFd::from(receipt))]);
    UnixStream::from(fd.try_clone_to_owned()?).write_all(&[1])?;
    // Only this private fixture waits for the receipt synchronously.
    assert_eq!(delivered.read(&mut [0])?,0);
    drop(retained);
    Ok(())
}
fn receive_marker(fd:BorrowedFd<'_>)->io::Result<Option<(u8,Vec<File>)>>{
    let mut marker=[0];
    if UnixStream::from(fd.try_clone_to_owned()?).read(&mut marker)?==0{return Ok(None)}
    let right=RIGHTS.lock().unwrap().pop_front();
    Ok(Some((marker[0],right.unwrap_or_default())))
}
""" + function(rights, "receive_marked_descriptor") + "\n}\n" + service + COMMON +
          "\nfn main()->io::Result<()>{\n" + case + "\nOk(())\n}")


COMMON = r"""
static NOW:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
fn pair()->io::Result<(PropertyClient,UnixStream)> {
    let (client,peer)=UnixStream::pair()?;
    peer.set_read_timeout(Some(TIMEOUT))?;
    Ok((PropertyClient::new(client)?,peer))
}
fn request(peer:&mut UnixStream)->io::Result<()> {
    let mut m=[0];
    peer.read_exact(&mut m)?;
    assert_eq!(m,[1]);
    Ok(())
}
fn rejected(mut client:PropertyClient, mut peer:UnixStream)->io::Result<()> {
    assert_eq!(client.connect().unwrap_err().kind(),io::ErrorKind::InvalidData);
    request(&mut peer)?;
    assert!(client.connect().is_err());
    assert_eq!(peer.read(&mut [0])?,0,"second grant attempted");
    Ok(())
}
fn data_peer(peer:&mut UnixStream)->io::Result<UnixStream>{
    request(peer)?;
    let (owner,endpoint)=UnixStream::pair()?;
    owner.set_read_timeout(Some(TIMEOUT))?;
    unix_rights::send_marked_file(peer.as_fd(), &File::from(std::os::fd::OwnedFd::from(endpoint)))?;
    Ok(owner)
}
fn frame(value:u8)->Vec<u8>{
    let mut bytes=SET.to_le_bytes().to_vec();
    bytes.extend(4u32.to_le_bytes());
    bytes.extend(b"test");
    bytes.extend(1u32.to_le_bytes());
    bytes.push(value);
    bytes
}
"""


class PropertyChannel(unittest.TestCase):
    def test_control_eof(self):
        channel(r"""
let (client,peer)=pair()?;
peer.shutdown(std::net::Shutdown::Write)?;
rejected(client,peer)?;
""")

    def test_bad_marker(self):
        channel(r"""
for marker in [0,1,2,255] {
    let (client,mut peer)=pair()?;
    peer.write_all(&[marker])?;
    rejected(client,peer)?;
}
""")

    def test_data_reply(self):
        channel(r"""
let (mut client,mut peer)=pair()?;
let server=std::thread::spawn(move || -> io::Result<()> {
    for (i,status) in [&[0,0][..], &DENIED.to_le_bytes(), &READ_ONLY.to_le_bytes(), &[0;4]]
            .into_iter().enumerate(){
        let mut owner=data_peer(&mut peer)?;
        let expected=frame(b'1'+i as u8);
        let mut raw=vec![0;expected.len()];
        owner.read_exact(&mut raw)?;
        assert_eq!(raw,expected);
        owner.write_all(status)?;
    }
    assert_eq!(peer.read(&mut [0])?,0);
    Ok(())
});
for (v,k) in [("1",io::ErrorKind::UnexpectedEof),("2",io::ErrorKind::PermissionDenied),
              ("3",io::ErrorKind::Other)] {
    let error=client.set("test",v).unwrap_err();
    assert_eq!(error.kind(),k,"v={v} error={error:?}");
}
client.set("test","4")?;
drop(client);
server.join().unwrap()?;
""")

    def test_broken_log(self):
        channel(r"""
use std::process::Command;
if std::env::args().len()>1 {
    let (mut client,peer)=pair()?;
    let server=std::thread::spawn(move || {
        let seen=std::sync::Mutex::new(Vec::new());
        serve_participant(peer, |k,v,durable|{
            assert!(durable);
            assert_eq!(k,b"test");
            seen.lock().unwrap().push(v.to_vec());
            0
        }).unwrap();
        assert_eq!(*seen.lock().unwrap(),[b"1",b"2"]);
    });
    let mut first=client.connect()?;
    first.write_all(&frame(b'1'))?;
    assert_eq!(first.read(&mut [0])?,0);
    let mut next=client.connect()?;
    next.set_read_timeout(Some(TIMEOUT))?;
    next.write_all(&frame(b'2'))?;
    let mut word=[0xff;4];
    next.read_exact(&mut word)?;
    assert_eq!(word,[0;4]);
    drop(client);
    server.join().unwrap();
    println!("done");
    return Ok(())
}
for broken in [false,true] {
    let mut cmd=Command::new(std::env::current_exe()?);
    cmd.arg("fixture");
    if broken {
        let (reader,writer)=std::io::pipe()?;
        drop(reader);
        cmd.stderr(writer);
    }
    let out=cmd.output()?;
    assert!(out.status.success(),"broken={broken}: {} {:?}",out.status,out.stderr);
    assert_eq!(out.stdout,b"done\n");
    if !broken {
        let log=String::from_utf8(out.stderr).unwrap();
        assert_eq!(log.lines().count(),1);
        assert!(log.starts_with("property service: connection failed kind="));
        assert!(!log.contains("test"));
    }
}
""", fail_first=True)

    def test_deadline(self):
        channel(r"""
let now=*NOW.get_or_init(Instant::now);
let mut observations=Vec::new();
for mode in ["alive","write","both","dropped"]{
    let (mut owner,mut peer)=UnixStream::pair()?;
    owner.set_read_timeout(Some(TIMEOUT))?;
    peer.write_all(&[23;4])?;
    match mode {
        "write"=>peer.shutdown(std::net::Shutdown::Write)?,
        "both"=>peer.shutdown(std::net::Shutdown::Both)?,
        "dropped"=>drop(peer),
        _=>()
    }
    let mut data=[0;4];
    assert_eq!(read(&mut owner,&mut data,now).unwrap_err().kind(),io::ErrorKind::TimedOut);
    assert_eq!(data,[0;4]);
    let result=read(&mut owner,&mut data,now+Duration::from_nanos(1_999_999_417));
    observations.push((mode,result.err().map(|e|e.raw_os_error()),data));
}
for (mode,error,data) in &observations {
    assert_eq!(*error,None,"{mode}: {observations:?}");
    assert_eq!(*data,[23;4]);
}
""", clock=True)

    def test_mutable(self):
        channel(r"""
let (mut client,peer)=pair()?;
let server=std::thread::spawn(move || -> io::Result<Vec<Vec<u8>>> {
    let mut calls=Vec::new();
    serve_participant(peer, |key,value,durable| {
        assert!(durable);
        assert_eq!(key,b"test");
        calls.push(value.to_vec());
        if calls.len()==1 { DENIED } else { 0 }
    })?;
    Ok(calls)
});
assert_eq!(client.set("test","1").unwrap_err().kind(),io::ErrorKind::PermissionDenied);
client.set("test","2")?;
drop(client);
assert_eq!(server.join().unwrap()?,[b"1",b"2"]);
""")

    def test_unavailable_timeout(self):
        channel(r"""
let (mut owner,mut peer)=UnixStream::pair()?;
owner.set_read_timeout(Some(Duration::from_millis(200)))?;
let mut data=[0];
let limit=Instant::now()+TIMEOUT;
let error=read(&mut owner,&mut data,limit).unwrap_err();
assert_eq!(error.kind(),io::ErrorKind::InvalidInput);
assert_eq!(data,[0]);
peer.write_all(&[42])?;
read(&mut owner,&mut data,Instant::now()+TIMEOUT)?;
assert_eq!(data,[42]);
""", refused=True)
