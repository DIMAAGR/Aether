"""Observe inventory work per operation with tiny authenticated-input stand-ins."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot
from .system_split import cache_source, profile_source

APP = ROOT / "src/core/app/activity"


class Apex(unittest.TestCase):
    def test_one_inventory_per_module(self):
        source = (APP / "role_apex.rs").read_text()
        start = source.index("/// Read the active role payloads")
        functions = source[start:source.index("\n#[cfg(test)]\nfn entries(", start)]
        if "fn library_documents(" not in functions:
            # Replay the original pair of scans before the batch adapter exists.
            functions += """
pub(super) fn library_documents(base:&Path)->io::Result<Vec<String>> {
    let mut out=Vec::new();
    for directory in ["/etc/permissions/", "/etc/sysconfig/"] {
        out.extend(documents(base, directory)?);
    }
    Ok(out)
}
"""
        pilot(r"""
use std::{io, path::Path, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
const LOCK: &str = "h\nh\none a x ha x x\ntwo b x hb x x\nthree c x hc x x\n";
const MODULES: [&str;3] = ["one","two","three"];
static READS: AtomicUsize = AtomicUsize::new(0);
static TREES: AtomicUsize = AtomicUsize::new(0);
static XML: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
struct File(String);
mod private_files {
    use super::*;
    pub fn open_directory_nofollow(_: &Path) -> io::Result<File> { Ok(File(String::new())) }
}
mod files {
    use super::*;
    pub fn open_directory(dir:&File, name:&[u8]) -> io::Result<File> {
        if name==b"tree" {
            assert_ne!(dir.0,"c");
            TREES.fetch_add(1,SeqCst);
            return Ok(File(dir.0.clone()));
        }
        Ok(File(std::str::from_utf8(name).unwrap().into()))
    }
}
fn source(dir:&File, path:&str)->io::Result<File> {Ok(File(format!("{}{path}",dir.0)))}
fn verified_inventory(dir:&File, hash:&str) -> io::Result<Vec<u8>> {
    assert_eq!(format!("h{}",dir.0),hash);
    READS.fetch_add(1,SeqCst);
    if MODE.load(SeqCst)==1 && dir.0=="b" {return Err(BAD.into());}
    let paths:&[&str]=match dir.0.as_str(){
        "a"=>&["/etc/sysconfig/a.xml","/etc/permissions/p.xml","/app/a.apk","/app/y.apk"],
        "b"=>&["/etc/permissions/q.xml","/etc/sysconfig/b.xml","/etc/permissions/readme"],
        _=>&["/etc/permissions-extra/u.xml","/etc/ignored/n.xml"]
    };
    Ok(paths.iter().map(|p|format!("file\t{p}\tx\tx\tx\tx\t{p}\n")).collect::<String>().into_bytes())
}
mod system_profile {
    use super::*;
    pub fn verified_xml(tree:&File, path:&str, digest:&str) -> io::Result<String> {
        assert_eq!(path,digest);
        XML.fetch_add(1,SeqCst);
        if MODE.load(SeqCst)==2 && path.ends_with("a.xml") {return Err(BAD.into());}
        Ok(format!("{}{path}",tree.0))
    }
}
mod role {
    use super::*;
""" + functions + r"""
}
fn main(){
    let base=Path::new(".");
    let docs=role::library_documents(base).unwrap().into_iter().collect::<Vec<_>>();
    assert_eq!(docs,["a/etc/permissions/p.xml","b/etc/permissions/q.xml",
                     "a/etc/sysconfig/a.xml","b/etc/sysconfig/b.xml"]);
    let counts=(READS.swap(0,SeqCst),TREES.swap(0,SeqCst),XML.swap(0,SeqCst));
    assert_eq!(role::documents(base,"/etc/permissions/").unwrap().len(),2);
    TREES.store(0,SeqCst);
    let mut apks=Vec::new();
    role::visit_apks(base,|file,digest,guest|{
        assert_eq!(format!("/apex/one{digest}"),guest);
        apks.push(file.0); Ok(())
    }).unwrap();
    assert_eq!(apks,["a/app/a.apk","a/app/y.apk"]);
    let trees=TREES.load(SeqCst);
    for mode in [1,2] {
        MODE.store(mode,SeqCst);
        assert!(matches!(role::library_documents(base),Err(e) if e.kind()==BAD));
    }
    println!("library {counts:?}, APK trees {trees}");
    assert_eq!((counts,trees),((3,2,4),1));
}
""")

    def test_parallel_manifests_and_fresh_jar_presence(self):
        source = profile_source("libraries")
        code = [function(source, name) for name in (
            "resolve_optional_libraries_cached", "resolve_optional_libraries_with_names",
            "shared_java_libraries",
        )]
        for name in ["library_rules", "resolve_staged"]:
            if f"fn {name}(" in source:
                code.append(function(source, name))
        code.append(cache_source(profile_source("mod")))
        pilot(r"""
use std::{io, path::PathBuf, sync::{Barrier,atomic::{AtomicUsize, Ordering::SeqCst}}};
static SCANS: AtomicUsize = AtomicUsize::new(0);
static STORES: AtomicUsize = AtomicUsize::new(0);
static JARS: AtomicUsize = AtomicUsize::new(0);
static XML: AtomicUsize = AtomicUsize::new(0);
fn essentials()->PathBuf{PathBuf::new()}
mod platforms { pub mod runtime {
    pub fn root()->std::path::PathBuf {std::path::PathBuf::new()}
}}
mod android {pub mod package {
    use super::super::*;
    pub struct Manifest(pub bool);
    impl Manifest { pub fn has_requested_java_libraries(&self)->bool {self.0} }
    pub fn provided_libraries_from_file(_: &(), platform:bool)->io::Result<Vec<String>> {
        assert!(platform);
        Ok(vec!["lib".into()])
    }
    pub mod system_config {
        use super::*;
        pub enum Partition { Device }
        pub type AbsentOptionalLibraries = usize;
        pub struct Collector(pub Vec<String>);
        impl Collector {
            pub fn read(&mut self, xml:&str,_:Partition)->io::Result<()> {
                self.0.push(xml.into());
                Ok(())
            }
            pub fn resolve_java_libraries(&self,_:&Manifest,names:&[String],staged:&[&str])->io::Result<usize> {
                assert_eq!(self.0,["permissions","sysconfig"]);
                assert_eq!(names,["lib"]);
                assert_eq!(staged[0],"/system/framework/f.jar");
                Ok(staged.len())
            }
        }
    }
}}
mod private_files {pub fn open_directory_nofollow(_: &std::path::Path)->std::io::Result<()> {Ok(())}}
mod role_apex {
    use super::*;
    pub fn documents(_: &std::path::Path,dir:&str)->io::Result<Vec<String>> {
        XML.fetch_add(1,SeqCst);
        Ok(vec![dir.split('/').nth(2).unwrap().into()])
    }
    pub fn library_documents(_: &std::path::Path)->io::Result<Vec<String>> {
        XML.fetch_add(1,SeqCst);
        Ok(vec!["permissions".into(),"sysconfig".into()])
    }
}
mod profile {
    use super::*;
    const BAD:io::ErrorKind=io::ErrorKind::InvalidData;
    const STORE:[(&str,&str);2]=[("/system/framework/f.jar","1"),("/system/app/a.apk","2")];
    use crate::core::constants::android::apk::FRAMEWORK_RES_APK;
const LEGACY_HTTP:(&str,&str)=("/system/framework/http.jar","3");
    fn packages()->Option<()> {Some(())}
    fn check_library_config(_: &())->io::Result<()> {Ok(())}
    fn has_stored_blob(_: &str)->bool {
        STORES.fetch_add(1,SeqCst);
        JARS.load(SeqCst)!=0
    }
    fn platform_rules(_:bool)->io::Result<android::package::system_config::Collector>{
        Ok(android::package::system_config::Collector(vec![]))
    }
    fn visit_reviewed_manifests(mut visit:impl FnMut(&str,&())->io::Result<()>)->io::Result<()> {
        if SCANS.fetch_add(1,SeqCst)==0 {return Err(BAD.into());}
        std::thread::sleep(std::time::Duration::from_millis(40));
        visit("/system/framework/framework-res.apk",&())
    }
    pub fn explicit()->io::Result<usize>{
        resolve_optional_libraries_with_names(&android::package::Manifest(true),&["lib".into()])
    }
""" + "\n".join(code) + r"""
}
fn main(){
    use android::package::Manifest;
    use profile::resolve_optional_libraries_cached as resolve;
    assert_eq!(resolve(&Manifest(false)).unwrap(),None);
    assert_eq!(SCANS.load(SeqCst),0);
    assert_eq!(resolve(&Manifest(true)).unwrap_err().kind(),io::ErrorKind::InvalidData);
    let ready=Barrier::new(4);
    std::thread::scope(|scope|{
        for _ in 0..4 {
            scope.spawn(||{ready.wait();assert_eq!(resolve(&Manifest(true)).unwrap(),Some(1));});
        }
    });
    JARS.store(1,SeqCst);
    assert_eq!(resolve(&Manifest(true)).unwrap(),Some(2));
    assert_eq!(profile::explicit().unwrap(),2);
    let counts=(SCANS.load(SeqCst),XML.load(SeqCst),STORES.load(SeqCst));
    println!("scans, xml, jar checks {counts:?}");
    assert_eq!(counts,(2,2,6));
}
""")

    def test_both_scans_preserve_order_and_reject_mutation(self):
        source = "\n".join(profile_source(module) for module in ("libraries", "staging", "mod"))
        private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        names = ["visit_reviewed_manifests", "visit_reviewed_packages"]
        names.extend(["visit_pinned_files", "with_verified_apk"])
        methods = "\n".join(function(source, name).removeprefix("pub(super) ") for name in names)
        pilot(r"""
use std::{fs::File, io::{self,Read,Write}, path::{Path,PathBuf}};
const BAD:io::ErrorKind=io::ErrorKind::InvalidData;
const MAX:u64=64;
const GRANTS:[(&str,&str);2]=[("/product.apk","gr"),("/skip.txt","unused")];
const STORE:[(&str,&str);2]=[("/skip.jar","unused"),("/store.apk","st")];
fn packages()->Option<()>{Some(())}
fn system_image()->io::Result<()>{Ok(())}
fn sha256_hex(bytes:&[u8])->String {std::str::from_utf8(bytes).unwrap().to_owned()}
fn verify(mut file:&File,pin:&str)->io::Result<()>{
    let mut text=String::new(); file.read_to_string(&mut text)?;
    if text==pin {Ok(())} else {Err(BAD.into())}
}
fn source(_: &(),name:&str)->io::Result<File>{
    let data=match name {
        "/system.apk"=>"sy", "/product.apk"=>"gr", "/st/st"=>"st", "/apex.apk"=>"ap",
        _=>panic!("unexpected path"),
    };
    std::fs::write(data,data)?;
    File::options().read(true).write(true).open(data)
}
mod platforms {pub mod runtime {pub fn root()->std::path::PathBuf{std::path::PathBuf::new()}}}
mod profile_inputs {
    pub const PRODUCT:&str="android";
    pub fn image(_: &str)->std::io::Result<()>{Ok(())}
    pub fn store()->std::io::Result<()>{Ok(())}
    pub fn blob(digest:&str)->String{format!("/{}/{digest}",&digest[..2])}
    pub const PINS:&str="system.apk sy";
}
mod private_files {
    use super::*;
    pub fn open_directory_nofollow(_: &std::path::Path)->std::io::Result<()>{Ok(())}
""" + function(private, "same_version") + r"""
}
fn clock_millis(_:i64,_:i64)->std::io::Result<i64>{Ok(5)}
mod role_apex {
    use super::*;
    pub fn visit_apks(base: &Path,mut cb:impl FnMut(File,&str,&str)->io::Result<()>)->io::Result<()>{
        assert_eq!(base,Path::new("essentials/android/store"));
        assert!(!Path::new("target").exists());
        File::open(base.join("apex/fixture"))?;
        cb(source(&(),"/apex.apk")?,"ap","/apex.apk")
    }
}
""" + methods + r"""
fn main(){
    std::fs::create_dir_all("essentials/android/store/apex").unwrap();
    File::create("essentials/android/store/apex/fixture").unwrap();
    let mut streams=Vec::new();
    visit_reviewed_manifests(|name,mut f|{
        let mut text=String::new(); f.read_to_string(&mut text)?;
        streams.push((name.to_owned(),text));
        Ok(())
    }).unwrap();
    let mut image=Vec::new();
    visit_reviewed_packages(|name,data,time|{
        assert_eq!(time,5);
        image.push((name.to_owned(),String::from_utf8(data).unwrap()));
        Ok(())
    }).unwrap();
    assert_eq!(streams,image);
    assert_eq!(streams.iter().map(|(name,pin)|(name.as_str(),pin.as_str())).collect::<Vec<_>>(),
               [("/system.apk","sy"),("/product.apk","gr"),("/store.apk","st"),("/apex.apk","ap")]);
    let mut visits=0;
    let status=visit_reviewed_manifests(|_,file|{
        visits+=1; file.set_len(3)?; Ok(())
    });
    assert_eq!(status.unwrap_err().kind(),BAD);
    assert_eq!(visits,1);
}
""")


class RowCost(unittest.TestCase):
    def test_inventory_buffers(self):
        from .allocations import FRESH_COUNTER
        source = (APP / "role_apex.rs").read_text()
        names = function(source, "active_names").replace("pub(super) ", "")
        pilot(FRESH_COUNTER + r'''
use std::fmt::Write;
const MODULES: [&str; 4] = ["one", "two", "three", "four"];
''' + names + function(source, "inventory") + r'''
fn main() {
    FRESH.store(0, Relaxed);
    let (tsv, xml) = inventory();
    let fresh = FRESH.load(Relaxed);
    let mut expected = String::new();
    let mut document = String::from("<?xml version='1.0' encoding='utf-8'?>\n<apex-info-list>");
    for name in ["com.android.art", "one", "two", "three", "four"] {
        let path = format!("/system/apex/{name}.apex");
        writeln!(expected, "{name}\t352090000\t{path}").unwrap();
        write!(document, r#"<apex-info moduleName="{name}" modulePath="{path}" preinstalledModulePath="{path}" versionCode="352090000" versionName="" isFactory="true" isActive="true" provideSharedApexLibs="false" />"#).unwrap();
    }
    document.push_str("</apex-info-list>");
    assert_eq!((tsv, xml), (expected, document));
    assert_eq!(fresh, 2, "only the two output buffers");
}
''')

    def test_fixed_module_fields(self):
        from .allocations import FRESH_COUNTER
        source = (APP / "role_apex.rs").read_text()
        # Both consumers stop parsing before opening the module directory.
        parsers = []
        for consumer, rows in (("visit_files", "rows"), ("stage", "lines")):
            body = function(source, consumer).split("for module in MODULES {")[1]
            prefix = body.split("let dir = files::open_directory")[0]
            fields = 'assert_eq!((record, container, stat), ("r", "c", "s"));' if consumer == "stage" else ""
            parsers.append(f"""
fn {consumer}(text: &str) -> io::Result<()> {{
    let mut {rows} = text.lines();
    let module = "one";
    {prefix}
    {fields}
    assert_eq!((id, hash), ("a", "h"));
    Ok(())
}}
""")
        helpers = "".join(function(source, name) for name in ("row_fields", "module_record")
                          if f"fn {name}" in source)
        pilot(FRESH_COUNTER + """
use std::io;
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
""" + helpers + "\n".join(parsers) + r"""
fn main() {
    let mut counts = [0; 2];
    for (count, parse) in counts.iter_mut().zip([visit_files, stage]) {
        for bad in ["", "one a r h c", "one a r h c s e", "other a r h c s"] {
            assert_eq!(parse(bad).unwrap_err().kind(), BAD);
        }
        FRESH.store(0, Relaxed);
        parse("  one\ta  r h c s \r\n").unwrap();
        *count = FRESH.load(Relaxed);
    }
    println!("module allocations {counts:?}");
    assert_eq!(counts, [0, 0]);
}
""")

    def entries_case(self, case):
        from .allocations import FRESH_COUNTER
        source = (APP / "role_apex.rs").read_text()
        helpers = function(source, "row_fields") if "fn row_fields" in source else ""
        pilot(FRESH_COUNTER + r'''
use std::{io, fmt::Write, collections::BTreeMap, cell::RefCell};
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
const MODULES: [&str; 4] = ["one", "two", "three", "four"];
static CLONES: AtomicUsize = AtomicUsize::new(0);
static CHECKS: AtomicUsize = AtomicUsize::new(0);
struct File(bool);
impl File {
    fn try_clone(&self) -> io::Result<File> {
        CLONES.fetch_add(1, Relaxed);
        Ok(File(self.0))
    }
}
thread_local! {
    static NAMES: RefCell<Vec<(Vec<u8>, bool)>> = const { RefCell::new(Vec::new()) };
}
mod files {
    use super::*;
    pub fn open_directory(parent:&File, name:&[u8]) -> io::Result<File> {
        assert!(parent.0);
        assert_eq!(name,b"sub");
        Ok(File(false))
    }
    pub fn entries(dir:&File) -> io::Result<Vec<(Vec<u8>, bool)>> {
        Ok(if dir.0 { NAMES.take() } else { vec![] })
    }
}
fn pinned(_: &File, path: &str, digest: &str) -> io::Result<()> {
    CHECKS.fetch_add(1, Relaxed);
    if path.starts_with("/f") && digest=="ok" { Ok(()) } else { Err(BAD.into()) }
}
const ROOT: &str = "dir\t/\t0755\t0\t0\tu:object_r:system_file:s0\t-\n";
const FILE: &str = "file\t/f\t0644\t1\t2\tu:object_r:system_file:s0\tok";
''' + helpers + "\n" + function(source, "entries") + function(source, "append_entries") + r'''
fn main() {
    let read = |text:&str| entries(&File(true), "one", "stat", text);
''' + case + "\n}")

    def test_append_entries(self):
        self.entries_case(r'''
    let text = format!("{ROOT}{FILE}");
    let mut manifest = String::with_capacity(256);
    manifest.push_str("base\n");
    NAMES.set(vec![(b"f".to_vec(),false)]);
    FRESH.store(0, Relaxed);
    append_entries(&File(true), "one", "stat", &text, &mut manifest).unwrap();
    let fresh = FRESH.load(Relaxed);
    assert_eq!(manifest, "base\ndir /apex/one 0 0 0755\nfs /apex/one stat\nfile /apex/one/f ok 1 2 0644\nfs /apex/one/f stat\n");
    assert_eq!(fresh, 2, "directory map and child list only");
''')

    def test_borrowed_entries(self):
        self.entries_case(r'''
    let mut counts = [0; 2];
    for (count, n) in counts.iter_mut().zip([1, 64]) {
        let mut text = ROOT.to_owned();
        let mut expected = String::from("dir /apex/one 0 0 0755\nfs /apex/one stat\n");
        let mut names = Vec::new();
        for i in 0..n {
            writeln!(text, "{}", FILE.replace("/f", &format!("/f{i}"))).unwrap();
            writeln!(expected, "file /apex/one/f{i} ok 1 2 0644\nfs /apex/one/f{i} stat").unwrap();
            names.push((format!("f{i}").into_bytes(), false));
        }
        names.reverse();
        NAMES.set(names);
        CHECKS.store(0, Relaxed);
        FRESH.store(0, Relaxed);
        let actual = read(&text).unwrap();
        *count = FRESH.load(Relaxed);
        assert_eq!(CHECKS.load(Relaxed), n);
        assert_eq!(actual, expected);
    }
    for bad in [FILE.replace("\tok", ""), format!("{FILE}\t"), FILE.replace("ok", "bad"),
                FILE.replace("system_file", "other"), FILE.replace("/f", "relative")] {
        NAMES.set(vec![(b"f".to_vec(),false)]);
        assert_eq!(read(&format!("{ROOT}{bad}")).unwrap_err().kind(), BAD);
    }
    println!("entries allocations {counts:?}");
    assert_eq!(counts[0], counts[1]);
''')

    def test_root_descriptor(self):
        self.entries_case(r'''
    let text = format!("{ROOT}{}", ROOT.replace("/", "/sub"));
    NAMES.set(vec![(b"sub".to_vec(),true)]);
    let result = read(&text).unwrap();
    assert!(result.ends_with("fs /apex/one/sub stat\n"));
    let clones = CLONES.load(Relaxed);
    for invalid in [vec![], vec![(b"sub".to_vec(),false)],
                    vec![(b"sub".to_vec(),true),(b"extra".to_vec(),false)]] {
        NAMES.set(invalid);
        assert_eq!(read(&text).unwrap_err().kind(), BAD);
    }
    assert_eq!(clones,0);
''')
