"""AET-246. The profile facade owns shared pins, validation and cache lifetime."""
from hashlib import sha256
import re
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot

APP = ROOT / "src/core/app/activity"
PROFILE = APP / "system_profile"
OLD = APP / "system_profile.rs"
INLINE = "fb12b8256b00536e6150f6563dc52d96a2ec84b205d63b9aea0678a3cda05824"
CONTENTS = {
    "mod": """has_stored_blob packages reviewed_packages system_image new get
              with_verified_apk visit_pinned_files verify""",
    "compatibility": """compat_config verified_xml visual_properties compat_changes platform_rules
                         platform_splits platform_profile load_platform_rules features""",
    "libraries": """base_without_library_config config_path check_library_config
                    shared_java_libraries resolve_optional_libraries resolve_optional_libraries_cached
                    visit_reviewed_manifests resolve_optional_libraries_with_names
                    library_rules resolve_staged""",
    "image": """registry permission_source platform_manifest platform_package platform_apk
                core_defaults settings_provider measure serial parallel""",
    "staging": "geometry clone_verified stage visit_reviewed_packages installation_image",
}


def profile_source(module):
    """A pilot embeds child methods one level nearer to its crate root."""
    return (PROFILE / f"{module}.rs").read_text().replace("pub(in super::super)", "pub(super)")


def cache_source(text):
    start = text.index("struct ProfileCache")
    end = text.index("\n}", text.index("impl<T> ProfileCache<T>", start))
    return text[start:end + 2]


class SystemSplit(unittest.TestCase):
    def test_layout(self):
        self.assertFalse(OLD.exists())
        facade = (PROFILE / "mod.rs").read_bytes()
        tests = facade[facade.index(b"#[cfg(test)]\nmod tests {"):]
        current = b"&sha256_hex(profile_inputs::PINS.as_bytes()),"
        self.assertEqual(tests.count(current), 1)
        # Preserve the original test oracle across the change of pin owner.
        original = tests.replace(current, b"&sha256_hex(package_cache::PINS.as_bytes()),", 1)
        self.assertEqual(sha256(original).hexdigest(), INLINE)
        self.assertIn(b'include_str!("../compat_config.lock")', facade)
        self.assertIn("mod system_profile;", (APP / "mod.rs").read_text())
        for module, functions in CONTENTS.items():
            source = (PROFILE / f"{module}.rs").read_text().split("#[cfg(test)]\nmod tests {")[0]
            if module != "mod":
                self.assertIn(f"mod {module};".encode(), facade)
                self.assertNotIn("pub(crate)", source)
            methods = re.findall(r"^\s*(?:pub\([^)]+\) )?(?:const )?fn (\w+)", source, re.M)
            self.assertCountEqual(methods, functions.split(), module)

    def test_compatibility_geometry(self):
        if OLD.exists():
            config = geometry = OLD.read_text()
        else:
            config = profile_source("compatibility")
            geometry = profile_source("staging")
        parse = function(config, "compat_config").replace("compat_config()", "compat_config(COMPAT_CONFIG: &'static str)")
        shape = function(geometry, "geometry")
        pilot(r"""
use std::io;
const BAD:io::ErrorKind=io::ErrorKind::InvalidData;
const SYSTEM_COMPAT:&str="system/etc/compatconfig/";
const ART_COMPAT:&str="apex/com.android.art/etc/compatconfig/";
#[allow(non_snake_case)]
mod compatibility {
    use super::*;
""" + parse + r"""
    pub fn check() {
        let digest = "a1".repeat(32);
        let system = format!("{SYSTEM_COMPAT}s.xml");
        let art = format!("{ART_COMPAT}a.xml");
        let text = format!("{system} {digest}\n{art} {digest}\n");
        let rows = compat_config(text.leak()).unwrap();
        assert_eq!(rows,[(format!("/{system}"),digest.as_str()),(format!("/{art}"),digest.as_str())]);
        for line in [format!("{system} {digest}0"), format!("{system} 0"),
                     format!("{system} {}",digest.to_uppercase()),
                     format!("other/s.xml {digest}"),format!("{ART_COMPAT}x/a.xml {digest}"),
                     format!("{SYSTEM_COMPAT}.xml {digest}")]{
            assert_eq!(compat_config(line.leak()).unwrap_err().kind(),BAD);
        }
    }
}
mod staging {
    use super::*;
""" + shape + r"""
}
fn main(){
    compatibility::check();
    let hex="aB".repeat(120);
    let row=format!("fs /system {hex}\n");
    assert_eq!(staging::geometry(&row,"/system").unwrap(),hex);
    for bad in [String::new(), row.repeat(2), format!("fs /system {hex}0"),
                row.replacen("aB","zB",1),row.replace("/system","/system/else")] {
        assert_eq!(staging::geometry(&bad,"/system").unwrap_err().kind(),BAD);
    }
}
""")
        self.assertTrue((PROFILE / "compatibility.rs").is_file())
        self.assertTrue((PROFILE / "staging.rs").is_file())

    def test_cache_boundaries(self):
        source = OLD.read_text() if OLD.exists() else profile_source("mod")
        pilot(r"""
use std::{io, sync::{Barrier,atomic::{AtomicUsize,Ordering::SeqCst}}};
""" + cache_source(source) + r"""
mod image {
    use super::*;
    pub fn warm(slot:&ProfileCache<u8>,attempts:&AtomicUsize)->io::Result<u8>{
        slot.get(||{attempts.fetch_add(1,SeqCst); Ok(42)}).copied()
    }
}
mod compatibility {
    use super::*;
    pub fn failed(slot:&ProfileCache<u8>)->io::Result<&u8>{
        slot.get(||Err(io::ErrorKind::InvalidData.into()))
    }
}
fn main(){
    let slot = ProfileCache::new();
    let other = ProfileCache::new();
    assert_eq!(compatibility::failed(&slot).unwrap_err().kind(),io::ErrorKind::InvalidData);
    assert_eq!(other.get(|| Ok(17)).unwrap(),&17);
    let gate = Barrier::new(2);
    let attempts = AtomicUsize::new(0);
    std::thread::scope(|scope|{
        for _ in 0..2 {
            scope.spawn(|| {
                gate.wait();
                assert_eq!(image::warm(&slot,&attempts).unwrap(),42);
            });
        }
    });
    assert_eq!(attempts.load(SeqCst),1);
    assert_eq!(slot.get(||panic!("reloaded")).unwrap(),&42);
    assert_eq!(other.get(||panic!("reloaded")).unwrap(),&17);
}
""")
        self.assertTrue((PROFILE / "mod.rs").is_file())

    def test_staging_copy_order(self):
        text = OLD.read_text() if OLD.exists() else profile_source("staging")
        helper = function(text, "clone_verified") if "fn clone_verified(" in text else ""
        stage = function(text, "stage").replace("pub(super) fn", "fn")
        pilot(r"""
use std::{io::{self,Write},collections::BTreeSet,cell::RefCell,path::{Path,PathBuf}};
type File = String;
const BAD:io::ErrorKind = io::ErrorKind::InvalidData;
const ART_COMPAT:&str = "apex/com.android.art/etc/compatconfig/";
const SYSTEM_COMPAT:&str = "system/etc/compatconfig/";
const PRIVAPP:(&str,&str)=("/system/sys","sy");
const STORE:[(&str,&str);1]=[("/system/framework/lib","ab")];
const GRANTS:[(&str,&str);0]=[];
mod platforms {pub mod runtime {pub fn root()->std::path::PathBuf{std::path::PathBuf::new()}}}
mod profile_inputs {
    use super::*;
    pub const SYSTEM:&str="sys";
    pub const PRODUCT:&str="prod";
    pub const PINS:&str="system/app/p.apk cd";
    // The Store and the image moved to the owner of their directories.
    pub fn image(name:&str)->io::Result<File>{private_files::open_directory_nofollow(Path::new(name))}
    pub fn store()->io::Result<File>{private_files::open_directory_nofollow(Path::new("store"))}
    pub fn blob(digest:&str)->String{format!("/{}/{digest}",&digest[..2])}
}
fn system_image()->io::Result<File>{profile_inputs::image(profile_inputs::SYSTEM)}
#[derive(Default)]
struct Trace { steps:Vec<String>, fail:String, manifest:Vec<u8>, guest:String }
thread_local!{static TRACE:RefCell<Trace>=RefCell::default();}
fn log(action:&str)->io::Result<()>{
    TRACE.with_borrow_mut(|t|{
        let e=format!("{}:{action}",t.guest);
        t.steps.push(e.clone());
        if e==t.fail {Err(io::Error::other(e))}else{Ok(())}
    })
}
fn relative(_:&File,path:&str,create:bool)->io::Result<(File,String)>{
    assert!(create);
    TRACE.with_borrow_mut(|t|t.guest=path.to_owned());
    log("relative")?;
    Ok(("parent".into(),path.rsplit('/').next().unwrap().to_owned()))
}
fn source(root:&File,path:&str)->io::Result<File>{
    if path=="/manifest.txt" {return Ok("input".into())}
    if root=="out"{log("open_copy")?}else{log("open_source")?}
    Ok(path.to_owned())
}
fn verify(file:&File,digest:&str)->io::Result<()>{
    assert_eq!(file, &TRACE.with_borrow(|t|t.guest.clone()));
    assert_eq!(digest,match &**file{
        "/system/sys"=>"sy","/system/framework/lib"=>"ab","/system/app/p.apk"=>"cd",
        "/system/etc/compatconfig/s.xml"=>"ef","/apex/com.android.art/etc/compatconfig/a.xml"=>"gh",
        _=>panic!("other guest")
    });
    log("verify")
}
fn geometry(_:&str,anchor:&str)->io::Result<&'static str>{
    Ok(if anchor.starts_with("/system"){"s"}else{"a"})
}
fn compat_config()->io::Result<Vec<(String,&'static str)>>{
    Ok(vec![("/system/etc/compatconfig/s.xml".into(),"ef"),
            ("/apex/com.android.art/etc/compatconfig/a.xml".into(),"gh")])
}
mod fs {pub struct Permissions;
impl Permissions{pub fn from_mode(mode:u32)->u32{mode}}}
trait Ops{
    fn read_to_string(&self,_:&mut String)->io::Result<()>{Ok(())}
    fn set_permissions(&self,mode:u32)->io::Result<()>{assert_eq!(mode,0o644);log("mode")}
}
impl Ops for File{}
struct Manifest;
impl Write for Manifest{
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        TRACE.with_borrow_mut(|t|t.manifest.extend(b));Ok(b.len())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
mod snapshot {
    use super::*;
    pub fn open_session(logs:&Path)->io::Result<File>{private_files::open_directory(&private_files::open_directory_nofollow(logs)?,b"session")}
}
mod private_files{
    pub fn open_directory_nofollow(path:&Path)->io::Result<File>{Ok(path.to_string_lossy().into_owned())}
    use super::*;
    pub fn open_directory(_:&File,_:&[u8])->io::Result<File>{Ok("out".into())}
    pub fn open_for_append(_:&File,_:&[u8],_:bool)->io::Result<Manifest>{Ok(Manifest)}
    pub fn clone_file(_:&File,parent:&File,name:&[u8])->io::Result<()>{
        assert_eq!(parent,"parent");
        TRACE.with_borrow(|t|assert_eq!(t.guest.rsplit('/').next().unwrap().as_bytes(),name));
        log("clone")
    }
    pub fn make_directory(_:&File,_:&[u8])->io::Result<()>{Ok(())}
}
""" + helper + "\n" + stage + r"""
fn main(){
    for defer in [false,true]{
        TRACE.replace(Trace::default());
        let pending=stage(Path::new("tmp"),defer).unwrap();
        let text=TRACE.with_borrow(|t|String::from_utf8(t.manifest.clone()).unwrap());
        assert_eq!(text.contains("file /system/app/p.apk cd 0 0 0644"),!defer);
        assert_eq!(String::from_utf8(pending).unwrap().contains("file /system/app/p.apk cd 0 0 0644"),defer);
        assert!(text.contains("dir /apex/com.android.art/etc 0 2000 0755"));
        assert!(text.contains("file /apex/com.android.art/etc/compatconfig/a.xml gh 1000 1000 0644"));
        let steps=TRACE.with_borrow(|t|t.steps.clone());
        for guest in ["/system/app/p.apk","/system/sys","/system/framework/lib",
                      "/system/etc/compatconfig/s.xml","/apex/com.android.art/etc/compatconfig/a.xml"]{
            let mut expected=vec!["relative"];
            if guest!="/system/app/p.apk"|| !defer{
                expected.extend(["open_source","clone","open_copy","verify"]);
                if guest!="/system/app/p.apk"&&guest!="/system/sys"{expected.push("mode")}
            }
            let actual:Vec<_>=steps.iter().filter_map(|s|s.strip_prefix(&format!("{guest}:"))).collect();
            assert_eq!(actual,expected);
            for action in expected{
                let fail=format!("{guest}:{action}");
                TRACE.replace(Trace{fail:fail.clone(),..Trace::default()});
                assert_eq!(stage(Path::new("tmp"),defer).unwrap_err().to_string(),fail);
                TRACE.with_borrow(|t|{
                    assert_eq!(t.steps.last(),Some(&fail));
                    assert!(!String::from_utf8_lossy(&t.manifest).contains(&format!("file {guest} ")));
                });
            }
        }
    }
}
""")
        self.assertEqual(stage.count("clone_verified("), 2)
