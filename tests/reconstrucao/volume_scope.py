"""AET-251. Exercise real admission, path selection and WAL scope checks."""
import sys
import unittest

from .volume_roots import SOURCE, FIXTURE, constants, extract, run_harness

PRELUDE = r'''
#![allow(dead_code)]
use std::{
    cell::{Cell,RefCell}, collections::BTreeMap, fs::{self, File, Metadata},
    io, os::fd::{AsRawFd, FromRawFd}, os::unix::fs::{MetadataExt,PermissionsExt}, sync::Arc,
};

type Policy = Box<dyn Fn(&str, u16) -> io::Result<u32> + Send>;
type Outcome<T> = Result<T,i64>;
struct Identity { uid:u32, gid:u32, mode:u32, label:String }
const LEVEL:&str = "s0:c9,c256,c512,c768";
impl Identity {
    fn of(f:&File) -> io::Result<Self> {
        let mode = f.metadata()?.mode() & 0o7777;
        Ok(Self {uid:10009,gid:10009,mode,label:format!("u:object_r:app_data_file:{LEVEL}")})
    }
}
struct Status { metadata:Metadata }
struct FileResource { file:Arc<File>, observed_inode:Option<(u64,u64)> }
impl FileResource { fn private_regular(&self) -> bool {true} }
struct Descriptor { name:Vec<u8>, status_flags:u32, resource:FileResource }
#[derive(Default)]
struct Descriptors {
    volume: Option<Volume>, shared: Option<Volume>, opened:BTreeMap<i32,Descriptor>,
}
enum MappingSource { Data {file:Arc<File>,name:Arc<[u8]>,access:u32} }
#[derive(Debug)]
struct Pending(&'static str);
fn host(_:io::Error)->i64 { -5 }
fn package_directory(_: &[u8]) -> bool { panic!("artd not granted") }

// app_index still performs real file metadata, name and size checks.
// Only the independent writer lease and mapping are simulated.
enum IndexFormat { Wal }
type IndexPin = u64;
mod recovery {
    use super::*;
    #[derive(Default)]
    pub struct Index {pub attempts:Cell<u32>}
    impl Index {
        pub fn pin(&mut self,_:(u64,u64),_:(),end:u64,_:IndexFormat)->Arc<IndexPin> {
            Arc::new(end)
        }
    }
}
mod shared {
    use super::*;
    pub struct Access;
    /* SHARED */
}
mod private_files {
    use super::*;
    pub fn open_directory(parent:&File,name:&[u8])->io::Result<File> {
        assert_eq!(name,b"0");
        // SAFETY: live fixture directory, fixed component, Darwin O_DIRECTORY|O_NOFOLLOW.
        let fd=unsafe {openat(parent.as_raw_fd(),c"0".as_ptr(),0x100000|0x100)};
        if fd<0 {return Err(io::Error::last_os_error())}
        // SAFETY: successful openat gives the caller sole ownership.
        Ok(unsafe {File::from_raw_fd(fd)})
    }
}
impl Descriptors {
    fn has_path(&self,_:&[u8])->bool {false}
    fn private_child(&self,_:&[u8])->Option<()> {None}
    fn volume_file(&self,fd:i32,_:bool)->Option<Outcome<&FileResource>> {
        Some(Ok(&self.opened.get(&fd)?.resource))
    }
    fn volume_of(&self,_:&FileResource)->Option<&Volume> {
        self.shared.as_ref().or(self.volume.as_ref())
    }
    /* METHODS */
}
impl Volume {
    fn identity(&self,f:&File)->Outcome<Identity> {Identity::of(f).map_err(host)}
    fn require(&self,label:&str,class:u16,requested:u32)->Outcome<()> {
        let allowed=(self.policy)(label,class).map_err(host)?;
        (allowed & requested == requested).then_some(()).ok_or(EACCES)
    }
    fn permit(&self,id:&Identity,wanted:u32)->Outcome<()> {
        assert_eq!(wanted,1);
        (id.mode==0o700).then_some(()).ok_or(EACCES)
    }
    fn app_writer(&self,_:(u64,u64))->Outcome<()> {
        let state=self.recovery.borrow();
        state.attempts.set(state.attempts.get()+1);
        Ok(())
    }
    fn status(&self,path:&[u8])->Outcome<Status> {
        let (d,name)=self.parent_below(path)?;
        assert_eq!(name,b"db-shm");
        // SAFETY: fixed private test component, O_RDONLY|O_NOFOLLOW, no creation.
        let fd=unsafe {openat(d.file.as_raw_fd(),c"db-shm".as_ptr(),0x100)};
        if fd<0 {return Err(ENOENT)}
        // SAFETY: fd is new and owned after successful openat.
        let f=unsafe {File::from_raw_fd(fd)};
        Ok(Status {metadata:f.metadata().map_err(host)?})
    }
    /* WALK */
}

fn mode(path:&str,bits:u32) {
    fs::set_permissions(path,fs::Permissions::from_mode(bits)).unwrap();
}
fn file(path:&str)->File { File::open(path).unwrap() }
fn key(file:&File)->(u64,u64) {
    let m=file.metadata().unwrap();
    (m.dev(),m.ino())
}
fn fixture() {
    for name in ["ce","de","mount","mount/0"] {
        fs::create_dir(name).unwrap();
        mode(name,0o700);
    }
}
fn allow()->Policy { Box::new(|_,_|Ok(u32::MAX)) }
fn app(table:&mut Descriptors)->io::Result<()> {
    table.attach_app_volume(file("ce"),file("de"),"pkg",Credentials::app(10009,LEVEL),[0;120],allow())
}
fn mount(table:&mut Descriptors)->io::Result<()> {
    table.attach_shared_storage(file("mount"),shared::Access,[0;120],allow())
}

fn wal(table:&mut Descriptors) {
    let file=File::create("ce/db-shm").unwrap();
    mode("ce/db-shm",0o600);
    let resource=FileResource {observed_inode:Some(key(&file)),file:Arc::new(file)};
    let v=table.volume.as_ref().unwrap();
    for path in [b"/data/user/0/pkg2/db-shm".as_slice(),b"/data/user_de/0/other/db-shm",
                 b"/storage/emulated/0/db-shm", b"/data/data/pkg/-shm"] {
        assert!(matches!(v.app_index(path,&resource,false),Err(EACCES)));
    }
    assert_eq!(v.recovery.borrow().attempts.get(),0);
    let path=b"/data/user/0/pkg/db-shm";
    for bytes in [RECOVERY_INDEX_BYTES-1,APP_INDEX_BYTES+1] {
        resource.file.set_len(bytes).unwrap();
        assert!(matches!(v.app_index(path,&resource,false),Err(EACCES)));
    }
    resource.file.set_len(APP_INDEX_BYTES).unwrap();
    assert_eq!(*v.app_index(path,&resource,false).unwrap(),APP_INDEX_BYTES);
    resource.file.set_len(RECOVERY_INDEX_BYTES+1).unwrap();
    assert_eq!(*v.app_index(b"/data/data/pkg/db-shm",&resource,false).unwrap(),RECOVERY_INDEX_BYTES);
    table.volume.as_mut().unwrap().policy=Box::new(|_,_|Ok(!LOCK));
    assert!(matches!(table.volume.as_ref().unwrap().app_index(path,&resource,false),Err(EACCES)));
    table.volume.as_mut().unwrap().policy=allow();
    fs::rename("ce/db-shm","ce/retired").unwrap();
    File::create("ce/db-shm").unwrap();
    assert!(matches!(table.volume.as_ref().unwrap().app_index(path,&resource,false),Err(EACCES)));
    table.opened.insert(7,Descriptor {name:b"/storage/emulated/0/db-shm".to_vec(),status_flags:2,resource});
    assert!(table.data_mapping(7).is_none());
    table.opened.get_mut(&7).unwrap().name=b"/storage/emulated/0/plain".to_vec();
    assert!(table.data_mapping(7).is_some());
    table.opened.remove(&7);
}
'''

PRIVATE = r'''
#[test]
fn private_pins() {
    fixture();
    let mut t=Descriptors::default();
    let before=count();
    assert!(before<128);
    mode("ce",0o755);
    assert!(app(&mut t).is_err());
    assert!(t.volume.is_none());
    assert_eq!(count(),before);
    mode("ce",0o700);
    app(&mut t).unwrap();
    let pins=count()-before;
    assert!(app(&mut t).is_err());
    assert_eq!(count()-before,pins);
    let v=t.volume.as_ref().unwrap();
    let ce=key(&v.root);
    for path in [b"/data/user/0/pkg/a".as_slice(),b"/data/data/pkg/a"] {
        let (d,name)=v.parent_below(path).unwrap();
        assert_eq!(name,b"a");
        assert_eq!(key(&d.file),ce);
    }
    let (d,_)=v.parent_below(b"/data/user_de/0/pkg/a").unwrap();
    assert_ne!(key(&d.file),ce);
    assert_eq!(key(&d.file),key(&file("de")));
    drop(d);
    for path in [b"/data/user/0/pkg/".as_slice(),b"/data/data/pkg2/a",b"/data/user/0/pkg/a\0"] {
        assert!(t.volume_at(path).unwrap().is_none());
    }
    assert!(t.volume_at(b"/data/user/0/pkg/../other").is_err());
    t.volume.as_mut().unwrap().policy=Box::new(|_,_|Ok(!SEARCH));
    assert!(matches!(t.volume.as_ref().unwrap().parent_below(b"/data/data/pkg/a"),Err(EACCES)));
    t.volume.as_mut().unwrap().policy=allow();
    wal(&mut t);
    fs::rename("ce","old").unwrap();
    fs::create_dir("ce").unwrap();
    let (p,_)=t.volume.as_ref().unwrap().parent_below(b"/data/data/pkg/a").unwrap();
    assert_eq!(key(&p.file),ce);
    drop(p);
    drop(t);
    assert_eq!(count(),before);
    eprintln!("private_pins={pins}");
    assert_eq!(pins,2,"one CE and one DE descriptor");
}
'''

SHARED = r'''
#[test]
fn shared_pin() {
    fixture();
    let mut t=Descriptors::default();
    let baseline=count();
    assert!(baseline<128);
    assert!(mount(&mut t).is_err());
    assert_eq!(count(),baseline);
    app(&mut t).unwrap();
    let before=count();
    mode("mount",0o755);
    assert!(mount(&mut t).is_err());
    assert_eq!(count(),before);
    mode("mount",0o700);
    mount(&mut t).unwrap();
    let pins=count()-before;
    assert!(mount(&mut t).is_err());
    assert_eq!(count()-before,pins);
    let shared=t.shared.as_ref().unwrap();
    let lock=shared.locks.as_ref().unwrap();
    let private=&t.volume.as_ref().unwrap().root;
    assert_eq!(key(lock),key(private));
    assert_ne!(lock.as_raw_fd(),private.as_raw_fd());
    assert_ne!(key(lock),key(&shared.root));
    let (d,name)=shared.parent_below(b"/storage/emulated/0/leaf").unwrap();
    assert_eq!(key(&d.file),key(&file("mount/0")));
    assert_eq!(name,b"leaf");
    drop(d);
    wal(&mut t);
    t.volume.take();
    assert_eq!(key(t.shared.as_ref().unwrap().locks.as_ref().unwrap()),key(&file("ce")));
    drop(t);
    assert_eq!(count(),baseline);
    eprintln!("shared_additional_pins={pins}");
    assert_eq!(pins,2,"one mount and one independent private lock descriptor");
}
'''


def harness(case):
    source = SOURCE.read_text()
    shared = SOURCE.with_suffix("").joinpath("shared.rs").read_text()
    recovery = SOURCE.with_suffix("").joinpath("recovery.rs").read_text()
    memory = SOURCE.parents[1].joinpath("memory/mod.rs").read_text()
    definitions = (
        constants(source, "ROOT", "USER_BIND", "DIRECTORY", "SEARCH", "READ", "FILE",
                  "WRITE", "GETATTR", "MAP", "OPEN", "LOCK", "EACCES", "ENOENT")
        + constants(recovery, "APP_INDEX_BYTES")
        + constants(memory, "RECOVERY_INDEX_BYTES")
        + extract(source, "const UID:", "// SELinux classes")
        + extract(source, "pub(super) struct Volume", "impl Volume {").replace("pub(super) ", "")
        + extract(source, "struct Directory", "struct Found")
        + extract(source, "fn scoped<", "fn is_root(")
        + extract(FIXTURE, 'unsafe extern "C"', "mod private_files")
    )
    shared_code = (
        constants(shared, "MOUNT", "USER")
        + extract(shared, "pub(super) fn resolve", "/// The directories above")
        + "impl Descriptors {\n"
        + extract(shared, "    pub(super) fn attach_shared_storage", "\n}\n")
        + "\n}"
    )
    methods = (
        extract(source, "    fn attach_app_volume(", "    #[cfg(test)]")
        + extract(source, "    fn attach_volume(", "    // Called only")
        + extract(source, "    fn volume_at(", "    pub(in crate::subsystems::linux) fn volume_open")
        + extract(source, "    pub(super) fn data_mapping(", "    pub(super) fn volume_sync")
    ).replace("pub(super) ", "")
    walk = (
        extract(source, "    fn enter", "    /// The directory that holds")
        + extract(source, "    fn parent_below", "    fn find(")
        + extract(recovery, "    fn app_index(", "\n}\n")
    )
    return (PRELUDE.replace("/* SHARED */", shared_code)
            .replace("/* METHODS */", methods).replace("/* WALK */", walk)
            + definitions + {"private_pins": PRIVATE, "shared_pin": SHARED}[case])


class VolumeScope(unittest.TestCase):
    def check_case(self, case):
        self.assertEqual(sys.platform, "darwin")
        self.assertEqual(run_harness(case, harness(case)), 0)

    def test_private_pins(self):
        self.check_case("private_pins")

    def test_shared_pin(self):
        self.check_case("shared_pin")
