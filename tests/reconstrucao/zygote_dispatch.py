"""Owned Zygote input, registration cardinality and refusal without payload."""
import unittest

from .admission_cost import check
from .intent_owners import source
from .properties_area import METER
from .refusal_clients import run
from .selecao import pilot


PROFILE = source("zygote", "profile")


class ZygoteDispatch(unittest.TestCase):
    def test_closed(self):
        code = f'#[path="{source("zygote")}"] mod zygote;\n' + r"""
use std::{io::{Read,Write},net::Shutdown,os::unix::net::UnixStream,time::Duration};
mod platforms { pub mod unix_stream {
    pub struct Interruptible<'a>(pub &'a std::os::unix::net::UnixStream);
    impl std::io::Read for Interruptible<'_>{
        fn read(&mut self,b:&mut[u8])->std::io::Result<usize>{std::io::Read::read(&mut self.0,b)}
    }
}}
mod admission {
    #[derive(Clone,Copy)]pub struct AdmittedApp;
    impl AdmittedApp{
        pub fn registered_launch(_: &str,_:u16)->Option<Self>{None}
        pub fn tag(self)->u64{unreachable!()}
    }
}
fn main(){
    let (control,mut peer)=UnixStream::pair().unwrap();
    let mut worker=None;
    let mut client=zygote::Connection::open(&mut worker,&control).unwrap();
    client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    drop(control);
    client.write_all(b"4\n--runtime-args\n--disabled-compat-changes=27\nuntrusted/token\nseq=1\n1\n--query-abi-list\nx\n").unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    let mut response=Vec::new();
    client.read_to_end(&mut response).unwrap();
    assert_eq!(response,b"\xff\xff\xff\xff\0\0\0\0\x09arm64-v8a");
    drop(worker);
    assert_eq!(peer.read(&mut [0;1]).unwrap(),0);
}
"""
        self.assertEqual(run(code, closed=True),
                         b"level=WARN event=zygote.refused\nlevel=WARN event=zygote.channel kind=InvalidData\n")

    def test_ownership(self):
        profile = PROFILE.read_text()
        body = profile[profile.index("pub(super) const MAX_DISABLED_CHANGES:"):
                       profile.index("pub(super) fn system_ui(")]
        pilot(METER + body.replace("pub(super) ", "") + r"""
fn main(){
    for n in [0,1,512] {
        let mut v=vec!["--runtime-args".to_owned(),"class".into(),"seq=9".into()];
        if n>0 {
            let ids=(1..=n).map(|i|i.to_string()).collect::<Vec<_>>().join(",");
            v.insert(1,format!("--disabled-compat-changes={ids}"));
        }
        let start=v.as_ptr();
        let class=v[v.len()-2].as_ptr();
        let (answer,cost)=measured(move||without_disabled_changes(v));
        let a=answer.unwrap();
        assert_eq!(a,["--runtime-args","class","seq=9"]);
        eprintln!("ids={n} cost={cost:?}");
        assert_eq!(cost,(0,0));
        assert_eq!(a.as_ptr(),start);
        assert_eq!(a[1].as_ptr(),class);
    }
}
""")

    def test_registry(self):
        check(f'#[path="{PROFILE}"] mod profile;\n' + r"""
    let rows=registry();
    assert!(rows.len()>1);
    let request=|package:&str,sdk:u16| {
        let mut args=profile::PROBE.iter().map(|s|
            s.replace("dev.aether.activityprobe",package)
             .replace("version=35",&format!("version={sdk}"))
             .replace("Version=35",&format!("Version={sdk}"))).collect::<Vec<_>>();
        args.extend([format!("--pkg-data-info-map={package},null,57"),
            "--bind-mount-data-dirs".into(),"android.app.ActivityThread".into(),"seq=13".into()]);
        args
    };
    let row=rows.last().unwrap();
    let pos=rows.iter().position(|r|r.package==row.package && r.target_sdk==row.target_sdk).unwrap();
    let mut valid=request(&row.package,row.target_sdk);
    let missing=request("org.absent.synthetic",row.target_sdk);
    for (args,expect) in [(&valid,Some([13,57,0,2+pos as u64])),(&missing,None)]{
        VISITS.store(0,Relaxed);
        assert_eq!(profile::probe(args),expect);
        let visits=VISITS.swap(0,Relaxed);
        eprintln!("rows={} visits={visits}",rows.len());
        assert_eq!(visits,1);
    }
    for (index,bad) in [(5,format!("--target-sdk-version=0{}",row.target_sdk)),
                         (5,format!("--target-sdk-version=+{}",row.target_sdk)),
                         (8,"--seinfo=default:targetSdkVersion=0:complete".into()),
                         (7,"--nice-name=other".into()),
                         (9,"--app-data-dir=/data/user/0/other".into()),
                         (10,"--package-name=other".into())] {
        let mut other=valid.clone(); other[index]=bad;
        assert_eq!(profile::probe(&other),None);
    }
    valid.insert(9,profile::INSTRUCTION_SET.into());
    assert_eq!(profile::probe(&valid),Some([13,57,0,2+pos as u64]));
    AdmittedApp::bind_session("a".repeat(64),"b".repeat(64),"org.absent.synthetic".into(),
        1,"org.absent.synthetic.Main".into(),row.target_sdk,vec![],vec![]).unwrap();
    assert_eq!(profile::probe(&missing),None);
""")

    def test_sequence(self):
        src = PROFILE.read_text()
        pilot(METER + r"""
mod admission{
    #[derive(Clone, Copy)]pub struct AdmittedApp;
    impl AdmittedApp{
        pub fn registered_launch(_: &str,_:u16)->Option<Self>{None}
        pub fn tag(self)->u64{unreachable!()}
    }
}
mod zygote {
const INSTRUCTION_SET:&str="--instruction-set=arm64";
""" + src[src.index("pub(super) const SYSTEM_UI:"):].replace(
            "super::super::admission::", "super::admission::") + r"""
pub fn run(){
    let mut args=SYSTEM_UI.iter().copied().chain([
        "--pkg-data-info-map=android,null,44,com.android.providers.settings,null,47,com.android.location.fused,null,60",
        "android.app.ActivityThread", "seq=6",
    ]).map(str::to_owned).collect::<Vec<_>>();
    for invalid in ["seq=", "seq=0","seq=01","seq=+6","seq=-6","seq=6 ","seq=9223372036854775808","6"] {
        *args.last_mut().unwrap()=invalid.into();
        assert_eq!(system_ui(&args),None);
    }
    for n in [1,i64::MAX] {
        *args.last_mut().unwrap()=format!("seq={n}");
        let (frame,cost)=crate::measured(||system_ui(&args));
        assert_eq!(frame,Some([n as u64,44,47,60]));
        eprintln!("seq={n} cost={cost:?}");
        assert_eq!(cost,(0,0));
    }
}
}
fn main(){zygote::run()}
""")
