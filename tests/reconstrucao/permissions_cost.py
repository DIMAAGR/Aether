"""The binding diagnostic compares both registries even on equal denials."""
import unittest

from .selecao import ROOT, function, pilot
from .system_split import cache_source, profile_source


ACTIVITY = ROOT / "src/core/app/activity"


class PermissionCost(unittest.TestCase):
    def test_lookup_by_key_retains_both_checks(self):
        source = (ACTIVITY / "visual/binding_check.rs").read_text()
        pilot(r"""
use std::{collections::{BTreeMap,BTreeSet},io,cell::Cell};
#[derive(PartialEq,Eq)] struct Definition { name:String, owner:u8 }
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static NAMES:AtomicUsize=AtomicUsize::new(0);
#[derive(PartialEq,Eq)] struct Name(String);
impl Name {
    fn as_str(&self)->&str { NAMES.fetch_add(1,Relaxed); &self.0 }
}
#[derive(PartialEq,Eq)] struct Requested { name:Name }
#[derive(Default)]
struct Permissions {
    entries:BTreeMap<String,Definition>,
    scans:Cell<u32>, gets:Cell<u32>, checks:Cell<u32>, denied:bool,
}
impl Permissions {
    fn definitions(&self)->impl Iterator<Item=&Definition> {
        self.entries.values().inspect(|_|self.scans.set(self.scans.get()+1))
    }
    fn definition(&self, name:&str)->Option<&Definition> {
        self.gets.set(self.gets.get()+1);
        self.entries.get(name)
    }
    fn check(&self,name:Option<&str>,uid:u32,pid:u32,caller:u32)->io::Result<bool>{
        self.checks.set(self.checks.get()+1);
        assert_eq!((uid,pid,caller),(10001,0,10001));
        if name==Some("error") {return Err(io::ErrorKind::BrokenPipe.into());}
        Ok(name==Some("different-result") && !self.denied)
    }
}
""" + function(source,"permission_differences") + r"""
fn main(){
    let mut installed=Permissions::default();
    let mut runtime=Permissions{denied:true,..Default::default()};
    for (registry,owner) in [(&mut installed,1),(&mut runtime,2)] {
        for i in 0..256 {
            let name=format!("a{i:03}");
            registry.entries.insert(name.clone(),Definition{name,owner:0});
        }
        let name="z".to_string();
        registry.entries.insert(name.clone(),Definition{name,owner});
    }
    let request=|name:&str|Requested{name:Name(name.to_owned())};
    let left=[request("z"),request("a001"),request("z")];
    let right=[request("different-result"),request("z")];
    let result=permission_differences(&installed,&runtime,&left,&right,10001).unwrap();
    assert_eq!(result,["filtros ou split de permissões","different-result","z"]);
    for r in [&installed,&runtime] {assert_eq!(r.checks.get(),3);}
    let error=permission_differences(&installed,&runtime,&[request("error")],&[],10001);
    assert_eq!(error.unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    let counts=(installed.scans.get()+runtime.scans.get(),installed.gets.get()+runtime.gets.get());
    println!("scanned, direct {counts:?}");
    assert_eq!(counts,(0,8));
    assert_eq!(NAMES.swap(0,Relaxed),6);
    let separate=[request("z"),request("a001"),request("z")];
    for same in [&left,&separate] {
        for r in [&installed,&runtime] {r.checks.set(0);r.gets.set(0);}
        let differences=permission_differences(&installed,&runtime,&left,same,10001).unwrap();
        assert_eq!(differences,["z"]);
        for r in [&installed,&runtime] {assert_eq!((r.gets.get(),r.checks.get()),(2,2));}
        assert_eq!(NAMES.swap(0,Relaxed),3);
    }
}
""")

    def test_split_consumers_do_not_clone_whole_collector(self):
        profile = profile_source("compatibility")
        selection = profile[profile.index("pub(super) fn platform_rules("):
                            profile.index("fn load_platform_rules(")]
        selection += cache_source(profile_source("mod")) + "\n"
        if "fn platform_splits(" not in selection:
            selection += """
pub(super) fn platform_splits(low_ram:bool) -> io::Result<Vec<u32>> {
    Ok(platform_rules(low_ram)?.take_splits())
}
"""
        pilot(r"""
use std::{io,sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static CLONES:AtomicUsize=AtomicUsize::new(0);
static LOADS:AtomicUsize=AtomicUsize::new(0);
mod android {pub mod package {pub mod system_config {
    use super::super::super::*;
    pub type SplitPermission=u32;
    pub struct Collector(pub Vec<u32>);
    impl Clone for Collector {
        fn clone(&self)->Self{
            CLONES.fetch_add(1,SeqCst);
            Self(self.0.clone())
        }
    }
    impl Collector {
        pub fn take_splits(&mut self)->Vec<u32>{std::mem::take(&mut self.0)}
        pub fn splits(&self)->&[u32]{&self.0}
    }
}}}
mod profile {
    use super::*;
    fn load_platform_rules(low:bool)->io::Result<android::package::system_config::Collector>{
        LOADS.fetch_add(1,SeqCst);
        Ok(android::package::system_config::Collector(vec![if low {2} else {1}]))
    }
""" + selection + r"""
}
fn main(){
    for low in [false,true,false,true] {
        assert_eq!(profile::platform_splits(low).unwrap().to_vec(),[if low {2} else {1}]);
    }
    let mut owned=profile::platform_rules(false).unwrap();
    assert_eq!(owned.take_splits(),[1]);
    assert_eq!(profile::platform_splits(false).unwrap().to_vec(),[1]);
    assert_eq!(LOADS.load(SeqCst),2);
    println!("collector copies {}",CLONES.load(SeqCst));
    assert_eq!(CLONES.load(SeqCst),1);
}
""")
        for file in ["binding_check.rs", "neighbors/identity.rs", "permission_choices.rs"]:
            text = (ACTIVITY / "visual" / file).read_text()
            self.assertIn("system_profile::platform_splits(", text)
            self.assertNotIn("?.take_splits()", text)

    def test_modified_manifest_never_populates_cache(self):
        profile = profile_source("image") + profile_source("mod")
        methods = function(profile, "platform_manifest")
        if "fn with_verified_apk" in profile:
            methods += "\n" + function(profile, "with_verified_apk")
        pilot(r"""
use std::{io, sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static VERSION:AtomicUsize=AtomicUsize::new(0);
static PARSES:AtomicUsize=AtomicUsize::new(0);
const GRANTS:[(&str,&str);1]=[("apk","digest")];
const MAX:u64=32;
const BAD:io::ErrorKind=io::ErrorKind::InvalidData;
struct File;
struct Metadata(usize);
impl File {
    fn metadata(&self)->io::Result<Metadata>{Ok(Metadata(VERSION.load(SeqCst)))}
}
impl Metadata {fn len(&self)->u64{2} fn is_file(&self)->bool{true}}
fn source(_: &(),_:&str)->io::Result<File>{Ok(File)}
fn verify(_:&File,pin:&str)->io::Result<()>{assert_eq!(pin,"digest");Ok(())}
mod platforms {pub mod runtime {
    pub fn root()->std::path::PathBuf{std::path::PathBuf::new()}
}}
mod profile_inputs {
    pub const PRODUCT:&str="android";
    pub fn image(_: &str)->std::io::Result<()>{Ok(())}
}
mod private_files {
    pub fn open_directory_nofollow(_: &std::path::Path)->std::io::Result<()>{Ok(())}
    use super::*;
    pub fn same_version(a:&Metadata,b:&Metadata)->io::Result<()>{
        if a.0!=b.0 {return Err(BAD.into());} Ok(())
    }
}
mod android { pub mod package {
    use super::super::*;
    #[derive(Clone,Debug)] pub struct Manifest;
    pub fn platform_manifest_from_file(_:&File)->io::Result<Manifest>{
        if PARSES.fetch_add(1,SeqCst)==0 {VERSION.fetch_add(1,SeqCst);}
        Ok(Manifest)
    }
}}
mod profile {
    use super::*;
""" + methods + r"""
}
fn main(){
    assert_eq!(profile::platform_manifest().unwrap_err().kind(),BAD);
    profile::platform_manifest().unwrap();
    assert_eq!(PARSES.load(SeqCst),2);
}
""")

    def test_platform_permissions_are_private_to_each_user(self):
        profile = profile_source("image")
        helpers = cache_source(profile_source("mod")) + "\n"
        if "struct PermissionSource" in profile:
            helpers += profile[profile.index("pub(super) struct PermissionSource"):
                               profile.index("/// QuickCore has no staged SystemServer")]
            request = "profile::permission_source()?.registry()"
        else:
            src = (ACTIVITY / "visual/permission_choices.rs").read_text()
            request = function(src, "requests").split("let mut registry = ")[1].split("?;")[0]
        pilot(r"""
use std::{io,sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static BUILDS:AtomicUsize=AtomicUsize::new(0);
static LOADS:AtomicUsize=AtomicUsize::new(0);
mod android {
    use super::*;
    pub mod package {pub struct Manifest;}
    pub mod permissions {
        use super::*;
        #[derive(Clone)] pub struct Permissions(pub Vec<String>);
        impl Permissions {
            pub fn new(_: &package::Manifest)->io::Result<Self>{
                if BUILDS.fetch_add(1,SeqCst)==0 {return Err(io::ErrorKind::InvalidData.into());}
                Ok(Permissions(Vec::new()))
            }
        }
    }
}
use android::{package::Manifest,permissions::Permissions};
mod profile {
    use super::*;
    pub(super) fn platform_manifest()->io::Result<Manifest>{
        LOADS.fetch_add(1,SeqCst); Ok(Manifest)
    }
""" + helpers + r"""
}
use profile as system_profile;
fn request()->io::Result<Permissions>{""" + request + r"""}
fn main(){
    assert!(request().is_err());
    let mut first=request().unwrap();
    first.0.push("one".to_owned());
    let mut second=request().unwrap();
    assert!(second.0.is_empty());
    second.0.push("two".to_owned());
    assert_eq!(first.0,["one"]);
    let counts=(LOADS.load(SeqCst),BUILDS.load(SeqCst));
    println!("manifest requests, registry builds {counts:?}");
    assert_eq!(counts,(1,2));
}
""")
