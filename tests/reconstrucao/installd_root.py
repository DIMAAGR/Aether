"""Local /data admission. Real Darwin attributes only in a private temporary tree."""
import sys
import unittest

from .installd import BASE, IDENTITY, STORAGE, part
from .selecao import ROOT, function
from .constant_modules import pilot


LAYOUT = (BASE / "layout.rs").read_text()
PREPARE = ("use crate::core::constants::android::storage as storage_paths;\n"
           + part(LAYOUT, "const USER_DATA:", "pub(super) fn prepared_ce(")
           + part(LAYOUT, "fn identity(", "/// A reopened volume")
           + function(LAYOUT, "prepare"))
STORAGE_ROOT = part(STORAGE, "pub(super) struct Directory", "    pub(super) fn open(")
BOOT = function((BASE / "contexts.rs").read_text(), "prepare_empty")


@unittest.skipUnless(sys.platform == "darwin", "Aether uses Darwin xattrs")
class InstalldRoot(unittest.TestCase):
    def test_real_attribute(self):
        inode = (BASE.parent / "inode.rs").read_text()
        files = (ROOT / "src/platforms/macos/private_files/allocation.rs").read_text()
        pilot(r"""
use std::{fs::{self,File},io::{self,ErrorKind},os::unix::fs::{DirBuilderExt,MetadataExt,PermissionsExt}};
use std::os::fd::AsRawFd;
use std::ffi::CStr;
mod private_files {
    use super::*;
    mod libc {
        pub use std::ffi::c_int;
        unsafe extern "C" {
            pub fn fsetxattr(fd:c_int,key:*const i8,value:*const std::ffi::c_void,
                              size:usize,position:u32,options:c_int)->c_int;
            pub fn fgetxattr(fd:c_int,key:*const i8,value:*mut std::ffi::c_void,
                              size:usize,position:u32,options:c_int)->isize;
        }
    }
    pub fn get(file:&File)->Vec<u8>{
        let mut value=[0u8;256];
        // SAFETY: Darwin fgetxattr writes at most value.len() bytes into a
        // live buffer. Both descriptor and static C string outlive this call.
        let n=unsafe{libc::fgetxattr(file.as_raw_fd(),ATTRIBUTE.as_ptr(),
            value.as_mut_ptr().cast(),value.len(),0,0)};
        assert!(n>=0);value[..n as usize].to_vec()
    }
    pub fn entries(file:&File)->io::Result<Vec<(Vec<u8>,bool)>>{
        use std::os::unix::ffi::OsStringExt;
        assert_eq!(file.metadata()?.ino(),fs::metadata("data")?.ino());
        // APFS can reject malformed UTF-8 before a directory entry exists.
        // Inject that one raw name at the host enumeration boundary.
        fs::read_dir("data")?.map(|e|{
            let raw=e?.file_name().into_vec();
            Ok((if raw==b"invalid" {vec![255]} else {raw},false))
        }).collect()
    }
""" + function(files, "set_attribute") + function(files, "write_attribute") + "\n}\n"
              + "use crate::core::constants::android::storage::INODE_ATTRIBUTE as ATTRIBUTE;\n" + IDENTITY
              + part(inode, "impl Identity {", "    pub(crate) fn decode(")
              + part(inode, "    pub(crate) fn record(", "    pub(crate) fn record_entry(") + r"""
}
mod storage {
use super::*;
""" + STORAGE_ROOT + part(STORAGE, "    pub(super) fn set_identity(", "    pub(super) fn inode(")
            + part(STORAGE, "    pub(super) fn entries(", "    #[cfg(test)]") + r"""
    pub(super) fn create(&self,_:&str,_:&Identity)->io::Result<Self>{self.0.try_clone().map(Self)}
    pub(super) fn walk(&self,_:&str)->io::Result<Self>{self.0.try_clone().map(Self)}
}}
mod layout {use super::*;use storage::Directory;
pub fn prepared_ce(_: &Directory)->io::Result<bool>{Ok(true)}
""" + PREPARE + "\n}\n" + BOOT + r"""
fn main(){
    use std::{ffi::OsStr,os::unix::ffi::OsStrExt,path::Path};
    fs::DirBuilder::new().mode(0o700).create("data").unwrap();
    let dir=File::open("data").unwrap();
    let prior=b"2000 2000 700 u:object_r:shell_data_file:s0";
    private_files::set_attribute(&dir,ATTRIBUTE,prior).unwrap();
    for (name,kind) in [(b"held".as_slice(),ErrorKind::DirectoryNotEmpty),(b"invalid".as_slice(),ErrorKind::InvalidData)]{
        let path=Path::new("data").join(OsStr::from_bytes(name));
        fs::write(&path,b"sentinel").unwrap();
        assert_eq!(prepare_empty(dir.try_clone().unwrap()).unwrap_err().kind(),kind);
        assert_eq!(private_files::get(&dir),prior);
        assert_eq!(layout::prepare(dir.try_clone().unwrap()).err().unwrap().kind(),kind);
        assert_eq!(private_files::get(&dir),prior,"identity after refusal");
        assert_eq!(fs::read(&path).unwrap(),b"sentinel");
        fs::remove_file(path).unwrap();
    }
    fs::set_permissions("data",fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(prepare_empty(dir.try_clone().unwrap()).unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert_eq!(private_files::get(&dir),prior);
    let file=File::create("other").unwrap();
    assert_eq!(prepare_empty(file).unwrap_err().kind(),ErrorKind::PermissionDenied);
    fs::set_permissions("data",fs::Permissions::from_mode(0o700)).unwrap();
    prepare_empty(dir.try_clone().unwrap()).unwrap();
    assert_eq!(private_files::get(&dir),b"1000 1000 771 u:object_r:system_data_root_file:s0");
}
""")
    # Use a counted File double for order and failure injection.
    def test_admission_order(self):
        pilot(IDENTITY + r"""
use std::{io::{self,ErrorKind},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static DUPS:AtomicUsize=AtomicUsize::new(0);
static SCANS:AtomicUsize=AtomicUsize::new(0);
static WRITES:AtomicUsize=AtomicUsize::new(0);
static CREATES:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
struct File;
impl File{
    fn try_clone(&self)->io::Result<Self>{DUPS.fetch_add(1,Relaxed);Ok(Self)}
    fn metadata(&self)->io::Result<Self>{Ok(Self)}
    fn is_dir(&self)->bool{true}
    fn mode(&self)->u32{0o700}
}
mod storage{
use super::*;
""" + STORAGE_ROOT + r"""
    fn set_identity(&self,_:&Identity)->io::Result<()>{
        WRITES.fetch_add(1,Relaxed);Ok(())
    }
    pub(super) fn entries(&self)->io::Result<Vec<()>>{
        let i=SCANS.fetch_add(1,Relaxed);
        match (MODE.load(Relaxed),i){
            (1,0)=>Err(ErrorKind::Interrupted.into()),
            (2,1)=>Ok(vec![()]),
            _=>Ok(vec![]),
        }
    }
    pub(super) fn create(&self,_:&str,_:&Identity)->io::Result<Self>{
        CREATES.fetch_add(1,Relaxed);Ok(Self(File))
    }
    pub(super) fn walk(&self,_:&str)->io::Result<Self>{Ok(Self(File))}
}}
mod layout {use super::*;use storage::Directory;
pub fn prepared_ce(_: &Directory)->io::Result<bool>{Ok(MODE.load(Relaxed)!=3)}
""" + PREPARE.replace("std::fs::File", "File") + "\n}\n" + BOOT + r"""
fn main(){
    for mode in [0,1,2,3]{
        MODE.store(mode,Relaxed);
        let status=prepare_empty(File).err().map(|e|e.kind());
        assert_eq!(status,[None,Some(ErrorKind::Interrupted),Some(ErrorKind::DirectoryNotEmpty),
                            Some(ErrorKind::InvalidData)][mode]);
        assert_eq!(WRITES.swap(0,Relaxed),usize::from(mode!=1));
        assert_eq!(SCANS.swap(0,Relaxed),if mode==1{1}else{2});
        assert_eq!(CREATES.swap(0,Relaxed),if mode==0||mode==3{36}else{0});
        assert_eq!(DUPS.swap(0,Relaxed),0,"extra root descriptor");
    }
    MODE.store(1,Relaxed);
    assert_eq!(layout::prepare(File).err().unwrap().kind(),ErrorKind::Interrupted);
    assert_eq!(WRITES.load(Relaxed),0);
}
""")
