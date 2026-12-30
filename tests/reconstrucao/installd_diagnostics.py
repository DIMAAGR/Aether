"""Recoverable installd failures, with synthetic names and an in-memory directory."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT, function
from .constant_modules import CORE


def through_function(source, first, after):
    section = source[source.index(first):source.index(after)]
    return section[:section.rindex("}") + 1] + "\n"


def program():
    base = ROOT / "src/subsystems/android/installd/app_data"
    owner = (base / "mod.rs").read_text()
    paths = (base / "paths.rs").read_text()
    creation = (base / "creation.rs").read_text()
    migration = (base / "migration.rs").read_text()
    inode = (base.parent.parent / "inode.rs").read_text()
    return r"""
#![allow(dead_code,unused_imports)]
""" + CORE + r"""
use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;
use std::{cell::RefCell,ffi::CStr,io};
const ENOSYS: i32 = 38;
const ENOENT: i32 = 2;
const EINVAL: i32 = 22;
#[derive(Debug,PartialEq)] struct Failure;
impl Failure {
    fn argument(_:String)->Self { Self }
    fn service(_:i32,_:impl Into<String>)->Self { Self }
    fn io(_: &io::Error, _:String)->Self { Self }
}
""" + next(line for line in inode.splitlines() if line.startswith("const DELETED:")) + function(
        inode, "is_deleted_name") + r"""
mod app_data {
thread_local! { static FORMATS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
macro_rules! format {
    ($($args:tt)*) => {{
        FORMATS.set(FORMATS.get()+1);
        std::format!($($args)*)
    }};
}
use super::*;
""" + owner[owner.index("pub(super) const STORAGE_DE"):owner.index("pub(super) struct AppData")] + (
        through_function(paths, "pub(in super::super) fn valid_package", "pub(super) fn subdirectories")
        .replace("pub(in super::super)", "pub(super)")) + r"""
thread_local! { static CALLS:RefCell<Vec<String>> = RefCell::new(vec![]); }
fn note(s: &str){ CALLS.with(|log|log.borrow_mut().push(s.to_owned())); }
fn calls()->Vec<String>{CALLS.with(|log|log.take())}
fn denied()->io::Error { io::Error::new(io::ErrorKind::PermissionDenied, "PRIVATE_REASON") }

pub(super) struct Directory(&'static str);
impl Directory {
    fn walk(&self,path:&str)->io::Result<Self>{
        note(path);
        match (self.0,path) {
            ("cleanup","misc_de/7/sdksandbox") => Err(io::ErrorKind::NotFound.into()),
            ("listing",_) => Ok(Self("listing")),
            ("cleanup","misc_ce/7/sdksandbox") => Ok(Self("entries")),
            ("cleanup",_) => Ok(Self("empty")),
            _ => Ok(Self(self.0)),
        }
    }
    fn entries(&self)->io::Result<Vec<(String,bool)>>{
        match self.0 {
            "listing"=>Err(denied()),
            "empty"=>Ok(vec![]),
            "entries"=>Ok(vec![("valid.safe".into(),true),("!file".into(),false),
                ("!PRIVATE_OPEN".into(),true),("!PRIVATE_DELETE".into(),true),
                ("!after".into(),true)]),
            _=>panic!("unexpected enumeration")
        }
    }
    fn open(&self,name:&str)->io::Result<Self>{
        if name=="cache" || name=="code_cache" {return Ok(Self("cache"))}
        note(name);
        if name=="!PRIVATE_OPEN" {return Err(io::Error::new(io::ErrorKind::InvalidData,"PRIVATE_OPEN_ERROR"))}
        Ok(Self(self.0))
    }
    fn inode(&self)->io::Result<u64>{Ok(match self.0 {"cache"=>11,"data"=>12,"user_de/0"=>13,_=>panic!()})}
    fn named_inode(&self,_:&CStr,cache:&Self)->io::Result<u64>{cache.inode()}
    fn noted_inode(&self,_:&CStr)->io::Result<Option<u64>>{ Ok(Some(11)) }
    fn note_inode(&self,_:&CStr,_:u64)->io::Result<()> { panic!() }
}
struct AppData{data:Directory}
impl AppData {
    fn create_data_directory(&self,path:&str,_:u32,_:&CreateArgs)->io::Result<(Directory,[Directory;2])>{
        if self.data.0=="fatal"{return Err(denied())}
        Ok((Directory(match path{"data"=>"data","user_de/0"=>"user_de/0",_=>panic!()}),
            [Directory("cache"),Directory("cache")]))
    }
    fn prepare_profiles(&self,_:&str,_:u32,_:u32)->io::Result<()> {Ok(())}
    fn prepare(&self,parent:&Directory,name:&str,mode:u32,uid:u32,gid:u32)->io::Result<(Directory,bool)>{
        assert_eq!((mode,uid,gid),(0o751,AID_SYSTEM,AID_SYSTEM));
        note(name);
        if parent.0=="fail"{Err(denied())}else{Ok((Directory("ok"),false))}
    }
    fn delete(&self,parent:&Directory,name:&str,_:&Directory)->io::Result<()> {
        note(&format!("delete {name}"));
        if parent.0=="fail" || name=="!PRIVATE_DELETE" {Err(denied())}else{Ok(())}
    }
""" + (through_function(creation, "    pub(in super::super) fn create_app_data", "    fn create_data_directory")
       + through_function(creation, "    fn destroy(", "    pub(super) fn delete(")
       + through_function(migration, "    pub(in super::super) fn cleanup_invalid_package_dirs", "    pub(in super::super) fn fixup_app_data")
       ).replace("pub(in super::super)", "pub(super)") + r"""
}
pub fn sandbox(){
    let mut args=CreateArgs { package:"dev.private".into(), app:FIRST_APP as i32,
        flags:STORAGE_CE|STORAGE_DE|STORAGE_SDK, ..Default::default() };
    let app=|mode|AppData{data:Directory(mode)};
    let good=Created{ce_inode:12,de_inode:13,status:Ok(())};
    assert_eq!(app("fail").create_app_data(&args),good);
    assert_eq!(calls(),["misc_ce/0/sdksandbox","dev.private","misc_de/0/sdksandbox","dev.private"]);
    assert_eq!(app("ok").create_app_data(&args),good);
    assert_eq!(calls().len(),4);
    assert!(app("fatal").create_app_data(&args).status.is_err());
    args.app=1;
    assert_eq!(app("fail").create_app_data(&args),good);
    assert!(calls().is_empty());
    args.flags &= !STORAGE_SDK;
    assert_eq!(app("fail").create_app_data(&args),good);
    assert_eq!(calls(),["misc_ce/0/sdksandbox","dev.private","delete dev.private",
                        "misc_de/0/sdksandbox","dev.private","delete dev.private"]);
    args.package="!bad".into();
    assert!(app("fail").create_app_data(&args).status.is_err());
    assert!(calls().is_empty());
}
pub fn cleanup(){
    let run=|mode,user|AppData{data:Directory(mode)}
        .cleanup_invalid_package_dirs(&None,user,STORAGE_CE|STORAGE_DE);
    assert!(run("cleanup",-1).is_err());
    assert!(calls().is_empty());
    run("cleanup",7).unwrap();
    assert_eq!(calls(),["misc_ce/7/sdksandbox","!PRIVATE_OPEN","!PRIVATE_DELETE",
        "delete !PRIVATE_DELETE","!after","delete !after","misc_de/7/sdksandbox","user/7","user_de/7"]);
    for (flags, paths) in [
        (0,vec![]),
        (STORAGE_CE,vec!["misc_ce/7/sdksandbox","user/7"]),
        (STORAGE_DE,vec!["misc_de/7/sdksandbox","user_de/7"]),
        (STORAGE_CE|STORAGE_DE,vec!["misc_ce/7/sdksandbox","misc_de/7/sdksandbox","user/7","user_de/7"]),
    ] {
        AppData{data:Directory("empty")}.cleanup_invalid_package_dirs(&None,7,flags).unwrap();
        assert_eq!(calls(),paths);
    }
    FORMATS.set(0);
    assert!(run("listing",7).is_err());
    assert_eq!(calls(),["misc_ce/7/sdksandbox"]);
    assert_eq!(FORMATS.get(),1);
}
}
fn main(){
    match std::env::args().nth(1).as_deref(){
        Some("sandbox")=>app_data::sandbox(),
        Some("cleanup")=>app_data::cleanup(),
        _=>panic!(),
    }
}
"""


class InstalldDiagnostics(unittest.TestCase):
    def check(self, expected, broken=False):
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "main.rs").write_text(program())
            subprocess.run(["rustc", "--edition", "2024", "main.rs"], cwd=directory, check=True)
            for mode, lines in expected.items():
                with self.subTest(mode=mode):
                    args = ["./main", mode]
                    if broken:
                        read, write = os.pipe()
                        os.close(read)
                        with os.fdopen(write, "wb") as sink:
                            child = subprocess.run(args, cwd=directory, stderr=sink, stdout=subprocess.PIPE)
                    else:
                        child = subprocess.run(args, cwd=directory, capture_output=True)
                    self.assertEqual(child.returncode, 0, child.stderr)
                    self.assertEqual(child.stdout, b"")
                    if not broken:
                        self.assertEqual(child.stderr, lines)

    def test_sandbox(self):
        self.check({"sandbox": b"level=WARN event=installd.io operation=sdk-sandbox kind=PermissionDenied\n" * 4})

    def test_cleanup(self):
        self.check({"cleanup": b"level=WARN event=installd.io operation=cleanup-invalid kind=InvalidData\n"
                               b"level=WARN event=installd.io operation=cleanup-invalid kind=PermissionDenied\n"})

    def test_broken_pipe(self):
        self.check({"sandbox": None, "cleanup": None}, broken=True)
