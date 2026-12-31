"""Repeated work and copies in the owners of private channels. No guest or worker."""
import re
import unittest

from .selecao import ROOT, function, pilot
from .constant_modules import pilot as constants_pilot
from .linux_words import WORDS
from .private_directory import creation_helpers
from .unix_retire import host


ACTIVITY = ROOT / "src/core/app/activity"
DOMAIN = ACTIVITY / "binder_domain"
POLICY = ROOT / "src/subsystems/android/binder/policy/access.rs"
TESTS = "\n#[cfg(test)]\nmod "


def production(path):
    return path.read_text().split(TESTS)[0]


NEIGHBORS = r"""
use std::{cell::Cell,collections::{BTreeMap,BTreeSet},fs::{self,File},io::{self,Read},
          sync::{Arc,Mutex,MutexGuard}};
thread_local!{static RECORDS:Cell<usize>=const{Cell::new(0)};static HASHES:Cell<usize>=const{Cell::new(0)};
              static SEEN:Cell<bool>=const{Cell::new(true)};}
const SOURCE_LIMIT:u64=1<<20;const LIBRARY_LIMIT:u64=1<<20;
const OLD:&str="/data/app/~~a==/org.other-b==";const NEW:&str="/data/app/~~c==/org.other-d==";
struct Known{package:String,has_runtime:bool,digest:[u8;32]}
struct Library{file:File,late:[u8;24]}
#[derive(Default)]
struct State{callers:BTreeSet<String>,libraries:BTreeMap<(String,String),Arc<Library>>}
#[derive(Default)]
struct Shared{state:Mutex<State>}
impl Shared{
    fn state(&self)->MutexGuard<'_,State>{self.state.lock().unwrap()}
    fn own(&self)->io::Result<Arc<Known>>{Ok(known("org.own"))}
    fn app(&self,name:&str)->io::Result<Option<Arc<Known>>>{Ok((name=="org.other").then(||known(name)))}
    fn sees(&self,_:&Known,_:&Known)->io::Result<bool>{Ok(SEEN.get())}
}
fn known(name:&str)->Arc<Known>{Arc::new(Known{package:name.into(),has_runtime:true,digest:[1;32]})}
struct Package{code_path:String}struct Recorded{package:Package}
fn recorded(_:&Known)->io::Result<Recorded>{
    RECORDS.set(RECORDS.get()+1);
    Ok(Recorded{package:Package{code_path:fs::read_to_string("path").unwrap()}})
}
mod app_info{pub fn code_path(_:&str,_:&[u8;16],_:&[u8;16])->String{unreachable!()}}
mod container{use super::*;pub fn base_file(_:&str)->io::Result<File>{File::open("base")}
    pub fn random()->io::Result<u128>{Ok(1)}}
mod package{
    pub struct Late{pub offset:u64,pub size:u64,pub data:u64}
    pub fn loadable_library(b:Vec<u8>)->(Vec<u8>,Option<Late>){(b,Some(Late{offset:1,size:2,data:3}))}
}
mod private_files{use super::*;
""" + creation_helpers() + r"""
    pub fn same_version(_:&fs::Metadata,_:&fs::Metadata)->io::Result<()>{Ok(())}
    pub fn make_directory(_:&File,n:&[u8])->io::Result<()>{fs::create_dir(std::str::from_utf8(n).unwrap())}
    pub fn open_directory(_:&File,n:&[u8])->io::Result<File>{File::open(std::str::from_utf8(n).unwrap())}
    pub fn remove_directory(_:&File,n:&[u8])->io::Result<()>{fs::remove_dir(std::str::from_utf8(n).unwrap())}
    pub fn readonly_snapshot(_:&File,b:&[u8])->io::Result<File>{fs::write("library",b)?;File::open("library")}
}
mod platforms{
    pub mod memory{pub mod file{pub fn temporary_directory()->std::io::Result<&'static str>{Ok(".")}}}
    pub mod process{pub fn entropy(b:&mut[u8])->std::io::Result<()>{b.fill(1);Ok(())}}
}
mod shared{
    pub mod algorithms{pub mod digest{pub fn sha256_stream(_:&std::fs::File,_:u64)->std::io::Result<[u8;32]>{
        crate::HASHES.set(crate::HASHES.get()+1);
        Ok([std::fs::read("base")?[0];32])}}}
    pub mod codecs{pub mod zip{pub struct ZipArchive;impl ZipArchive{
        pub fn peek(_:&std::fs::File,n:&str,_:u64)->std::io::Result<Option<Vec<u8>>>{
            Ok((n!="lib/arm64-v8a/libnone.so").then(||n.as_bytes().to_vec()))}}}}
}
"""


PROVIDER = r"""
use std::{cell::Cell,io,sync::Arc};
thread_local!{static DECODED:Cell<usize>=const{Cell::new(0)};static BROKEN:Cell<bool>=const{Cell::new(false)};
              static INFO:Cell<Option<ProviderInfo>>=const{Cell::new(None)};}
struct Item{name:Option<String>}struct Component{item:Item,exported:bool}
struct PathPermission{read:Option<String>,write:Option<String>}
struct ProviderInfo{component:Component,read_permission:Option<String>,write_permission:Option<String>,
    path_permissions:Option<Vec<PathPermission>>}
struct OtherProvider{package:String,uid:u32,info:ProviderInfo,refusal:Option<String>}
struct Manifest{permissions:Vec<String>}
struct Known{manifest:Manifest,uid:u32}
struct Signers;impl Signers{fn shares(&self,_:Signers,_:u8)->bool{true}}
impl Known{fn who(&self)->Signers{Signers}}
fn known()->Arc<Known>{Arc::new(Known{uid:10100,manifest:Manifest{permissions:
    ["a","b","c","d","normal","signature","dangerous"].map(String::from).into()}})}
struct Shared;impl Shared{
    fn owner_of(&self,_:&str)->io::Result<Option<String>>{Ok(Some("other".into()))}
    fn own(&self)->io::Result<Arc<Known>>{Ok(known())}
}
struct Neighbors{shared:Shared}
impl Neighbors{fn visible(&self,_:&str)->io::Result<Option<Arc<Known>>>{Ok(Some(known()))}}
mod package{pub mod signature{pub const PERMISSION:u8=1;}}
mod system_profile{pub fn resolve_optional_libraries_cached(_:&super::Manifest)->std::io::Result<Option<()>>{Ok(None)}}
mod app_info{pub fn offered_provider_with_libraries(_:&super::Manifest,_:u32,_:&str,_:Option<&()>)
    ->std::io::Result<Option<super::ProviderInfo>>{Ok(super::INFO.take())}}
mod permission_decl{
    pub const PROTECTION_NORMAL:i32=0;pub const PROTECTION_SIGNATURE:i32=2;
    pub struct Definition{pub name:String,level:i32}
    impl Definition{pub fn base(&self)->i32{self.level}}
    pub fn definitions(_:&super::Manifest)->std::io::Result<Vec<Definition>>{
        super::DECODED.set(super::DECODED.get()+1);
        if super::BROKEN.get(){return Err(std::io::ErrorKind::InvalidData.into())}
        Ok([("normal",0),("signature",2),("dangerous",1),("unrequested",0),("normal",1)]
            .map(|(name,level)|Definition{name:name.into(),level}).into())
    }
}
"""


class ChannelOwners(unittest.TestCase):
    def test_library(self):
        code = (ACTIVITY / "visual/neighbors/code.rs").read_text()
        code = code[code.index("enum Node {"):].replace("pub(super) ", "")
        constants_pilot("use crate::core::constants::android::apk::BASE_APK;\n" + NEIGHBORS + code + r"""
fn main(){
    fs::write("path",OLD).unwrap();fs::write("base",[1]).unwrap();
    let shared=Arc::new(Shared::default());
    let costs=||(RECORDS.replace(0),HASHES.replace(0));
    let open=|path:&str|open_neighbor_node(&shared,path);
    let first=format!("{OLD}/lib/arm64/libone.so");
    let Some(Node::Library(one))=open(&first).unwrap() else {panic!()};
    assert_eq!(&one.late[..8],1u64.to_le_bytes());
    let new=costs();println!("new library: {new:?} visibility records and digests");
    let Some(Node::Library(again))=open(&first).unwrap() else {panic!()};
    assert!(Arc::ptr_eq(&one,&again));
    assert_eq!(costs(),(1,0),"an open library still asks whether the other is seen");
    assert!(matches!(open(&format!("{OLD}/base.apk")).unwrap(),Some(Node::Plain(_))));
    assert_eq!(costs(),(1,1));
    assert!(matches!(open(&format!("{OLD}/lib/arm64")).unwrap(),Some(Node::Plain(_))));
    assert_eq!(costs(),(1,0));
    assert!(open(&format!("{OLD}/lib/arm64/libnone.so")).unwrap().is_none());costs();
    // Another installation: neither the old path nor its cached library stays valid.
    fs::write("path",NEW).unwrap();
    assert!(open(&first).unwrap().is_none());
    fs::write("path",OLD).unwrap();
    // The other is no longer seen, even with the library already open.
    SEEN.set(false);
    assert!(open(&first).unwrap().is_none());
    shared.state().callers.insert("org.other".into());
    assert!(open(&first).unwrap().is_some());
    // Different bytes under the same name are refused.
    fs::write("base",[2]).unwrap();
    for path in ["base.apk","lib/arm64/libtwo.so"] {
        let error=open(&format!("{OLD}/{path}")).err().unwrap();
        assert_eq!(error.kind(),io::ErrorKind::PermissionDenied);
    }
    assert_eq!(shared.state().libraries.len(),1);
    assert_eq!(new,(1,1),"the same visibility was decided twice");
}
""")

    def test_accesses(self):
        source = POLICY.read_text()
        self.assertEqual(source.count("for access in"), 1, "one loop asks for a list of accesses")
        constants_pilot(WORDS + host() + r"""
mod broker { pub mod policy {
#[derive(Clone,Copy)]
pub enum FixturePrincipal{SystemServer,HostedActivity(u8),Lmkd,Keystore,Other}
impl FixturePrincipal{
    pub fn uid(self)->u32{1000}
    pub fn context(self)->&'static str{match self{Self::Lmkd=>"lmkd",Self::Other=>"other",_=>"server"}}
}
pub mod access {
""" + source[:source.index("/// Check the property access")] + r"""
use FixturePrincipal::*;
type Ask=fn(&mut Policy)->std::io::Result<bool>;
pub fn run(){
    let cases:[(Ask,&[&str]);5]=[
        (|p|p.manage_display(SystemServer),&["server u:object_r:display_service:s0 service_manager add",
            "server u:object_r:surfaceflinger_service:s0 service_manager find","server u:r:surfaceflinger:s0 binder call"]),
        (|p|p.suspend_blocker(SystemServer),&["server u:object_r:hal_system_suspend_service:s0 service_manager find",
            "server u:r:system_suspend:s0 binder call","server u:r:system_suspend:s0 binder transfer"]),
        (|p|p.reach_zygote(),&["server u:object_r:zygote_socket:s0 sock_file write",
            "server u:r:zygote:s0 unix_stream_socket connectto"]),
        (|p|p.reach_lmkd(Other),&["other u:object_r:lmkd_socket:s0 sock_file write",
            "other u:r:lmkd:s0 unix_stream_socket connectto"]),
        (|p|p.end_process(Other),&["lmkd other file write","lmkd other process sigkill"]),
    ];
    for (ask,wanted) in cases {
        for allowed in 0..=wanted.len() {
            let (socket,mut peer)=UnixStream::pair().unwrap();
            let mut policy=Policy::new(socket).unwrap();
            for at in 0..wanted.len() {peer.write_all(&[u8::from(at<allowed)]).unwrap();}
            assert_eq!(ask(&mut policy).unwrap(),allowed==wanted.len());
            drop(policy);
            let mut sent=Vec::new();peer.read_to_end(&mut sent).unwrap();
            let mut frames=Vec::new();
            for text in wanted.iter().take(allowed+1) {
                frames.extend((text.len() as u16).to_le_bytes());frames.extend(text.as_bytes());
            }
            assert_eq!(sent,frames,"asked after a refusal, or in another order");
        }
    }
    let (socket,_peer)=UnixStream::pair().unwrap();
    let mut policy=Policy::new(socket).unwrap();
    assert!(!policy.manage_display(Other).unwrap()&&!policy.suspend_blocker(HostedActivity(1)).unwrap());
}
}}}
fn main(){broker::policy::access::run()}
""")

    def test_environment(self):
        sources = {p.relative_to(DOMAIN).as_posix(): production(p) for p in DOMAIN.rglob("*.rs")}
        copies = {n: len(re.findall(r"\.env_remove\(\w+\)", s)) for n, s in sources.items()}
        self.assertEqual({n: c for n, c in copies.items() if c}, {"mod.rs": 1})
        lookups = {n: s.count("PROFILE\n") + s.count("PROFILE.") for n, s in sources.items()}
        self.assertFalse(any(lookups.values()))
        decoder = ROOT / "src/core/services/configuration/activity.rs"
        self.assertTrue(decoder.is_file())
        main = sources["mod.rs"]
        pilot('mod core { #[path="' + str(decoder) + '"] pub mod activity; }' + r"""
use std::{ffi::{OsStr,OsString},io,process::Command};
const PROFILE:&str="--other x\n--framework-assets target/a b\n--framework-assets late\n";
""" + function(main, "copy_env").replace("pub(super) ", "") + r"""
fn main(){
    let mut parent=Command::new("/usr/bin/env");
    parent.env("SET","one").env("EMPTY","").env_remove("GONE");
    let kept:Vec<(OsString,Option<OsString>)>=
        parent.get_envs().map(|(k,v)|(k.into(),v.map(Into::into))).collect();
    let mut from_command=Command::new("/usr/bin/env");
    from_command.env("GONE","inherited").env("SET","old").env("OWN","1");
    let mut from_list=Command::new("/usr/bin/env");
    from_list.env("GONE","inherited").env("SET","old").env("OWN","1");
    copy_env(&mut from_command,parent.get_envs());
    copy_env(&mut from_list,kept.iter().map(|(k,v)|(k.as_os_str(),v.as_deref())));
    let wanted=[("EMPTY",Some("")),("GONE",None),("OWN",Some("1")),("SET",Some("one"))];
    for command in [&from_command,&from_list] {
        assert!(command.get_envs().eq(wanted.map(|(k,v)|(OsStr::new(k),v.map(OsStr::new)))));
    }
    use std::path::Path;
    use core::activity::ActivityPaths;
    let visits = std::cell::Cell::new(0);
    let paths = ActivityPaths::parse(PROFILE.lines().inspect(|_| visits.set(visits.get()+1)));
    for _ in 0..32 {
        for root in [Path::new("/one"),Path::new("/two")] {
            assert_eq!(paths.framework(root).unwrap(),root.join("target/a b"));
            assert_eq!(paths.archive(root).unwrap_err().kind(),io::ErrorKind::InvalidData);
        }
    }
    assert_eq!(visits.get(),3);
    let root=Path::new("/root");
    let p=ActivityPaths::parse("--apex-archiveX no\n--apex-archive yes\r\n--window-manager-profile \n".lines());
    assert_eq!(p.archive(root).unwrap(),root.join("yes"));
    assert_eq!(p.window(root).unwrap(),root.join(""));
    assert_eq!(p.framework(root).unwrap_err().kind(),io::ErrorKind::InvalidData);
}
""")

    def test_provider(self):
        base = ACTIVITY / "visual/neighbors"
        text = (base / "mod.rs").read_text()
        body = text[text.index("    fn provider(\n"):text.index("    fn installed(")]
        identity = (base / "identity.rs").read_text()
        grants = identity[identity.index("/// Whether `caller` holds a permission that `owner`"):
                          identity.index("/// The platform permissions of an app")].replace("pub(super) ", "")
        pilot(PROVIDER + grants + "impl Neighbors {\n" + body + r"""
}
fn ask(read:Option<&str>,write:Option<&str>,paths:&[&str],exported:bool)->io::Result<Option<String>>{
    let text=|v:&str|v.to_owned();
    let paths=paths.iter().map(|p|PathPermission{read:Some(text(p)),write:None}).collect();
    let info=ProviderInfo{component:Component{item:Item{name:Some("Class".into())},exported},
        read_permission:read.map(text),write_permission:write.map(text),path_permissions:Some(paths)};
    INFO.set(Some(info));DECODED.set(0);
    let mut session=Neighbors{shared:Shared};
    Ok(session.provider("authority",&|name|name=="platform")?.unwrap().refusal)
}
fn main(){
    // A refusal considers every entry of the provider.
    let refused=ask(Some("a"),Some("a"),&["b","c","d"],true).unwrap();
    let cost=DECODED.get();println!("decoded the declarations {cost} times");
    assert_eq!(refused.unwrap(),"Class requires a or a");
    assert_eq!(ask(Some("absent"),Some("normal"),&["b"],true).unwrap(),None);
    assert_eq!(ask(Some("signature"),Some("dangerous"),&[],true).unwrap(),None);
    assert!(ask(Some("dangerous"),Some("unrequested"),&[],true).unwrap().is_some());
    // An answer that needs no declaration reads none, broken or not.
    BROKEN.set(true);
    assert_eq!(ask(Some("platform"),Some("a"),&[],true).unwrap(),None);assert_eq!(DECODED.get(),0);
    assert_eq!(ask(None,Some("a"),&[],true).unwrap(),None);assert_eq!(DECODED.get(),0);
    assert_eq!(ask(Some("a"),None,&[],false).unwrap().unwrap(),"Class is not exported from UID 10100");
    assert_eq!(DECODED.get(),0);
    assert_eq!(ask(Some("a"),Some("platform"),&[],true).unwrap_err().kind(),io::ErrorKind::InvalidData);
    assert_eq!(cost,1,"the same declarations were decoded for each entry");
}
""")
