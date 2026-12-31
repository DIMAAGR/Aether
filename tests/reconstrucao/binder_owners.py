"""AET-249. Keep the test namespace and exercise the extracted Binder owners."""
from hashlib import sha256
import re
import unittest

from .selecao import ROOT, pilot
from .constant_modules import pilot as constants_pilot
from .linux_words import WORDS
from .unix_retire import host

BINDER = ROOT / "src/subsystems/android/binder"


def tests(source):
    # Include the entire #[test] function, even when production helpers follow.
    return b"\0".join(m[0].encode() for m in re.finditer(
        r"(?ms)^( *)#\[test\]\n.*?^\1\}$", source))


def method(source, name):
    return re.search(r"(?ms)^( *)(?:pub(?:\([^)]+\))? )?(fn " + name +
                     r"\b.*?^\1\}$)", source)[2]


class BinderOwners(unittest.TestCase):
    def unit(self, name, part):
        f = BINDER / name / (part + ".rs")
        self.assertTrue(f.is_file(), str(f.relative_to(ROOT)))
        return f.read_text()

    def owners(self, name, groups, digest, external=None):
        front = self.unit(name, "mod")
        self.assertFalse((BINDER / (name + ".rs")).exists())
        self.assertEqual(sha256(tests(front)).hexdigest(), digest)
        if external:
            self.assertIn("#[cfg(test)]\nmod tests;", front)
            self.assertEqual(sha256((BINDER / name / "tests.rs").read_bytes()).hexdigest(), external)
        for part, names in groups.items():
            self.assertIn("mod " + part + ";", front)
            source = self.unit(name, part)
            self.assertNotIn("#[test]", source)
            for symbol in names.split():
                self.assertRegex(source, r"\bfn " + symbol + r"\b")
                self.assertNotRegex(front, r"\bfn " + symbol + r"\b")

    def test_policy(self):
        self.owners("policy", {
            "principal": "new uid context name matches_visual_context",
            "access": "manage_display exchange access_vector",
        }, "7fac5b7c62881073188d98d7b1880bea1f830bb101731caa29f38650a5a47baf")

    def test_bridge(self):
        self.owners("bridge", {
            "wire": "write read plain object",
            "lifecycle": "run close notices",
            "outgoing": "outgoing deliver answer forward submit",
        }, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
           "f363fc27ec7389da5dc5bab85d8500560b763edac6086d7e09a4aeaba3d5169b")

    def test_bundle(self):
        self.owners("bundle", {
            "validation": "text envelope java_hash legible",
            "images": "without_pictures",
            "objects": "from_field keep with spans",
        }, "44a4c069ae951c15d1033afcc7a2f3f227ab19e2024b6f2917507a7a912fc8ff")

    def test_parcel(self):
        self.owners("parcel", {
            "rights": "transfer translate_object pin_target",
            "lifetime": "wipe revoke_exports mark_dead",
            "inbox": "post cancel_thread drain receive",
            "codec": "read_parcel with_layout encode_parcel",
        }, "43426a4c46360dfb740803eb3b5b02b27e5d84e3eaa2632bc7fd961be80b255d")

    def test_domain(self):
        self.owners("domain", {
            "connection": "submit_parcel receive_or_wait",
            "context": "host_ready publish_readiness",
            "request": "send_call send_reply",
            "authorization": "apps authorize_display provider_file",
        }, "2a3de1f5c52e01d3a13646cc4c5b5c38aee6bfa1f1c1723fc2acb071e111f966")

    def test_transport(self):
        self.owners("context_transport", {
            "client": "exchange_with_file submit_parcel",
            "endpoint": "serve_with_observer run_endpoint",
            "delivery": "send_received eligible_transaction notify_frames",
        }, "13f72de97b21bb43ac0f07c82c8cff41a0048f7599153d90a6a83dd81dd7b0c1",
           "329f50eb515fbe72912d4aa64fa26d21714265594a2a8327d9cc440185ff10a0")

    def test_principals(self):
        self.unit("policy", "access")
        constants_pilot(WORDS + host() + r'''
mod android {pub mod admission {
    #[derive(Clone,Copy)] pub struct AdmittedApp;
    impl AdmittedApp {pub fn package(self)->&'static str{"test.app"}}
}}
''' + f'#[path="{BINDER}/policy/mod.rs"] mod policy;\n' + r'''
use policy::{FixturePrincipal::*,Policy};
use std::{io::{Read,Write},os::unix::net::UnixStream};
fn main(){
    assert_eq!(SystemUi.uid(),SystemServer.uid());
    assert_ne!(SystemUi.context(),SystemServer.context());
    for allowed in 0..=3 {
        let (socket,mut peer)=UnixStream::pair().unwrap();
        let mut p=Policy::new(socket).unwrap();
        assert!(!p.manage_display(SystemUi).unwrap());
        for i in 0..3 { peer.write_all(&[u8::from(i<allowed)]).unwrap(); }
        assert_eq!(p.manage_display(SystemServer).unwrap(), allowed==3);
        peer.set_nonblocking(true).unwrap();
        for ask in ["u:object_r:display_service:s0 service_manager add",
            "u:object_r:surfaceflinger_service:s0 service_manager find",
            "u:r:surfaceflinger:s0 binder call"].iter().take(allowed+1) {
            let mut len=[0;2];peer.read_exact(&mut len).unwrap();
            let mut frame=vec![0;u16::from_le_bytes(len) as usize];peer.read_exact(&mut frame).unwrap();
            assert_eq!(frame,format!("u:r:system_server:s0 {ask}").as_bytes());
        }
        assert_eq!(peer.read(&mut [0]).unwrap_err().kind(),std::io::ErrorKind::WouldBlock);
    }
}
''')

    def test_closing(self):
        end = method(self.unit("bridge", "lifecycle"), "end")
        pilot(host() + r'''
use std::{io::{self,Read,Write,ErrorKind},net::Shutdown,os::unix::net::UnixStream,
          sync::atomic::{AtomicBool,Ordering}};
struct Bridge{ended:AtomicBool,streams:Vec<UnixStream>,stop:(UnixStream,UnixStream)}
impl Bridge{
''' + end + r'''
}
fn main(){
    let (channels,peers):(Vec<_>,Vec<_>)=(0..4).map(|_| UnixStream::pair().unwrap()).unzip();
    let b=Bridge{ended:false.into(),streams:channels,stop:UnixStream::pair().unwrap()};
    b.end(Err(ErrorKind::BrokenPipe.into()));b.end(Ok(()));
    assert!(b.ended.load(Ordering::Acquire));
    for mut reader in peers.iter().chain([&b.stop.1]){
        reader.set_nonblocking(true).unwrap();
        assert_eq!(reader.read(&mut [0]).unwrap(),0);
    }
}
''')
    def test_character_sequence(self):
        from .wire_objects import objects
        objects(r'''
fn main() {
    use std::io::ErrorKind::{InvalidData, Unsupported};
    for (kind, end, failure) in [
        (0, Some(0), None), (1, None, None), (0, Some(2), Some(Unsupported)),
        (0, None, Some(InvalidData)), (2, None, Some(InvalidData)),
    ] {
        let mut w = wire::Writer::default();
        w.i32(1).string("key").i32(10);
        let start = w.bytes.len();
        w.i32(kind).string8(Some("á"));
        if let Some(marker) = end { w.i32(marker); }
        let mut r = wire::Reader::new(&w.bytes[start..]);
        let read = bundle::text(&mut r);
        if let Some(error) = failure {
            assert_eq!(read.unwrap_err().kind(), error);
        } else {
            assert_eq!(read.unwrap().as_deref(), Some("á"));
        }
        let visible = bundle::legible(&w.bytes);
        if kind == 2 {
            assert!(visible.is_empty());
            assert_eq!(r.position(), 4);
        } else {
            assert_eq!(visible, [("key".to_owned(), "á".to_owned())]);
            assert!(r.is_empty());
        }
    }
    let mut w = wire::Writer::default();
    w.i32(0).string8(None).i32(7);
    let mut reader = wire::Reader::new(&w.bytes);
    assert_eq!(bundle::text(&mut reader).unwrap(), None);
    assert_eq!(reader.i32().unwrap(), 7);
}
''')
        validation = (BINDER / "bundle/validation.rs").read_text()
        self.assertEqual(validation.count("read_char_sequence("), 2)

    def test_images(self):
        self.unit("bundle", "images")
        from .wire_objects import objects
        objects(r'''
fn metadata(picture:bool,kind:i32)->Vec<u8>{
    let mut b=wire::Writer::default();
    b.i32(if picture{2}else{1});
    if picture {
        let mut item=wire::Writer::default();
        item.string("android.graphics.Bitmap");
        b.string("picture").i32(4).i32(item.bytes.len() as i32);
        b.bytes.extend(item.bytes);
    }
    b.string("number").i32(kind).i32(23);
    let mut w=wire::Writer::default();
    w.i32(1).i32(b.bytes.len() as i32).i32(0x4c444e42);
    w.bytes.extend(b.bytes);
    w.i32(99);
    w.bytes
}
fn main(){
    let a=metadata(false,1);
    assert_eq!(bundle::without_pictures(&metadata(true,1)).unwrap(),a);
    assert_eq!(bundle::without_pictures(&a).unwrap(),a);
    assert!(bundle::without_pictures(&metadata(true,777)).is_err());
    let mut w=wire::Writer::default();
    let at=bundle::write(&mut w,vec![("b",bundle::Reply::IntArray),("a",bundle::Reply::Integer(7))]);
    assert_eq!(at.len(),1);
    assert_eq!(at[0] as usize+24,w.bytes.len());
    assert_eq!(&w.bytes[at[0] as usize..][..4],&TYPE_FD.to_le_bytes());
}
''')

    def test_rights(self):
        transfer = method(self.unit("parcel", "rights"), "transfer")
        pilot(r'''
use std::{io,sync::Arc};
struct Endpoint;
const OBJECT_SIZE:usize=24;
struct Test {
    bytes:Vec<u8>,offsets:Vec<u64>,tube:Option<()>,file:Option<()>,references:Vec<u8>
}
impl Test{
    fn check_tube(&self)->io::Result<()>{panic!()}
    fn file_offset(&self)->io::Result<Option<usize>>{Ok(self.file.map(|_|24))}
    fn translate_object(data:&mut [u8],_:&Arc<Endpoint>,_:i64,_:&Arc<Endpoint>,
                        authorize:&mut impl FnMut(bool)->io::Result<bool>)->io::Result<Option<u8>>{
        if !authorize(false)? {return Err(io::ErrorKind::PermissionDenied.into());}
        data[0]=1;Ok(Some(1))
    }
''' + transfer + r'''
}
fn main(){
    let e=Arc::new(Endpoint);
    for file in [true,false]{
        let mut p=Test{bytes:vec![0;48],offsets:vec![0,24],file:file.then_some(()),
                       tube:None,references:vec![]};
        let mut calls=vec![];
        let err=p.transfer(&e,1,&e,|f|{calls.push(f);Ok(!f && calls.len()==1)}).unwrap_err();
        assert_eq!(err.kind(),io::ErrorKind::PermissionDenied);
        assert_eq!(calls,if file{vec![true]}else{vec![false,false]});
        assert!(p.references.is_empty());assert_eq!(p.bytes[0],u8::from(!file));
    }
}
''')

    def test_dispatch(self):
        auth = self.unit("domain", "authorization")
        call = method(self.unit("domain", "request"), "send_call")
        marks = ("parcel.transfer(", "target.offered_object(", "target.post(", "if result.is_ok()",
                 "trace.delivered(")
        positions = [call.index(s) for s in marks]
        self.assertEqual(positions, sorted(positions))
        pilot(r'''
type AdmittedApp=u8;
#[derive(Copy,Clone)] enum FixturePrincipal {
    SystemUi,ActivityProbe,HomeProbe,SystemServer,ServiceManager,SurfaceFlinger,
    HostedActivity(u8),VisualProbe(u8),OtherApp(u8)
}
''' + method(auth,"window_peers") + method(auth,"activity_peers")
              + method(auth,"activity_region_peers") + r'''
fn main(){
    use FixturePrincipal::*;
    assert!(activity_peers(HostedActivity(1),VisualProbe(1)));
    assert!(!activity_peers(HostedActivity(1),VisualProbe(2)));
    assert!(!activity_peers(HostedActivity(1),SystemServer));
    assert!(activity_peers(HostedActivity(1),OtherApp(2)));
    assert!(!activity_region_peers(OtherApp(2),HostedActivity(1)));
    assert!(window_peers(Some(1),VisualProbe(1),SurfaceFlinger));
    assert!(!window_peers(Some(1),VisualProbe(2),SurfaceFlinger));
    assert!(!window_peers(Some(1),VisualProbe(1),SystemServer));
    assert!(window_peers(None,SystemUi,SystemServer));
}
''')

    def test_ticket(self):
        source = self.unit("context_transport", "delivery")
        limit = next(line for line in source.splitlines() if "const MAX_CHAIN_DEPTH:" in line)
        pilot(r'''
use std::sync::{Arc,Weak};
struct Endpoint;
struct Caller{endpoint:Arc<Endpoint>}
struct Call{return_to:Option<Weak<()>>,reply:Caller}
enum TransactionFrame{Inbound(Caller,bool),Outbound(Arc<Endpoint>,Arc<()>)}
enum Message{Call(Call),Death(u64),DeathCleared(u64),Reply{sender:Arc<Endpoint>,destination:Weak<()>},Dead(Arc<Endpoint>,Weak<()>)}
''' + limit.replace("pub(super) ", "") + method(source, "eligible_transaction") + r'''
fn main(){
    let a=Arc::new(Endpoint);let b=Arc::new(Endpoint);
    let ticket=Arc::new(());let other=Arc::new(());
    let frame=TransactionFrame::Outbound(a.clone(),ticket.clone());
    let current=Some(&frame);
    for (who,t,allowed) in [(&a,&ticket,true),(&a,&other,false),(&b,&ticket,false)]{
        let m=Message::Call(Call{return_to:Some(Arc::downgrade(t)),reply:Caller{endpoint:who.clone()}});
        assert_eq!(eligible_transaction(current,MAX_CHAIN_DEPTH-1,&m),allowed);
        assert!(!eligible_transaction(current,MAX_CHAIN_DEPTH,&m));
        assert!(!eligible_transaction(None,0,&m));
        let dead=Message::Dead(who.clone(),Arc::downgrade(t));
        assert_eq!(eligible_transaction(current,MAX_CHAIN_DEPTH,&dead),allowed);
    }
    assert!(eligible_transaction(None,0,&Message::Death(1)));
    assert!(!eligible_transaction(current,1,&Message::Death(1)));
}
''')
