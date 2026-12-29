"""AET-249. Inert round trips and service lifetimes across the ownership split."""
import unittest

from .bundle import bundle_source
from .linux_memory import method
from .properties_area import METER
from .selecao import ROOT, function, pilot

ANDROID = ROOT / "src/subsystems/android"


def source(name, child="mod"):
    # Run exactly the same pilot against the flat source for the Red.
    old = ANDROID / (name + ".rs")
    return old if old.exists() else ANDROID / name / (child + ".rs")


class IntentOwners(unittest.TestCase):
    def owners(self, name, **parts):
        self.assertFalse((ANDROID / (name + ".rs")).exists(), name + " still flat")
        facade = source(name).read_text()
        for child, functions in parts.items():
            self.assertIn("mod " + child + ";", facade)
            body = source(name, child).read_text()
            for symbol in functions:
                self.assertIn("fn " + symbol + "(", body)
                self.assertNotIn("fn " + symbol + "(", facade)

    def test_zygote(self):
        pilot(f'#[path="{source("zygote")}"] mod zygote;\n' + r"""
use std::{io::{Read,Write,ErrorKind},os::unix::net::UnixStream,time::Duration};
mod platforms { pub mod unix_stream {
    pub struct Interruptible<'a>(pub &'a std::os::unix::net::UnixStream);
    impl std::io::Read for Interruptible<'_> {
        fn read(&mut self, bytes:&mut [u8])->std::io::Result<usize>{
            std::io::Read::read(&mut self.0,bytes)
        }
    }
}}
mod admission {
    #[derive(Clone,Copy)] pub struct AdmittedApp;
    impl AdmittedApp {
        pub fn all()->impl Iterator<Item=Self>{std::iter::empty()}
        pub fn package(self)->&'static str{unreachable!()}
        pub fn target_sdk(self)->u16{unreachable!()}
        pub fn tag(self)->u64{unreachable!()}
    }
}
fn main(){
    let mut slot=None;
    let (control,mut owner)=UnixStream::pair().unwrap();
    let mut user=zygote::Connection::open(&mut slot,&control).unwrap();
    let limit=Some(Duration::from_secs(3));
    user.set_read_timeout(limit).unwrap();
    owner.set_read_timeout(limit).unwrap();
    assert_eq!(zygote::Connection::open(&mut slot,&control).unwrap_err().kind(),ErrorKind::WouldBlock);
    drop(control);
    owner.write_all(&0i32.to_le_bytes()).unwrap();
    user.write_all(b"2\n--runtime-args\ninvalid\n1\n--boot-completed\n1\n--query-abi-list\n").unwrap();
    let mut output=[0;22];
    user.read_exact(&mut output).unwrap();
    assert_eq!(&output[..5], &[255,255,255,255,0]);
    assert_eq!(&output[5..9], &[0;4]);
    assert_eq!(&output[9..13], &9i32.to_be_bytes());
    assert_eq!(&output[13..], b"arm64-v8a");
    user.write_all(b"2\nincomplete\n").unwrap();
    drop(slot);
    let mut frames=Vec::new();
    owner.read_to_end(&mut frames).unwrap();
    assert_eq!(frames,[0;32]);
    println!("single boot frame, no activation on denial, partial command retired");
}
""")
        self.owners("zygote", profile=("command", "probe", "system_ui", "without_disabled_changes"),
                    channel=("exchange", "serve", "open", "drop"))

    def test_intent(self):
        binder = ANDROID / "binder"
        limit = next(line for line in (binder / "parcel/mod.rs").read_text().splitlines()
                     if "const MAX_PARCEL:" in line)
        pilot(METER + limit + "\n"
              + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
              + f'#[path="{binder}/kept.rs"] mod kept;\n'
              + '#[allow(unfulfilled_lint_expectations)] pub mod bundle {\n'
              + bundle_source(binder) + '\n}\n'
              + f'#[path="{source("intent")}"] mod intent;\n' + r"""
mod subsystems{pub mod android{pub mod binder{pub use crate::{wire,bundle};}}}
use intent::{HostRequest,Intent};
use wire::{Reader,Writer};
fn main(){
    let mut other=Intent{action:Some("android.intent.action.VIEW".into()),
        mime_type:Some("text/plain".into()),uri:Some((1,"content://second/item".into())),
        package:Some("second".into()),flags:1,..Default::default()};
    let base=Intent{package:Some("first".into()),..Default::default()};
    let filled=base.clone().filled(other.clone()).unwrap();
    assert_eq!(filled.package,base.package);
    assert_eq!(filled.uri,other.uri);
    assert!(filled.host_request().is_none());
    let own=Intent{mime_type:Some("image/png".into()),..base};
    let kept=own.clone().filled(other.clone()).unwrap();
    assert_eq!(kept.mime_type,own.mime_type);assert!(kept.uri.is_none());
    let first=Intent{uri:Some((1,"content://first/item".into())),..own};
    assert_eq!(first.clone().filled(other.clone()).unwrap().uri,first.uri);
    other.package=None;
    assert!(matches!(other.host_request(),Some(HostRequest::View(_,_,false))));
    other.flags=0;assert!(other.host_request().is_none());
    other.flags=1;other.mime_type=Some("image/svg+xml".into());
    assert!(other.host_request().is_none());
    other.mime_type=Some("text/plain".into());
    for size in [4095,4096] {
        let head="content://second/";
        other.uri=Some((1,head.to_string()+&"a".repeat(size-head.len())));
        let mut parcel=Writer::default();other.write(&mut parcel);
        let pending=Intent::read_pending(&mut Reader::new(&parcel.bytes)).unwrap();
        assert_eq!(pending,other);
        let mut again=Writer::default();let mut objects=Vec::new();
        pending.write_with_objects(&mut again,&mut objects,|_|panic!());
        assert_eq!(again.bytes,parcel.bytes);assert!(objects.is_empty());
        assert!(Intent::read(&mut Reader::new(&parcel.bytes)).is_err());
        assert_eq!(Intent::read_activity(&mut Reader::new(&parcel.bytes)).is_ok(),size==4095);
        assert_eq!(pending.host_request().is_some(),size==4095);
        parcel.bytes.pop();
        assert!(Intent::read_pending(&mut Reader::new(&parcel.bytes)).is_err());
    }
    println!("bounded VIEW, pending parcel preserved, no transfer of destination");
}
""")
        self.owners("intent", codec=("read_pending", "filled", "write_inner"),
                    actions=("host_request", "install_apk_uri", "asks_own_settings"))

    def test_vold(self):
        session = source("vold", "session").read_text().replace("pub(crate) fn ", "fn ")
        lifecycle = "\n".join(method(session, name)
                              for name in ("registered", "reset", "prepare", "revoke"))
        storage = "\n".join(method(session, name) for name in ("acquire", "check"))
        enum = session[session.index("enum LaunchStorage {"):session.index("impl LaunchStorage {")]
        pilot(r"""
use std::{io::{self,Read,Write,ErrorKind}, os::unix::net::UnixStream};
const ILLEGAL_STATE:i32=-5;
struct InternalStorage(UnixStream);
""" + enum + "impl LaunchStorage {\n" + lifecycle + "\n}\nimpl InternalStorage {\n" + storage + r"""
}
fn main(){
    let mut callbacks=0;
    for mode in 0..5 {
        let (mut server,client)=UnixStream::pair().unwrap();
        if mode==0 {server.write_all(b"?").unwrap()}
        if mode==1 {server.write_all(b"V").unwrap()}
        if mode==2 {server.write_all(&[b'V',1]).unwrap()}
        if mode<=2 {
            server.shutdown(std::net::Shutdown::Write).unwrap();
            let error=InternalStorage::acquire(client,||panic!("premature callback")).err().unwrap();
            assert_eq!(error.kind(),[ErrorKind::PermissionDenied,ErrorKind::NotConnected,
                                      ErrorKind::InvalidData][mode]);
            continue;
        }
        let mut launch=LaunchStorage::Registering(server);
        launch.registered().unwrap();
        let acquired=InternalStorage::acquire(client,||{
            callbacks+=1;
            launch.reset().unwrap();
            launch.prepare(Some(0)).unwrap();
            if mode==3 {launch.revoke()}
            Ok(())
        });
        if mode==3 {
            assert_eq!(acquired.err().unwrap().kind(),ErrorKind::NotConnected);
        } else {
            let active=acquired.unwrap();active.check().unwrap();
            assert_eq!(launch.reset(),Err(ILLEGAL_STATE));
            assert_eq!(active.check().unwrap_err().kind(),ErrorKind::NotConnected);
            assert_eq!(launch.prepare(Some(0)),Err(ILLEGAL_STATE));
        }
    }
    assert_eq!(callbacks,2);
    println!("5 acquisitions, {callbacks} callbacks, only 1 lease, none after reset");
}
""")
        self.owners("vold", session=("acquire", "check", "registered", "reset"),
                    endpoint=("request", "dispatch", "answer", "observe"))

    def test_disabled_changes(self):
        profile = source("zygote", "profile").read_text()
        limit = next(line for line in profile.splitlines() if "const MAX_DISABLED_CHANGES:" in line)
        verify = function(profile, "without_disabled_changes").replace("pub(super) ", "")
        pilot(METER + limit.replace("pub(super) ", "") + "\n" + verify + r"""
fn request(list:&str)->Vec<String>{
    vec!["runtime".into(),format!("--disabled-compat-changes={list}"),"class".into(),"seq".into()]
}
fn ids(n:usize)->String{
    (1..=n).map(|i|i.to_string()).collect::<Vec<_>>().join(",")
}
fn main(){
    let plain=vec![String::from("runtime"),"class".into(),"seq".into()];
    assert_eq!(without_disabled_changes(&plain).unwrap(),plain);
    for bad in ["", "0", "+1", "01", "1,-2", "1, 2", "1,1", "4,3", "1,,2",
                "1,2,", "١", "18446744073709551616"]{
        assert!(without_disabled_changes(&request(bad)).is_none());
    }
    assert_eq!(without_disabled_changes(&request("18446744073709551615")).unwrap(),plain);
    assert!(without_disabled_changes(&request(&ids(513))).is_none());
    let mut wrong=request("1");wrong.swap(0,1);
    assert!(without_disabled_changes(&wrong).is_none());
    let mut duplicate=request("2");duplicate.insert(0,"--disabled-compat-changes=1".into());
    assert!(without_disabled_changes(&duplicate).is_none());
    let short=request("1");let long=request(&ids(512));
    let (one,small)=measured(||without_disabled_changes(&short));
    let (many,large)=measured(||without_disabled_changes(&long));
    assert_eq!(one.unwrap(),plain);assert_eq!(many.unwrap(),plain);
    println!("allocations and growth for 1 ID {small:?}, 512 IDs {large:?}");
    assert!(small.0>0,"output vector should exercise the meter");
    assert_eq!(large,small,"disabled IDs should not allocate per element");
}
""")
