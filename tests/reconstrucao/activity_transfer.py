"""The facade owns historical oracles. Compile isolated children with inert peers."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot


ACT = ROOT / "src/core/app/activity"


class ActivityTransfer(unittest.TestCase):
    def test_facade(self):
        self.assertFalse(os.path.lexists(ACT.with_suffix(".rs")))
        data = (ACT / "mod.rs").read_bytes()
        start = data.index(b"#[cfg(test)]\nmod tests {")
        self.assertEqual(sha256(data[start:start+5531]).hexdigest(),
                         "979c6de50c2e9fc38dd9a0ed6a6ddae9ad6c1c9e650ed841161b4206ea11ceb4")
        self.assertIn(b'include_str!("../activity.args")', data)
        args = ACT.with_suffix(".args").read_bytes()
        self.assertNotIn(b"target/", args)
        for current, previous, count in (
            (b"essentials/android/store/", b"target/store/", 5),
            (b"essentials/android/aosp-profile/", b"target/m05-aosp-profile/", 1),
            (b"essentials/android/window-manager/", b"target/m05-window-manager/", 1),
        ):
            self.assertEqual(args.count(current), count)
            args = args.replace(current, previous)
        self.assertEqual(sha256(args).hexdigest(),
                         "79e68df163e4d4572db978d253d87b0f9d3bae96b10fb8033bff68764ee3c083")

    def test_bootstrap(self):
        self.assertTrue((ACT / "bootstrap.rs").is_file())
        with tempfile.TemporaryDirectory() as scratch:
            work = Path(scratch)
            digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
            probe = BOOT.replace("DIGEST_READER", function(digest, "parse_digest_hex"))
            (work / "probe.rs").write_text(probe.replace("BOOT_FILE", str(ACT / "bootstrap.rs")))
            subprocess.run(["rustc", "--edition=2024", "--cfg", 'feature="keystore"', "probe.rs"],
                           cwd=work, check=True)
            for wait, profile, result in (
                    (None, None, "none"), ("0", "ok", "bad"), ("1", None, "missing"),
                    (None, "fail", "da"), (None, "ok", "ok"), ("1", "ok", "daw")):
                env = {"EXPECT": result}
                if wait is not None:
                    env["TEST_WAIT"] = wait
                if profile:
                    env["TEST_PROFILE"] = profile
                subprocess.run(["./probe"], cwd=work, env=env, stdin=subprocess.DEVNULL, check=True)

    def test_provision(self):
        self.assertTrue((ACT / "provision.rs").is_file())
        pilot(PROVISION.replace("PROVISION_FILE", str(ACT / "provision.rs"))
              .replace("SETTINGS_FILE", str(ACT / "user_settings.rs")))


BOOT = r"""
use std::{cell::RefCell, io::{self,ErrorKind},path::Path,time::Duration,os::unix::net::UnixStream};
#[path="BOOT_FILE"] mod bootstrap;
mod shared { pub mod algorithms { pub mod digest {
DIGEST_READER
}}}
thread_local! {static EVENTS:RefCell<String>=RefCell::new(String::new());}
fn mark(c:char){EVENTS.with(|s|s.borrow_mut().push(c))}
fn execute(n:&str,p:&Path,i:bool,v:bool,h:Option<u16>)->io::Result<bool>{
 assert_eq!((n,p),("a",Path::new("b")));
 mark(match(i,v,h){(true,false,None)=>'i',(false,false,None)=>'r',(false,true,None)=>'p',
 (false,true,Some(0))=>'z',(false,true,Some(300))=>'w',_=>panic!()}); Ok(false)
}
mod app_worker {
 pub const WAIT_FOR_ACTIVITY:&str="TEST_WAIT";
 pub const CONFINEMENT:&str="TEST_PROFILE";
 pub fn wait_for_activity(_:std::fs::File)->std::io::Result<()>{super::mark('w');Ok(())}
}
mod platforms {
 pub mod memory { pub mod file {
 pub fn temporary_directory()->std::io::Result<()>{crate::mark('d');Ok(())}
 }}
 pub mod confinement {pub fn apply(s:&str)->std::io::Result<std::time::Duration>{
 crate::mark('a'); if s=="fail"{return Err(std::io::ErrorKind::PermissionDenied.into())}
 Ok(std::time::Duration::from_secs(4))
 }}
}
#[derive(Clone, Copy)] struct AdmittedApp;
impl AdmittedApp{
 fn from_digest(d:&str)->Option<Self>{(d=="known").then_some(Self)}
 fn package(&self)->&'static str{"x"} fn version(&self)->u32{42}
}
mod catalog{pub struct Entry; impl Entry {
 pub fn pins(_:crate::AdmittedApp)->std::io::Result<(&'static str,&'static str)>{
 crate::mark('c');Ok(("afafafafafafafafafafafafafafafafafafafafafafafafafafafafafafafaf","x/y"))}
}}
mod android {pub mod binder {pub mod host_service {pub mod launch {
 pub fn run(_:std::os::unix::net::UnixStream,p:&str,v:u32,c:&str,s:&[u8;32])->std::io::Result<()>{
 assert_eq!((p,v,c,s),("x",42,"x/y",&[0xaf;32]));crate::mark('l');Ok(())
 }
}}}}
fn main(){
 let p=Path::new("b");
 assert!(!bootstrap::run("a",p,true).unwrap());
 assert!(!bootstrap::run("a",p,false).unwrap());
 assert!(!bootstrap::preview("a",p).unwrap());
 for t in [0,300]{assert!(!bootstrap::window("a",p,t).unwrap());}
 assert_eq!(bootstrap::window("a",p,301).unwrap_err().kind(),ErrorKind::InvalidInput);
 let (a,b)=UnixStream::pair().unwrap();
 assert_eq!(bootstrap::launch_client(a,"bad").unwrap_err().kind(),ErrorKind::InvalidInput);
 bootstrap::launch_client(b,"known").unwrap();
 let out=bootstrap::confine_worker().map_err(|e|e.kind());
 let expected=match std::env::var("EXPECT").unwrap().as_str(){
 "none"=>{assert_eq!(out,Ok(None));""},
 "bad"=>{assert_eq!(out,Err(ErrorKind::InvalidInput));""},
 "missing"=>{assert_eq!(out,Err(ErrorKind::InvalidData));""},
 "da"=>{assert_eq!(out,Err(ErrorKind::PermissionDenied));"da"},
 s=>{assert_eq!(out,Ok(Some(Duration::from_secs(4))));if s=="ok"{"da"}else{"daw"}}
 };
 EVENTS.with(|e|assert_eq!(e.borrow().as_str(),format!("irpzwcl{expected}")));
}
"""

PROVISION = r"""
use std::{cell::RefCell,fs::{self,File},io::{self,ErrorKind},os::unix::fs::MetadataExt,path::Path};
#[path="PROVISION_FILE"] mod provision;
#[path="SETTINGS_FILE"] mod user_settings;
thread_local!{
 static EVENTS:RefCell<String>=RefCell::new(String::new());
 static INPUT:RefCell<Vec<u8>>=RefCell::new(Vec::new());
}
fn step(c:char){EVENTS.with(|e|e.borrow_mut().push(c))}
#[derive(Clone,Copy)]enum LaunchLogs{Full}
enum Phase{Install,Prepare}
mod volume{
 pub struct Lease{pub binding:Binding}
 pub struct Binding;
 impl Binding{pub fn checked(&self,p:&std::path::Path)->std::io::Result<std::fs::File>{
 crate::step('b');std::fs::File::open(p)
 }}
}
fn identity(_: &File)->io::Result<[u8;16]>{step('i');Ok([7;16])}
fn verify_owner(_: &Path,_:&File,o:&[u8;16])->io::Result<()>{assert_eq!(*o,[7;16]);step('v');Ok(())}
mod private_files{
 use super::*;
 pub fn open_directory(f:&File,n:&[u8])->io::Result<File>{
 step(match n{b"data"=>'d',b"system"=>'s',b"users"=>'u',b"0"=>'0',_=>panic!()});
 if n==b"0"{File::open("user")}else{f.try_clone()}
 }
 pub fn read_object(_: &File,k:&[u8],limit:usize)->io::Result<(Vec<u8>,())>{
 assert_eq!(k,b"settings_secure.xml");assert_eq!(limit,1<<20);step('r');
 let n=INPUT.with(|v|v.borrow_mut().remove(0));
 if n==b'!'{return Err(ErrorKind::InvalidData.into())}
 Ok((vec![n],()))
 }
}
fn session(_:&Path,_:&Path,_:&Path,d:&str,phase:Phase,_:LaunchLogs,l:Option<&volume::Lease>)->io::Result<bool>{
 assert!(l.is_some());let n=match phase{Phase::Install=>'I',Phase::Prepare=>'P'};step(n);
 if d=="swap"&&n=='P'{fs::rename("user","old")?;fs::create_dir("user")?}
 if d==format!("err{n}"){return Err(ErrorKind::BrokenPipe.into())}
 Ok(d!=format!("false{n}"))
}
fn run(s:&str,d:&str,want:&str)->Result<bool,ErrorKind>{
 INPUT.with(|v|*v.borrow_mut()=s.as_bytes().to_vec());
 let p=Path::new(".");let lease=volume::Lease{binding:volume::Binding};
 let out=provision::provision(p,p,p,d,LaunchLogs::Full,Some(&lease)).map_err(|e|e.kind());
 EVENTS.with(|e|assert_eq!(e.take(),want));out
}
fn main(){
 fs::create_dir("user").unwrap();
 let start="Ibidsu0";let r="vdsu0r";let round=format!("{r}P{r}");
 for n in ["I","P"]{
 let events=if n=="I"{"I".into()}else{format!("{start}{r}P")};
 assert_eq!(run("a",&format!("err{n}"),&events),Err(ErrorKind::BrokenPipe));
 assert_eq!(run("a",&format!("false{n}"),&events),Ok(false));
 }
 assert_eq!(run("!","",&format!("{start}{r}")),Err(ErrorKind::InvalidData));
 assert_eq!(run("a!","",&format!("{start}{round}")),Err(ErrorKind::InvalidData));
 assert_eq!(run("aa","",&format!("{start}{round}")),Ok(true));
 let all=format!("{start}{}",round.repeat(3));
 assert_eq!(run("ababcc","",&all),Ok(true));
 assert_eq!(run("ababab","",&all),Err(ErrorKind::Other));
 assert_eq!(run("aa","swap",&format!("{start}{r}Pvdsu0")),Err(ErrorKind::PermissionDenied));
}
"""
