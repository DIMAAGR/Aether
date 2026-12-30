"""Focus on the work done before admission and before code recovery."""
import unittest

from .selecao import ROOT, function, pilot

VISUAL = ROOT / "src/core/app/activity/visual"

PERMISSIONS = r"""
use std::{collections::BTreeSet,io::{self,ErrorKind},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static CALLS:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
struct Manifest;
struct ApplicationInfo{uid:i32,target_sdk_version:i32}
#[derive(PartialEq)]struct Requested{name:String}
struct Permissions(u8);
impl Permissions{
    fn definition(&self,_:&str)->u8{if MODE.load(Relaxed)==1 {self.0}else{0}}
    fn check(&self,name:Option<&str>,uid:u32,pid:u32,caller:u32)->io::Result<bool>{
        assert_eq!((uid,pid,caller),(10009,0,10009));
        assert!(name.is_some());
        CHECKS.fetch_add(1,Relaxed);
        Ok(false)
    }
    fn install(&mut self,uid:u32,_:&Manifest,_:Option<()>,fetch:impl FnOnce()->io::Result<Vec<u8>>)->io::Result<()>{
        assert_eq!(uid,10009);assert_eq!(fetch()?.len(),1);Ok(())
    }
    fn registry(self)->io::Result<Self>{Ok(self)}
}
mod system_profile{
    use super::*;
    pub fn platform_splits(low:bool)->io::Result<&'static [u8]>{Ok(if low{&[2]}else{&[1]})}
    pub fn installation_image()->io::Result<Vec<u8>>{Ok(vec![1])}
    pub fn permission_source()->io::Result<Permissions>{Ok(Permissions(2))}
}
fn image_permissions(_:&[u8],_:&Manifest,uid:u32,fetch:impl FnOnce()->io::Result<Vec<u8>>)->io::Result<Permissions>{
    assert_eq!(uid,10009);assert_eq!(fetch()?,[1]);Ok(Permissions(1))
}
mod permission_decl{
    use super::*;
    pub fn requested(_:&Manifest,target:i32,_:Option<()>,fetch:impl FnOnce()->io::Result<Vec<u8>>)->io::Result<Vec<Requested>>{
        CALLS.fetch_add(1,Relaxed);assert_eq!(target,35);
        let rule=fetch()?[0];
        match MODE.load(Relaxed){
            2=>Ok(vec![]),
            3=>Err(ErrorKind::InvalidData.into()),
            4 if rule==2=>Err(ErrorKind::PermissionDenied.into()),
            _=>Ok(vec![Requested{name:rule.to_string()}])
        }
    }
}
fn main(){
    let run=|mode,low|{
        MODE.store(mode,Relaxed);
        permission_equivalence(&Manifest,&ApplicationInfo{uid:10009,target_sdk_version:35},low).map_err(|e|e.kind())
    };
    assert_eq!(run(0,true),Err(ErrorKind::Unsupported));
    assert_eq!(CHECKS.swap(0,Relaxed),4);
    assert_eq!(CALLS.swap(0,Relaxed),2);
    assert_eq!(run(4,true),Err(ErrorKind::PermissionDenied));
    assert_eq!(CALLS.swap(0,Relaxed),2);
    assert_eq!(run(3,false),Err(ErrorKind::InvalidData));
    assert_eq!(CALLS.swap(0,Relaxed),1);
    assert_eq!(run(0,false),Ok(()));
    assert_eq!(run(1,false),Err(ErrorKind::Unsupported));
    assert_eq!(run(2,false),Ok(()));
    assert_eq!(CHECKS.load(Relaxed),4);
    assert_eq!(CALLS.load(Relaxed),3,"normal profile expanded twice");
}
"""

FOLDER = r"""
use std::{io::{self,ErrorKind},path::{Path,PathBuf},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static PATHS:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
mod fs {
    use super::*;
    pub struct Entry(String);
    impl Entry{
        pub fn path(&self)->PathBuf{PATHS.fetch_add(1,Relaxed);self.0.clone().into()}
    }
    pub fn read_dir(_:&Path)->io::Result<impl Iterator<Item=io::Result<Entry>>>{
        let mode=MODE.load(Relaxed);
        let mut names:Vec<_>=match mode {
            0=>vec!["note","z.apk","Base.APK","a.apk"],
            1=>vec!["Base.APK","Base2.apk"],
            2=>vec!["a.apk"],
            3=>vec!["note"],
            4|5=>vec!["a.apk";1000],
            6=>{let mut group=vec!["a.apk";MAX_SPLITS];group.push("Base.APK");group}
            7=>vec!["a.apk";MAX_SPLITS+2],
            _=>unreachable!(),
        }.into_iter().map(|n|Ok(Entry(n.into()))).collect();
        if mode==5 {names.push(Err(ErrorKind::Interrupted.into()));}
        Ok(names.into_iter())
    }
}
fn read_source(file:&Path)->io::Result<Vec<u8>>{
    READS.fetch_add(1,Relaxed);Ok(file.as_os_str().as_encoded_bytes().to_vec())
}
mod package{
    pub struct Outline{pub manifest:Manifest}
    pub struct Manifest{pub split:Option<()>}
    pub fn outline(raw:&[u8],_:&str)->std::io::Result<Outline>{
        Ok(Outline{manifest:Manifest{split:(!raw.starts_with(b"Base")).then_some(())}})
    }
}
fn main()->io::Result<()>{
    assert_eq!(read(Path::new("pilot.rs"))?,(b"pilot.rs".to_vec(),vec![]));
    let run=|mode|{MODE.store(mode,Relaxed);read(Path::new(".")).map_err(|e|e.kind())};
    assert_eq!(run(0),Ok((b"Base.APK".to_vec(),vec![b"a.apk".to_vec(),b"z.apk".to_vec()])));
    for mode in [1,2,3]{assert_eq!(run(mode),Err(ErrorKind::InvalidInput))}
    assert_eq!(run(6).unwrap().1.len(),MAX_SPLITS);
    READS.store(0,Relaxed);
    for mode in [5,4,7]{
        PATHS.store(0,Relaxed);
        assert_eq!(run(mode),Err(if mode==5{ErrorKind::Interrupted}else{ErrorKind::InvalidInput}));
        assert_eq!(READS.load(Relaxed),0);
        assert!(PATHS.load(Relaxed)<=MAX_SPLITS+2,"excess APK paths materialized");
    }
    Ok(())
}
"""


RECOVERY = r"""
use std::{fs,io::{self,ErrorKind},path::{Path,PathBuf},os::unix::{ffi::{OsStrExt,OsStringExt},fs::{symlink,MetadataExt}},
    sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static FORMATS:AtomicUsize=AtomicUsize::new(0);
static BUILT:AtomicUsize=AtomicUsize::new(0);
static REMOVED:AtomicUsize=AtomicUsize::new(0);
static MUTATE:AtomicUsize=AtomicUsize::new(0);
static BUCKET:AtomicUsize=AtomicUsize::new(0);
static UNRELATED:AtomicUsize=AtomicUsize::new(0);
const CURRENT:&str="/data/app/~~A/sample-a";
struct File {raw:fs::File,path:PathBuf}
impl File{
    fn new(path:PathBuf)->io::Result<Self>{
        if !path.symlink_metadata()?.is_dir(){return Err(ErrorKind::PermissionDenied.into())}
        Ok(Self{raw:fs::File::open(&path)?,path})
    }
    fn metadata(&self)->io::Result<fs::Metadata>{self.raw.metadata()}
}
mod private_files {
    use super::*;
    pub struct Entry{pub metadata:fs::Metadata}
    pub fn entry(dir:&File,name:&[u8])->io::Result<Entry>{
        let path=dir.path.join(std::ffi::OsStr::from_bytes(name));
        Ok(Entry{metadata:path.symlink_metadata()?})
    }
    pub fn entries(dir:&File)->io::Result<Vec<(Vec<u8>,bool)>>{
        entries_matching(dir,|_,_|true)
    }
    pub fn entries_matching(dir:&File,select:impl Fn(&[u8],bool)->bool)->io::Result<Vec<(Vec<u8>,bool)>>{
        let mut list=Vec::new();
        for item in fs::read_dir(&dir.path)? {
            let item=item?;
            let name=item.file_name();
            let directory=item.file_type()?.is_dir();
            if select(name.as_bytes(),directory) {
                if name.as_bytes().starts_with(b"unrelated-") || name.as_bytes()==b"~~file" {
                    UNRELATED.fetch_add(1,Relaxed);
                }
                list.push((name.into_vec(),directory));
            }
        }
        // APFS rejects ill-formed names during creation. Exercise the byte
        // classifier at the directory-reader boundary instead.
        if dir.path.ends_with("~~binary") {list.push((vec![255],true));}
        list.sort();
        Ok(list)
    }
    pub fn open_directory(dir:&File,name:&[u8])->io::Result<File>{
        let path=dir.path.join(std::ffi::OsStr::from_bytes(name));
        if name==b"~~A" && BUCKET.fetch_add(1,Relaxed)==1 {
            let leaf=path.join("sample-a");
            let base=leaf.join("base.apk");
            match MUTATE.load(Relaxed){
                1=>{fs::rename(&path,dir.path.join("prev"))?;fs::create_dir_all(&leaf)?;fs::write(base,b"new")?;}
                2=>{fs::rename(&leaf,path.join("prev"))?;fs::create_dir(&leaf)?;fs::write(base,b"new")?;}
                3=>{fs::rename(&base,leaf.join("prev"))?;fs::write(base,b"new")?;}
                4=>return Err(ErrorKind::Interrupted.into()),
                _=>()
            }
        }
        File::new(path)
    }
    pub fn remove_tree(dir:&File,name:&[u8],held:&File)->io::Result<()>{
        let path=dir.path.join(std::ffi::OsStr::from_bytes(name));
        assert!(same_directory(&path.symlink_metadata()?,&held.metadata()?));
        REMOVED.fetch_add(1,Relaxed);fs::remove_dir_all(path)
    }
    CONTRACTS
}
trait Measured {fn measured_concat(&self)->Vec<u8>;}
impl Measured for [&[u8];4] {
    fn measured_concat(&self)->Vec<u8>{BUILT.fetch_add(1,Relaxed);self.concat()}
}
macro_rules! format {($($arg:tt)*)=>{{FORMATS.fetch_add(1,Relaxed);std::format!($($arg)*)}}}
BODY
fn root(name:&str)->io::Result<File>{
    fs::create_dir(name)?;
    let root=File::new(name.into())?;
    fs::create_dir_all(root.path.join("~~B/sample-b"))?;
    fs::write(root.path.join("~~B/sample-b/base.apk"),b"old")?;
    fs::create_dir(root.path.join("~~A"))?;
    REMOVED.store(0,Relaxed);
    BUCKET.store(0,Relaxed);
    Ok(root)
}
"""

COST = r"""
fn main()->io::Result<()>{
    let root=root("scope")?;
    let tree=&root.path;
    fs::create_dir(tree.join("~~A/sample-a"))?;
    fs::write(tree.join("~~A/sample-a/base.apk"),b"active")?;
    fs::create_dir_all(tree.join("~~foreign/sample-sibling"))?;
    fs::create_dir_all(tree.join("~~foreign/sample.other-untouched"))?;
    fs::create_dir(tree.join("~~empty"))?;
    fs::create_dir(tree.join("~~binary"))?;
    for n in 0..64 {fs::create_dir(tree.join(std::format!("unrelated-{n}")))?}
    fs::write(tree.join("~~file"),b"keep")?;
    for n in 0..40 {fs::create_dir(tree.join(std::format!("~~B/sample-{n}")))?}
    leave_only(&root,"/data/app/~~other/sample-missing","sample")?;
    assert_eq!(REMOVED.load(Relaxed),0);
    FORMATS.store(0,Relaxed);BUILT.store(0,Relaxed);
    leave_only(&root,CURRENT,"sample")?;
    assert_eq!(REMOVED.load(Relaxed),2);
    assert_eq!(UNRELATED.load(Relaxed),0,"copied unrelated top-level names");
    assert_eq!(fs::read(tree.join("~~file"))?,b"keep");
    assert!(!tree.join("~~B").exists());
    assert!(!tree.join("~~empty").exists());
    assert!(tree.join("~~binary").exists());
    assert!(tree.join("~~foreign/sample-sibling").exists());
    assert_eq!(fs::read(tree.join("~~A/sample-a/base.apk"))?,b"active");
    assert_eq!(BUILT.load(Relaxed),0,"reconstructed a path per entry");
    assert!(FORMATS.load(Relaxed)<=1,"repeated prefix formatting");
    Ok(())
}
"""

CURRENT = r"""
fn main()->io::Result<()>{
    for case in 0_usize..10 {
        let root=root(&std::format!("case-{case}"))?;
        let leaf=root.path.join("~~A/sample-a");
        let base=leaf.join("base.apk");
        match case {
            0=>fs::write(&leaf,b"ordinary file")?,
            1=>symlink("../~~B/sample-b",&leaf)?,
            2=>fs::create_dir(&leaf)?,
            3=>{fs::create_dir(&leaf)?;symlink("../../~~B/sample-b/base.apk",&base)?;}
            4=>fs::create_dir_all(&base)?,
            _=>{fs::create_dir(&leaf)?;fs::write(&base,b"active")?;}
        }
        MUTATE.store(case.saturating_sub(4),Relaxed);
        let result=leave_only(&root,CURRENT,"sample");
        if case==9 {
            result?;assert_eq!(REMOVED.load(Relaxed),1);
            assert_eq!(fs::read(base)?,b"active");
        }else{
            assert!(result.is_err(),"unconfirmed current tree accepted: {case}");
            if case==8 {assert_eq!(result.unwrap_err().kind(),ErrorKind::Interrupted);}
            assert_eq!(REMOVED.load(Relaxed),0);
            assert_eq!(fs::read(root.path.join("~~B/sample-b/base.apk"))?,b"old");
        }
    }
    let alone=root("alone")?;
    fs::remove_dir_all(alone.path.join("~~B"))?;
    fs::create_dir(alone.path.join("~~A/sample-a"))?;
    leave_only(&alone,CURRENT,"sample")?;
    assert_eq!(BUCKET.load(Relaxed),1);
    Ok(())
}
"""


def recovery(body):
    source = (VISUAL / "update.rs").read_text()
    host = ROOT / "src/platforms/macos/private_files"
    files = (host / "mod.rs").read_text() + (host / "directory.rs").read_text()
    contracts = function(files, "same_directory") + function(files, "same_version")
    methods = source[source.index("fn leave_only("):source.index("/// Who signed")]
    methods = methods.replace(".concat()", ".measured_concat()")
    android = ROOT / "src/core/constants/android"
    apk = (android / "apk.rs").read_text().splitlines()
    storage = (android / "storage.rs").read_text().splitlines()
    base = next(line for line in apk if "const BASE_APK:" in line)
    prefix = next(line for line in storage if "const APP_DIR_PREFIX:" in line)
    methods = f"{base}\nmod storage_paths {{ {prefix} }}\n{methods}"
    pilot(RECOVERY.replace("CONTRACTS", contracts).replace("BODY", methods) + body)


class VisualInputs(unittest.TestCase):
    def test_permission_requests(self):
        source = (VISUAL / "binding_check.rs").read_text()
        pilot(PERMISSIONS + function(source, "permission_differences") + function(source, "permission_equivalence"))

    def test_directory_bound(self):
        source = (VISUAL / "splits.rs").read_text()
        manifest = (ROOT / "src/subsystems/environment/manifest.rs").read_text()
        limit = next(line for line in manifest.splitlines() if "const MAX_SPLITS:" in line)
        pilot(FOLDER + limit + function(source, "refused") + function(source, "read").replace("pub(super) ", ""))

    def test_bucket_cost(self):
        recovery(COST)

    def test_current_directory(self):
        recovery(CURRENT)
