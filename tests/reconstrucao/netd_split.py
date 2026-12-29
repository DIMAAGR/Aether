"""AND-665. Real private protocol and guest codecs, simulated Darwin endpoints."""
import errno
import hashlib
import re
import unittest

from .selecao import ROOT, pilot

NETD = ROOT / "src/subsystems/android/netd"
ABI = ROOT / "src/subsystems/guest_abi"

HOST = r'''
extern crate self as libc;
pub const AF_INET6:i32=30;
pub const AI_NUMERICSERV:i32=4096;
mod platforms {
    pub mod unix_rights {
        use std::{fs::File, io, os::fd::BorrowedFd, sync::atomic::{AtomicUsize,Ordering::SeqCst}};
        pub static READS:AtomicUsize=AtomicUsize::new(0);
        pub fn receive_marked_descriptor(_:BorrowedFd<'_>)->io::Result<File>{
            READS.fetch_add(1,SeqCst);
            Err(io::ErrorKind::InvalidData.into())
        }
        pub fn send_marked_file(_:BorrowedFd<'_>,_:&File)->io::Result<()>{panic!("no FD expected")}
    }
    pub mod inet {
        use std::{ffi::CString,io,net::{IpAddr,SocketAddr},os::fd::OwnedFd,
                  sync::atomic::{AtomicUsize,Ordering::SeqCst}};
        pub static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
        pub static CONNECTS:AtomicUsize=AtomicUsize::new(0);
        pub static QUERIES:AtomicUsize=AtomicUsize::new(0);
        pub struct LocalAddress {pub ip:IpAddr,pub prefix:u8}
        pub fn outgoing()->Vec<LocalAddress>{panic!("no host interfaces")}
        pub fn is_own(ip:IpAddr)->io::Result<bool>{
            LOOKUPS.fetch_add(1,SeqCst);
            match ip.to_string().as_str(){
                "192.0.2.1"=>Ok(true),
                "192.0.2.2"=>Err(io::ErrorKind::Other.into()),
                _=>Ok(false)
            }
        }
        pub fn connect(stream:bool,to:&SocketAddr)->io::Result<OwnedFd>{
            CONNECTS.fetch_add(1,SeqCst);
            assert_eq!(to.port(),443);
            Err(io::Error::from_raw_os_error(if stream {crate::ECONNREFUSED} else {crate::ENETUNREACH}))
        }
        pub struct Query<'a>{pub host:Option<&'a str>,pub service:Option<&'a str>,
                             pub flags:i32,pub family:i32,pub kind:i32,pub protocol:i32}
        pub struct Answer{pub address:SocketAddr,pub kind:i32,pub protocol:i32,pub canonical_name:Option<CString>}
        pub fn resolve(query:&Query<'_>)->Option<Vec<Answer>>{
            QUERIES.fetch_add(1,SeqCst);
            assert_eq!((query.host,query.service),(Some("fe80::1"),Some("443")));
            assert_eq!((query.flags,query.family),(crate::AI_NUMERICSERV|4,crate::AF_INET6));
            Some(vec![Answer{address:"[fe80::1%7]:443".parse().unwrap(),
                kind:query.kind,protocol:query.protocol,canonical_name:Some(CString::new("example").unwrap())}])
        }
    }
}
'''


def exercise(owner, case):
    # Add the probe to a private copy so production visibility stays narrow.
    def setup(directory):
        app = directory / "apps"
        app.mkdir()
        for name in ["mod", "wire", "server", "resolver"]:
            text = (NETD / "apps" / f"{name}.rs").read_text()
            if name == owner:
                text += case
            if name == "mod":
                text += f"\npub(crate) use {owner}::probe;\n"
            (app / f"{name}.rs").write_text(text)

    codes = sorted(set(re.findall(r"libc::(E[A-Z]+)", (ABI / "errno.rs").read_text())))
    constants = "".join(f"pub const {key}:i32={getattr(errno,key)};\n" for key in codes)
    pilot(HOST + constants + f'''
mod subsystems {{
    pub mod guest_abi {{
        #[path="{ABI}/network.rs"] pub mod network;
        #[path="{ABI}/errno.rs"] pub mod errno;
    }}
}}
mod apps;
fn main(){{apps::probe()}}
''', setup)


class NetdSplit(unittest.TestCase):
    def test_distribution(self):
        self.assertFalse((NETD / "apps.rs").exists(), "apps still owns all three protocols")
        files = {n: (NETD / "apps" / f"{n}.rs").read_text() for n in ("mod","wire","server","resolver")}
        original = files["mod"].split("/// A network of this Mac, for the tests", 1)
        suffix = "/// A network of this Mac, for the tests" + original[1]
        self.assertEqual(hashlib.sha256(suffix.encode()).hexdigest(),
                         "6c6a8bb2cee76d05370ddaf75f75ccb8aeade1a3d359d8bf3b4b03f70f78532b")
        for name, markers in [("wire", ["enum Wanted", "struct Network", "fn encode(", "fn decode("]),
                              ("server", ["fn serve(", "fn serve_where(", "fn refusal(", "fn reply("]),
                              ("resolver", ["struct Slot(", "fn answer_query(", "fn resolve("])]:
            self.assertIn(f"mod {name};", original[0])
            for marker in markers:
                self.assertIn(marker, files[name])
                self.assertEqual(sum(body.count(marker) for body in files.values()), 1)
        for body in files.values():
            self.assertNotIn("::linux", body)
        # The facade also checks the on-wire representation from the parent.
        for operation in ("encode", "decode"):
            self.assertIn(f"pub(super) fn {operation}(", files["wire"])
        self.assertNotIn("inet::connect(", files["wire"])
        self.assertNotIn("inet::resolve(", files["server"])
        self.assertNotIn("inet::connect(", files["resolver"])
        self.assertIn("guest_abi::errno", files["server"])
        self.assertIn("guest_abi::network::socket_address", files["resolver"])

    def test_wire(self):
        exercise("wire", r'''
pub(crate) fn probe(){
    use std::sync::atomic::Ordering::SeqCst;
    let request=Wanted::Stream("[fe80::1%7]:443".parse().unwrap());
    let bytes=request.encode();
    assert_eq!(&bytes[..12], &[1,0,0,0,1,187,0,0,0,0,0,7]);
    assert_eq!(&bytes[12..], &"fe80::1".parse::<std::net::Ipv6Addr>().unwrap().octets());
    assert_eq!(Wanted::decode(&bytes).unwrap(),request);
    let mapped=Wanted::Datagram("[::ffff:192.0.2.4]:53".parse().unwrap());
    assert_eq!(Wanted::decode(&mapped.encode()).unwrap(),Wanted::Datagram("192.0.2.4:53".parse().unwrap()));
    assert!(Wanted::decode(&[8;28]).is_err());
    let (mut own, mut peer) = UnixStream::pair().unwrap();
    write_address(&mut own,inet::LocalAddress{ip:"192.0.2.4".parse().unwrap(),prefix:24}).unwrap();
    drop(own);
    let mut entry=Vec::new();
    peer.read_to_end(&mut entry).unwrap();
    assert_eq!(entry,[0,0,0,0,0,0,0,0,0,0,255,255,192,0,2,4,24]);
    for (status,error,reads) in [
        (vec![0,0],Some(io::ErrorKind::UnexpectedEof),0),
        (vec![111,0,0,0],None,0),
        (vec![0;4],Some(io::ErrorKind::InvalidData),1),
    ] {
        let (own,mut peer)=UnixStream::pair().unwrap();
        peer.write_all(&status).unwrap();
        peer.shutdown(std::net::Shutdown::Write).unwrap();
        let result=Network::new(own).open(request);
        if let Some(kind)=error {assert_eq!(result.unwrap_err().kind(),kind)}
        else {assert_eq!(result.unwrap().unwrap_err(),111)}
        let mut got=[0;28];peer.read_exact(&mut got).unwrap();assert_eq!(got,bytes);
        assert_eq!(crate::platforms::unix_rights::READS.load(SeqCst),reads);
    }
}
''')

    def test_refusal(self):
        exercise("server", r'''
pub(crate) fn probe(){
    use std::sync::atomic::Ordering::SeqCst;
    let queries=Arc::new(AtomicUsize::new(0));
    for (host,reason) in [("127.0.0.1",111),("0.0.0.0",111),("::1",111),("::",111),
                          ("::7f00:1",101),("ff02::1",101),("224.0.0.1",101)]{
        let to=std::net::SocketAddr::new(host.parse().unwrap(),443);
        assert_eq!(open(Wanted::Stream(to),&queries,refusal).unwrap_err(),reason);
    }
    assert_eq!(inet::LOOKUPS.load(SeqCst),0);
    for (host,reason) in [("192.0.2.1:443",111),("192.0.2.2:443",101)]{
        assert_eq!(open(Wanted::Datagram(host.parse().unwrap()),&queries,refusal).unwrap_err(),reason);
    }
    assert_eq!(inet::CONNECTS.load(SeqCst),0);
    let to="[2001:db8::5]:443".parse().unwrap();
    for (wanted,code) in [(Wanted::Stream(to),111i32),(Wanted::Datagram(to),101)]{
        let (mut own,mut peer)=UnixStream::pair().unwrap();
        reply(&mut own,open(wanted,&queries,refusal)).unwrap();
        let mut raw=[0;4];peer.read_exact(&mut raw).unwrap();
        assert_eq!(raw,code.to_le_bytes());
    }
    assert_eq!(inet::LOOKUPS.load(SeqCst),4);
    assert_eq!(inet::CONNECTS.load(SeqCst),2);
}
''')

    def test_resolver(self):
        exercise("resolver", r'''
pub(crate) fn probe(){
    use std::sync::atomic::Ordering::SeqCst;
    let count=Arc::new(AtomicUsize::new(64));
    assert_eq!(resolver(&count).unwrap_err().kind(),io::ErrorKind::WouldBlock);
    assert_eq!(count.load(SeqCst),64);
    assert_eq!(Arc::strong_count(&count),1);
    count.store(63,SeqCst);
    let ask=|bytes:&[u8]| {
        let mut peer=UnixStream::from(resolver(&count).unwrap());
        assert_eq!(count.load(SeqCst),64);
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        peer.write_all(bytes).unwrap();
        if bytes.len()<=1024 && bytes.last()!=Some(&0) {
            peer.shutdown(std::net::Shutdown::Write).unwrap();
        }
        let mut result=Vec::new();
        peer.read_to_end(&mut result).unwrap();
        let start=std::time::Instant::now();
        while Arc::strong_count(&count)!=1 {
            assert!(start.elapsed()<Duration::from_secs(2));
            std::thread::yield_now();
        }
        assert_eq!(count.load(SeqCst),63);
        result
    };
    let bytes=ask(b"getaddrinfo fe80::1 443 12 10 1 6 0\0");
    let mut expected=b"222\0".to_vec();
    for n in [1i32,12,10,1,6,28]{expected.extend(n.to_be_bytes())}
    expected.extend([10,0,1,187,0,0,0,0]);
    expected.extend("fe80::1".parse::<std::net::Ipv6Addr>().unwrap().octets());
    expected.extend(7u32.to_le_bytes());
    expected.extend(8u32.to_be_bytes());
    expected.extend(b"example\0");
    expected.extend([0;4]);
    assert_eq!(bytes,expected);
    for bytes in [b"\xff\0".as_slice(),b"getaddrinfo ^ ^ 0 5 0 0 0\0",b"unknown\0"] {
        assert_eq!(ask(bytes),b"401\0\0\0\0\0");
    }
    let mut limit=[b'x';1024];limit[1023]=0;
    assert_eq!(ask(&limit),b"401\0\0\0\0\0");
    assert!(ask(&[b'x';1025]).is_empty());
    assert!(ask(b"unterminated").is_empty());
    assert_eq!(inet::QUERIES.load(SeqCst),1);
}
''')
