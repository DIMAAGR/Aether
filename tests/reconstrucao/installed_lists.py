"""Count live projected records and certificate queries across an admitted list."""
import unittest

from .package_visibility import PACKAGE, PARTS, projection, region
from .constant_modules import pilot


def source():
    wire = (PACKAGE.parent / "binder/wire.rs").read_text()
    others = (PACKAGE / "authority/others/listing.rs").read_text()
    query = region(others, "    pub(in super::super) fn installed_list(", "\n}") + "\n"
    return (
        region(wire, "#[derive(Default)]\npub(crate) struct Writer", "\n#[cfg(test)]")
        + region(PARTS, "const GET_ACTIVITIES:", "const MATCH_DISABLED:")
        + region(PARTS, "impl PackageInfo {", "\n}").replace(
            "pub(in crate::subsystems::android::package) ", ""
        ) + "\n}\n" + projection()
        + "\nimpl PackageAuthority {\n"
        + query.replace("pub(in super::super) ", "").replace("super::super::microg::", "microg::")
        + "}\n"
    )


MODEL = r'''
use std::{io,sync::atomic::{AtomicUsize, Ordering::Relaxed}};
const TYPE_HANDLE:u32=0;
const INTERFACE_HEADER:u32=0;
const MATCH_FACTORY_ONLY:i64=0x20_0000;
const MATCH_APEX:i64=0x4000_0000;
const GET_INSTALLED_APPLICATIONS:u32=39;
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static REPORTS:AtomicUsize=AtomicUsize::new(0);

type Refusal=String;
fn malformed(_:io::Error)->String{"bad".into()}
fn unanswered(e:String)->String{e}
fn finish(r:&Reader)->Result<(),String>{if r.2{Err("tail".into())}else{Ok(())}}
fn own_user_only(_:u32,_:i32,f:i64,_:bool)->Result<i64,String>{Ok(f)}
struct Call<'a>{uid:u32,code:u32,_empty:&'a str}
struct Reader<'a>(i64,i32,bool,&'a str);
impl Reader<'_>{
    fn i64(&mut self)->io::Result<i64>{Ok(self.0)}
    fn i32(&mut self)->io::Result<i32>{Ok(self.1)}
}
struct State{app_id:i32}
struct Manifest{package:String}
struct Installed{state:State,manifest:Manifest,signing:Option<u8>}
struct Other{installed:Installed,requested:Vec<(String,i32)>}
struct PackageAuthority{
    packages:Vec<Installed>,others:Vec<Other>,requested:Vec<(String,i32)>,store:bool,
    microg_compat_enabled:bool,low_ram:bool,uptime_millis:fn()->io::Result<i64>
}
struct App{flags:i32,id:i32}
impl Drop for App{fn drop(&mut self){LIVE.fetch_sub(1,Relaxed);}}
impl App{fn write_to(&self,w:&mut Writer){w.i32(self.id);}}
struct PackageInfo{application_info:Option<App>,cert:i32}
impl PackageInfo{fn write_to(&self,w:&mut Writer){
    self.application_info.as_ref().unwrap().write_to(w); w.i32(self.cert);
}}
mod parcel_info{pub(super) use super::PackageInfo;pub type SigningInfo=u8;}
mod microg{
    use super::*;
    pub fn effective_signing<'a>(enabled:bool,name:&str,s:&'a u8)->std::borrow::Cow<'a,u8>{
        assert_eq!(name,s.to_string()); REPORTS.fetch_add(1,Relaxed);std::borrow::Cow::Owned(s+u8::from(enabled))
    }
}
mod app_info{
    use super::*;
    pub const FLAG_SYSTEM:i32=1;
    pub const ANSWERED_FLAGS:i64=0;
    pub const PARTS:i64=0x08000040;
    pub fn complete(p:&mut PackageInfo,_:&Manifest,s:Option<&u8>,_:&[(String,i32)],_:bool,f:i64)->io::Result<()>{
        if f & PARTS!=0 {p.cert=i32::from(*s.ok_or(io::ErrorKind::InvalidData)?);}
        Ok(())
    }
}
impl Installed{
    fn application_info(&self,f:i64,t:i64)->io::Result<App>{
        assert_eq!((f,t),(0,123));
        if self.manifest.package=="bad"{return Err(io::ErrorKind::InvalidData.into())}
        PEAK.fetch_max(LIVE.fetch_add(1,Relaxed)+1,Relaxed);
        Ok(App{flags:i32::from(self.state.app_id==3),id:self.state.app_id})
    }
    fn package_info(&self,f:i64,t:i64)->io::Result<PackageInfo>{
        Ok(PackageInfo{application_info:Some(self.application_info(f,t)?),cert:0})
    }
}
fn installed(id:i32)->Installed{
    Installed{state:State{app_id:id},manifest:Manifest{package:if id==2{"bad".into()}else{id.to_string()}},
              signing:(id!=4).then_some(id as u8)}
}
fn main(){
    let mut authority=PackageAuthority{packages:vec![installed(1)],others:(2..=5)
        .map(|id|Other{installed:installed(id),requested:vec![]}).collect(),
        requested:vec![],microg_compat_enabled:false,store:false,low_ram:false,uptime_millis:||Ok(123)};
    let mut excess=0;
    for enabled in [false,true]{
        authority.microg_compat_enabled=enabled;
        for (code,f,ids) in [
            (36,0,&[1,3,4,5][..]),(36,MATCH_APEX,&[1,3,4,5]),
            (39,0,&[1,3,4,5]),(36,MATCH_FACTORY_ONLY,&[3]),
            (36,64,&[1,3,5]),(36,0x08000000,&[1,3,5]),(36,0x08000040,&[1,3,5])
        ]{
            REPORTS.store(0,Relaxed);
            let mut out=Writer::default();out.i32(-7);
            let call=Call{uid:1,code,_empty:""};
            authority.installed_list(&call,&mut Reader(f,0,false,""),&mut out).unwrap();
            let mut expected=Writer::default();
            expected.i32(-7).i32(1).i32(ids.len() as i32).string(if code==39{
                "android.content.pm.ApplicationInfo"}else{"android.content.pm.PackageInfo"});
            let cert=f&0x08000040!=0;
            for &id in ids{
                expected.i32(1).i32(id);
                if code==36{expected.i32(if cert{id+i32::from(enabled)}else{0});}
            }
            assert_eq!(out.bytes,expected.bytes);
            assert_eq!(LIVE.load(Relaxed),0);
            let reports=REPORTS.load(Relaxed);
            if cert{assert_eq!(reports,3)}else{excess+=reports}
        }
    }
    authority.others.clear();
    let call=Call{uid:1,code:36,_empty:""};
    let mut empty=Writer::default();
    authority.installed_list(&call,&mut Reader(MATCH_FACTORY_ONLY,0,false,""),&mut empty).unwrap();
    assert_eq!(empty.bytes,[1,0,0,0,0,0,0,0]);
    for (uid,f,user,tail) in [(9,0,0,false),(1,2,0,false),(1,0,1,false),(1,0,0,true),(1,0,0,false)]{
        if (uid,f,user,tail)==(1,0,0,false){authority.packages[0].manifest.package="bad".into();}
        let mut out=Writer::default();
        assert!(authority.installed_list(&Call{uid,..call},&mut Reader(f,user,tail,""),&mut out).is_err());
        assert!(out.bytes.is_empty());
    }
    assert_eq!(LIVE.load(Relaxed),0);
    let peak=PEAK.load(Relaxed);
    println!("unrequested={excess} peak={peak}");
'''


class InstalledLists(unittest.TestCase):
    def test_closed_stderr(self):
        cases = MODEL.replace("fn main(){", "fn exercise(){")
        pilot(source() + cases + r"""
    assert_eq!((excess,peak), (0,1));
}
fn main(){
    use std::{os::{fd::OwnedFd,unix::net::UnixStream},process::{Command,Stdio}};
    if std::env::args().nth(1).is_some() {
        return exercise();
    }
    let (peer, channel) = UnixStream::pair().unwrap();
    drop(peer);
    let status = Command::new(std::env::current_exe().unwrap())
        .arg("closed").stderr(Stdio::from(OwnedFd::from(channel))).status().unwrap();
    assert!(status.success(), "{status}");
}
""")

    def test_projection(self):
        pilot(source() + MODEL + "assert_eq!(excess,0);\n}")

    def test_lifetime(self):
        pilot(source() + MODEL + "assert_eq!(peak,1);\n}")
