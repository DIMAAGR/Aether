"""AET-247. One owner for repeated entries to the volume, the image and the preferences."""
import re
import unittest

from .path_open import directory_reader
from .selecao import ROOT, function, pilot
from .constant_modules import pilot as profile_pilot

ACTIVITY = ROOT / "src/core/app/activity"
PROFILE = ACTIVITY / "system_profile"


def product(path):
    return path.read_text().split("#[cfg(test)]\nmod tests")[0]


class PrivateRecords(unittest.TestCase):
    def test_optional_record(self):
        helper = function((ACTIVITY / "mod.rs").read_text(), "read_optional_record")
        for name in ("app_components", "app_documents", "app_languages",
                     "visual/window_size", "visual/installation_identity", "visual/pending"):
            self.assertIn("read_optional_record(", product(ACTIVITY / f"{name}.rs"), name)
        pilot(r"""
use std::io;
type File = u8;
mod private_files {
    use super::*;
    pub fn read_object(dir:&File, name:&[u8], limit:usize)->io::Result<(Vec<u8>,u64)> {
        assert_eq!((name,limit),(&b"fixture"[..],3));
        match *dir {
            0 => Err(io::ErrorKind::NotFound.into()),
            1 => Ok((vec![],1)),
            2 => Ok((vec![0,255,1],2)),
            3 => Err(io::ErrorKind::PermissionDenied.into()),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}
""" + helper + r"""
fn main() {
    let read = |n| read_optional_record(&n,b"fixture",3);
    assert_eq!(read(0).unwrap(),None);
    assert_eq!(read(1).unwrap(),Some(vec![]));
    assert_eq!(read(2).unwrap(),Some(vec![0,255,1]));
    assert_eq!(read(3).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    assert_eq!(read(4).unwrap_err().kind(),io::ErrorKind::InvalidData);
}
""")

    def test_late_writes(self):
        """Every late record finds the volume by name and checks its owner."""
        users = {name: product(ACTIVITY / f"{name}.rs") for name in
                 ("app_components", "app_documents", "app_languages")}
        inline = [name for name, text in users.items()
                  if "binding.checked(" in text or "verify_owner(" in text]
        self.assertEqual(inline, [], "authorization repeated outside the volume")
        for text in users.values():
            self.assertEqual(text.count("lease.revisit(store, owner)"), 1)
        volume = (ACTIVITY / "volume.rs").read_text()
        at = volume.index("    pub(super) fn revisit(")
        method = volume[at:volume.index("\n    }\n", at) + 7]
        components = users["app_components"].replace(re.search(r"^use super::.*$", users["app_components"], re.M).group(), "")
        documents = users["app_documents"].replace(re.search(r"^use super::.*$", users["app_documents"], re.M).group(), "")
        components, documents = (re.sub(r"^use (crate|std).*\n|^//!.*\n", "", t, flags=re.M)
                                 for t in (components, documents))
        profile_pilot(r"""
use crate::core::constants::units::KIB;
use std::{cell::Cell,fs::File,io,path::{Path,PathBuf},sync::{Arc,Mutex}};
#[derive(Clone,Default)] struct World(Arc<Mutex<(Vec<String>,u8,Option<Vec<u8>>)>>);
static WORLD:std::sync::LazyLock<World> =std::sync::LazyLock::new(Default::default);
fn note(s:impl Into<String>){WORLD.0.lock().unwrap().0.push(s.into())}
fn trace()->Vec<String>{std::mem::take(&mut WORLD.0.lock().unwrap().0)}
fn fail(step:u8){WORLD.0.lock().unwrap().1=step}
fn at(step:u8)->io::Result<()>{if WORLD.0.lock().unwrap().1==step{Err(io::ErrorKind::PermissionDenied.into())}else{Ok(())}}
#[derive(Clone,Copy)] struct AdmittedApp;
impl AdmittedApp{fn package(self)->&'static str{"com.a"}}
#[derive(Clone,Copy)] struct Binding(u8);
impl Binding{fn checked(self,path:&Path)->io::Result<File>{
    note(format!("checked {} {}",self.0,path.display()));at(1)?;File::open("/dev/null")}}
fn verify_owner(path:&Path,_:&File,owner:&[u8;16])->io::Result<()>{
    note(format!("owner {} {}",path.display(),owner[0]));at(2)}
mod volume {use super::*;pub(super) struct Lease{pub root:File,pub(super) binding:Binding}
impl Lease{
""" + method.replace("pub(super)", "pub") + r"""
}}
mod private_files {use super::*;
    pub fn read_object(_:&File,_:&[u8],limit:usize)->io::Result<(Vec<u8>,u64)>{
        note(format!("read {limit}"));
        WORLD.0.lock().unwrap().2.clone().map(|b|(b,0)).ok_or(io::ErrorKind::NotFound.into())
    }
    pub fn publish(_:&File,name:&[u8],bytes:&[u8],replace:bool)->io::Result<u64>{
        assert!(replace);note(format!("publish {}",String::from_utf8_lossy(name)));
        WORLD.0.lock().unwrap().2=Some(bytes.to_vec());Ok(0)
    }
}
""" + function((ACTIVITY / "mod.rs").read_text(), "read_optional_record") + r"""
type SaveComponents=Box<dyn Fn(&str)->io::Result<()>+Send>;
struct Documents{kept:Vec<u8>,save:Box<dyn Fn(&[u8])->io::Result<()>+Send>}
impl Documents{fn new(kept:&[u8],save:Box<dyn Fn(&[u8])->io::Result<()>+Send>)->Self{Self{kept:kept.into(),save}}}
mod components {use super::*;
""" + components + "}\nmod documents {use super::*;\n" + documents + r"""}
fn main(){
    let app=AdmittedApp;
    // The writers outlive the borrow of the lease and of the path.
    let (kept,save,docs)={
        let lease=volume::Lease{root:File::open("/dev/null").unwrap(),binding:Binding(7)};
        let store=PathBuf::from("room/volume");
        let (kept,save)=components::prepare(&lease,&store,[9;16],app).unwrap();
        (kept,save,documents::prepare(&lease,&store,[9;16],app).unwrap())
    };
    assert_eq!((kept.as_str(),docs.kept.len()),("",0));
    assert_eq!(trace(),["read 81920","read 262144"],"opening asks for no authorization");
    let entered=["checked 7 room/volume","owner room/volume 9"];
    for _ in 0..2 {
        save("a=1").unwrap();
        assert_eq!(trace(),[entered[0],entered[1],"publish quickcore-components"]);
    }
    assert_eq!(WORLD.0.lock().unwrap().2.as_deref(),Some(&b"com.a\na=1"[..]));
    (docs.save)(b"x").unwrap();
    assert_eq!(trace(),[entered[0],entered[1],"publish quickcore-documents"]);
    // Authorization still comes before the refusal of the size.
    assert_eq!((docs.save)(&vec![0;262144]).unwrap_err().kind(),io::ErrorKind::QuotaExceeded);
    assert_eq!(trace(),entered);
    for step in [1,2]{
        fail(step);
        let large=vec![0;262144];
        let calls:[&dyn Fn()->io::Result<()>;3]=[&||save("b"),&||(docs.save)(b"y"),&||(docs.save)(&large)];
        for call in calls{
            assert_eq!(call().unwrap_err().kind(),io::ErrorKind::PermissionDenied);
            assert_eq!(trace(),entered[..step as usize]);
        }
    }
}""")

    def test_preferences(self):
        """The three preferences enter their directory in one way."""
        text = product(ROOT / "src/core/app/display.rs").replace("pub fn ", "fn ").replace("pub enum", "enum")
        self.assertEqual(text.count("create_dir_all("), 1)
        names = ["read_preference", "read_window_shape", "window_shape", "set_window_shape", "preference_dir",
                 "read_graphics_engine", "write_graphics_engine", "graphics_engine", "set_graphics_engine",
                 "zoom", "set_zoom", "writable_preferences"]
        shape = text[text.index("#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\nenum WindowShape"):
                     text.index("// Keep the existing CLI")]
        paths = ROOT / "src/core/constants/paths.rs"
        pilot(f'mod core {{ pub mod constants {{ #[path="{paths}"] pub mod paths; }} }}' + r"""
use std::io;
mod configuration {
    pub fn preference<T>(bytes:Option<&[u8]>,_:usize,fallback:T,parse:impl FnOnce(&str)->Option<T>)->Result<T,&'static str>{
        match bytes {None=>Ok(fallback),Some(b)=>parse(std::str::from_utf8(b).unwrap()).ok_or("bad")}
    }
}
mod platforms {pub mod private_files {
    use std::{fs,io,os::fd::AsRawFd};
    fn at(dir:&fs::File,name:&[u8])->std::path::PathBuf{
        unsafe extern "C"{fn fcntl(fd:i32,op:i32,...)->i32;}
        let mut b=vec![0u8;1024];assert_eq!(unsafe{fcntl(dir.as_raw_fd(),50,b.as_mut_ptr())},0);
        b.truncate(b.iter().position(|b|*b==0).unwrap());
        std::path::Path::new(std::str::from_utf8(&b).unwrap()).join(std::str::from_utf8(name).unwrap())
    }
    pub fn read_object(dir:&fs::File,name:&[u8],_:usize)->io::Result<(Vec<u8>,u64)>{fs::read(at(dir,name)).map(|b|(b,0))}
    pub fn publish(dir:&fs::File,name:&[u8],bytes:&[u8],replace:bool)->io::Result<u64>{assert!(replace);fs::write(at(dir,name),bytes).map(|()|0)}
}}
#[derive(Clone,Copy,Debug,PartialEq)] enum GraphicsEngine{Legacy,Zephyr}
impl GraphicsEngine{
    fn as_str(self)->&'static str{if self==Self::Legacy{"legacy"}else{"zephyr"}}
    fn parse(s:&str)->Option<Self>{[Self::Legacy,Self::Zephyr].into_iter().find(|e|e.as_str()==s)}
}
""" + "\n".join(re.findall(r"^(?:pub )?const (?:ZOOM_LEVELS|\w+_FILE).*$", text, re.M)) + "\n" + shape
              + "\n".join(function(text, n) for n in names if re.search(rf"^fn {n}\b", text, re.M)) + r"""
fn main(){
    let home=std::env::current_dir().unwrap().join("home");
    unsafe{std::env::set_var("HOME",&home)};
    let all=||(window_shape().unwrap(),graphics_engine().unwrap(),zoom().unwrap());
    assert_eq!(all(),(WindowShape::Wide,GraphicsEngine::Legacy,100));
    assert!(!home.exists(),"reading creates nothing");
    assert_eq!(set_zoom(110).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert!(!home.exists(),"a refused value creates nothing");
    set_window_shape(WindowShape::Tall).unwrap();
    assert_eq!(all(),(WindowShape::Tall,GraphicsEngine::Legacy,100));
    set_graphics_engine(GraphicsEngine::Zephyr).unwrap();
    set_zoom(150).unwrap();
    assert_eq!(all(),(WindowShape::Tall,GraphicsEngine::Zephyr,150));
    let place=home.join("Library/Application Support/Aether");
    for (file,text) in [("window-shape","9:16"),("graphics-engine","zephyr"),("display-zoom","150")]{
        assert_eq!(std::fs::read_to_string(place.join(file)).unwrap(),text);
    }
}""")

    def test_image(self):
        """The reviewed image and the Store have one entry each."""
        text = "\n".join(product(path) for path in sorted(PROFILE.glob("*.rs")))
        text += product(ACTIVITY / "package_cache/recovery.rs")
        self.assertNotIn('"target/m05-aosp-profile"', text)
        self.assertNotIn('store/sha256"))', text)
        self.assertEqual(len(re.findall(r'format!\("/\{\}/\{\w+\}"', text)), 0)
        inputs = ACTIVITY / "profile_inputs.rs"
        self.assertTrue(inputs.is_file())
        cache = product(inputs)
        self.assertNotIn("package_cache::", cache)
        self.assertNotIn("system_profile::", cache)
        for source in ACTIVITY.rglob("*.rs"):
            self.assertNotRegex(product(source), r"\bpackage_cache::(?:image|store|stored_blob|blob|SYSTEM|PRODUCT|PINS)\b")
        self.assertEqual(cache.count(".join(profile_paths::AOSP_PROFILE)"), 1)
        for path, partition in (("package_cache/product.rs", "SYSTEM"),
                                ("binder_domain/managed.rs", "PRODUCT")):
            consumer = product(ACTIVITY / path)
            self.assertNotIn("profile_paths::AOSP_PROFILE", consumer)
            self.assertIn("profile_inputs::image_path(", consumer)
            self.assertIn("profile_inputs::" + partition, consumer)
        names = ["image_path", "image", "store", "blob_parts", "blob"]
        profile_pilot(r"""
use std::{fs::{self,File},io::{self,Read},os::unix::fs::OpenOptionsExt,path::Path};
mod libc {pub const O_DIRECTORY:i32=0x100000;pub const O_NOFOLLOW:i32=0x100;}
mod platforms {pub mod runtime {pub fn root()->&'static std::path::Path{std::path::Path::new(".")}}}
mod private_files {use super::*;
""" + directory_reader() + r"""
}
""" + "\n".join(function(cache, n) for n in names).replace("pub(super) ", "") + r"""
fn main(){
    let digest="ab".repeat(32);
    let alternate = Path::new("/private/root with spaces");
    assert_eq!(image_path(alternate, "product"), alternate.join("essentials/android/aosp-profile/product"));
    let missing=[image("sys"),store()].map(|r|r.unwrap_err().kind());
    assert_eq!(missing,[io::ErrorKind::NotFound;2]);
    for d in ["essentials/android/aosp-profile/sys","essentials/android/store/sha256/ab"]{fs::create_dir_all(d).unwrap();}
    assert_eq!(blob(&digest),format!("/ab/{digest}"));
    let same=|a:&File,path:&str|{use std::os::unix::fs::MetadataExt;
        assert_eq!(a.metadata().unwrap().ino(),fs::metadata(path).unwrap().ino())};
    same(&image("sys").unwrap(),"essentials/android/aosp-profile/sys");
    same(&store().unwrap(),"essentials/android/store/sha256");
    // A link in the place of the directory is still refused.
    std::os::unix::fs::symlink("sys","essentials/android/aosp-profile/prod").unwrap();
    assert!(image("prod").is_err());
}""")

    def test_zoom_levels(self):
        """The language and the completion offer what the product accepts."""
        cli = ROOT / "src/interfaces/cli"
        owners = [str(p) for p in sorted(ROOT.glob("src/**/*.rs"))
                  if re.search(r"const ZOOM_LEVELS\b", p.read_text())]
        self.assertEqual(owners, [str(ROOT / "src/core/app/display.rs")])
        levels = re.search(r"^pub const ZOOM_LEVELS.*$", (ROOT / "src/core/app/display.rs").read_text(), re.M).group()
        check = function((cli / "natural/validation.rs").read_text(), "check_zoom")
        context = (cli / "completion/context.rs").read_text()
        at = context.index('("display", 2) if last == "zoom" => ') + len('("display", 2) if last == "zoom" => ')
        offer = context[at:context.index(".collect(),", at)] + ".collect()"
        pilot("extern crate self as aether;\npub mod display {" + levels + "}\n" + check + r"""
struct Candidate(String);
impl Candidate{fn new(z:String,help:&str)->Self{assert_eq!(help,"Display zoom percent");Self(z)}}
fn matches_prefix(z:&str,current:&str)->bool{z.starts_with(current)}
fn offered(current:&str)->Vec<String>{
    let all:Vec<Candidate> = """ + offer + r""";
    all.into_iter().map(|c|c.0).collect()
}
fn main(){
    assert_eq!(offered(""),["100","125","150","200"]);
    assert_eq!(offered("1"),["100","125","150"]);
    for raw in ["100","125%","150","200%"]{
        assert_eq!(check_zoom(raw).unwrap().to_string(),raw.trim_end_matches('%'));
    }
    for (raw,text) in [
        ("110","unsupported display zoom `110%` (expected 100%, 125%, 150%, or 200%)"),
        ("x","invalid display zoom `x` (expected 100%, 125%, 150%, or 200%)"),
        ("70000","invalid display zoom `70000` (expected 100%, 125%, 150%, or 200%)"),
    ]{assert_eq!(check_zoom(raw).unwrap_err(),text);}
}""")
