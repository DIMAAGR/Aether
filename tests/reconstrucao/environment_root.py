"""Model the descriptor walk from HOME to the two sibling directories."""
import unittest

from .allocations import FRESH_COUNTER
from .constant_modules import CORE
from .container_source import BASE, container_source
from .private_directory import creation_helpers
from .selecao import function, pilot


class EnvironmentRoot(unittest.TestCase):
    def test_filter_without_diagnostics(self):
        source = (BASE.parent / "environment.rs").read_text().replace(
            "pub fn environments(", "fn environments(")
        methods = "\n".join(function(source, name) for name in (
            "valid_name", "valid", "environments") if f"fn {name}(" in source)
        pilot(FRESH_COUNTER + r'''
use std::{io::{self, ErrorKind}, cell::RefCell};
thread_local! {static ENTRIES: RefCell<Vec<(Vec<u8>,bool)>> = RefCell::new(vec![]);}
fn root(create:bool)->io::Result<((),())> {assert!(!create); Ok(((),()))}
mod files {
    use super::*;
    pub fn entries(_:&())->io::Result<Vec<(Vec<u8>,bool)>> {Ok(ENTRIES.take())}
}
''' + methods + r'''
fn main() {
    for name in ["", "-", "_x", "A", "aB", "a.b", "é", "a b", "a/b", &"x".repeat(65)] {
        assert_eq!(valid(name).unwrap_err().kind(), ErrorKind::InvalidInput);
    }
    for name in ["a", "9", "z_2", "d-1", &"x".repeat(64)] {
        assert_eq!(valid(name).unwrap(),name);
    }
    ENTRIES.set(vec![(b"z_2".to_vec(),true), (b"skip".to_vec(),false),
                     (b"a".to_vec(),true), (vec![0xff],true), (b"A".to_vec(),true)]);
    assert_eq!(environments().unwrap(), ["a","z_2"]);
    ENTRIES.set((0..64).map(|i|(format!(".remove-{i}").into_bytes(),true)).collect());
    let before=FRESH.load(Relaxed);
    assert!(environments().unwrap().is_empty());
    let extra=FRESH.load(Relaxed)-before;
    println!("discarded diagnostics allocations={extra}");
    assert_eq!(extra,0);
}
''')

    def test_managed_parent(self):
        location = container_source("location")
        env = (BASE.parent / "environment.rs").read_text()
        names = ("home", "root", "managed", "managed_pair", "application_directories",
                 "managed_entry")
        methods = "\n".join(function(location, n) for n in names
                            if n != "home" and f"fn {n}(" in location)
        place, = (line for line in env.splitlines() if line.startswith("const PLACE:"))
        pilot(CORE + place + r'''
use crate::core::constants::paths::APPLICATION_SUPPORT;
use std::{io::{self, ErrorKind},path::{Path,PathBuf},cell::{RefCell,Cell}};
struct File(String);
struct Metadata(u32,u32);
impl Metadata {
    fn uid(&self)->u32 {self.0}
    fn mode(&self)->u32 {self.1}
}
thread_local! {
    static LOG: RefCell<Vec<String>> = RefCell::new(Vec::new());
    static FAULT: Cell<&'static str> = Cell::new("");
}
impl File {
    fn metadata(&self)->io::Result<Metadata> {
        let uid = if FAULT.get()=="owner" && self.0=="Applications" {2} else {1};
        let mode = if FAULT.get()=="mode" && self.0=="Environments" {0o722} else {0o700};
        Ok(Metadata(uid,mode))
    }
}
mod private_files {
    use super::*;
    pub fn open_directory_nofollow(path:&Path)->io::Result<File> {
        LOG.with_borrow_mut(|v|v.push(format!("path:{}",path.display())));
        Ok(File(path.file_name().unwrap().to_str().unwrap().into()))
    }
}
mod files {
    use super::*;
    pub fn make_directory(_:&File,n:&[u8])->io::Result<()> {
        LOG.with_borrow_mut(|v|v.push(format!("make:{}",std::str::from_utf8(n).unwrap())));
        Err(ErrorKind::AlreadyExists.into())
    }
    pub fn open_directory(parent:&File,n:&[u8])->io::Result<File> {
        let name=std::str::from_utf8(n).unwrap();
        LOG.with_borrow_mut(|v|v.push(format!("{}/{}",parent.0,name)));
        if FAULT.get()=="missing" && name=="Applications" {return Err(ErrorKind::NotFound.into())}
        Ok(File(name.into()))
    }
''' + creation_helpers() + r'''
}
mod container {
    use super::*;
    pub fn home()->io::Result<PathBuf> {Ok(PathBuf::from("/home"))}
''' + methods + r'''
}
''' + function(env, "child") + "\n" + function(env, "root") + r'''
fn main() {
    for (fault,expected) in [("owner",ErrorKind::PermissionDenied),
                              ("mode",ErrorKind::PermissionDenied),
                              ("missing",ErrorKind::NotFound)] {
        FAULT.set(fault);
        assert_eq!(root(false).err().unwrap().kind(),expected);
        let log=LOG.take();
        assert!(!log.iter().any(|s|s.starts_with("make:")));
        if fault!="mode" {assert!(!log.iter().any(|s|s.ends_with("/Environments")));}
    }
    FAULT.set("");
    let apps=container::root(Path::new("/home"),false).unwrap();
    assert_eq!(apps.0,"Applications");
    assert_eq!(LOG.take().last().unwrap(),"Aether/Applications");
    for create in [false,true] {
        let (dir,path)=root(create).unwrap();
        assert_eq!(dir.0,"Environments");
        assert_eq!(path,Path::new("/home/Library/Application Support/Aether/Environments"));
        let mut log=LOG.take();
        assert_eq!(log.iter().filter(|s|s.starts_with("make:")).count(), if create {5} else {0});
        log.retain(|s|!s.starts_with("make:"));
        assert_eq!(log,["path:/home","home/Library","Library/Application Support",
                        "Application Support/Aether","Aether/Applications","Aether/Environments"]);
    }
}
''')
