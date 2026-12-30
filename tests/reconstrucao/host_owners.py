"""Inert single-process probes, with the actual host adapter bodies and no guest."""
from pathlib import Path
import hashlib
import re
import subprocess
import tempfile
import unittest

from .constant_modules import GUEST_CORE, UNIT_CONTRACT

SRC = Path(__file__).resolve().parents[2] / 'src'
LINUX = SRC / 'subsystems/linux'
DS = LINUX / 'descriptors'
MAC = SRC / 'platforms/macos'
WORKER = SRC / 'core/app/worker'


def read(base, member='mod'):
    old = base.with_suffix('.rs')
    return (old if old.exists() else base / (member + '.rs')).read_text()


def method(text, name):
    found = re.findall(r'^( *)(?:pub\([^)]*\) )?fn ' + name + r'\b(.*?)^\1}', text, re.M | re.S)
    assert len(found) == 1, name
    return 'fn ' + name + found[0][1] + '}\n'


def run(code, main, features=()):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / 'probe.rs'
        path.write_text('#![allow(dead_code, unused_imports)]\n' + code + '\nfn main(){\n' + main + '\n}\n')
        opts = [arg for feature in features for arg in ['--cfg', f'feature="{feature}"']]
        subprocess.run(['rustc','--edition=2024','-C','overflow-checks=yes',*opts,path,'-o','probe'],
                       cwd=folder, check=True)
        subprocess.run(['./probe'], cwd=folder, check=True)


ALLOC = r'''
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static ALLOC: AtomicUsize=AtomicUsize::new(0);
struct Count;
#[global_allocator] static MEMORY: Count = Count;
// SAFETY: forward each allocation and corresponding deallocation unchanged.
// The counter never allocates, and each measurement runs in a fresh process.
unsafe impl std::alloc::GlobalAlloc for Count {
 unsafe fn alloc(&self, l:std::alloc::Layout)->*mut u8 {
    ALLOC.fetch_add(1,Relaxed);
    unsafe {std::alloc::System.alloc(l)}
 }
 unsafe fn dealloc(&self,p:*mut u8,l:std::alloc::Layout){unsafe{std::alloc::System.dealloc(p,l)}}
}
'''


def listing():
    src = read(DS/'volume')
    kind = src[src.index('pub(super) type Listing'):src.index('pub(super) enum Backing')]
    kind = kind.rsplit('#[derive',1)[0]
    directory = (DS/'directory.rs').read_text()
    return GUEST_CORE + ALLOC + r'''
use std::{sync::{Arc,LazyLock,Mutex},collections::BTreeMap,fs::File};
const EBADF:i64=9; const EINVAL:i64=22; const EFAULT:i64=14;
const O_PATH:u32=4;
type Pending=();
static CALLS:AtomicUsize=AtomicUsize::new(0);
static NAMES:Mutex<Option<Vec<(Vec<u8>,bool)>>>=Mutex::new(None);
mod private_files{
 use super::*;
 pub fn entries(_: &File)->Result<Vec<(Vec<u8>,bool)>,()>{
    CALLS.fetch_add(1,Relaxed);
    NAMES.lock().unwrap().clone().ok_or(())
 }
}
fn host(_:())->i64{-5}
fn is_deleted_name(n:&[u8])->bool {n==b"hidden"}
mod volume {
 use super::*;
''' + kind + method(src,'listed').replace('fn listed','pub(super) fn listed') + r'''
}
use volume::Listing;
#[derive(Clone)] enum Backing{Direct(Listing),Shared(Listing),SystemDirectory(Arc<File>)}
struct Resource{file:File,volume:Option<Backing>,system_mode:Option<()>}
impl Resource{
 fn private_regular(&self)->bool{false}
''' + method(src,'volume_listing') + r'''
}
enum Content{File(Resource),Other}
struct Descriptor {name:Vec<u8>,content:Content,status_flags:u32,offset:u64}
struct Private{entries:Vec<Vec<u8>>}
impl Private{fn enumerated(&self,_:&[u8])->bool{false}}
#[derive(Default)] struct Descriptors{
 opened:BTreeMap<i32,Descriptor>, binder_domain:Option<()>,framework_scan:bool,
 image_listing:bool,exports:BTreeMap<Vec<u8>,Resource>,private_directories:BTreeMap<Vec<u8>,Private>
}
impl Descriptors{
 fn add(&mut self,fd:i32,backing:Backing,offset:u64){
  self.opened.insert(fd, Descriptor{name:b"tree".to_vec(),content:Content::File(Resource{
   file:File::open(".").unwrap(),volume:Some(backing),system_mode:None}),status_flags:0,offset});
 }
''' + method(src,'volume_rewind') + r'''
}
mod binder_policy{pub const PERMISSIONS:&[u8]=b"perms";}
static SPACE:Mutex<Space>=Mutex::new(Space);
static FILES:LazyLock<Mutex<Descriptors>>=LazyLock::new(||Mutex::new(Descriptors::default()));
static FAIL:AtomicUsize=AtomicUsize::new(0);
static OUT:Mutex<Vec<u8>>=Mutex::new(Vec::new());
struct Space;
impl Space{fn accessible(&self,_:usize,_:usize,_:bool)->Result<bool,()>{Ok(FAIL.load(Relaxed)!=1)}}
mod copy{
 use super::*;
 pub unsafe fn write(_:usize,v:&[u8])->bool{
  if FAIL.load(Relaxed)==2{return false}
  *OUT.lock().unwrap()=v.to_vec();true
 }
}
mod directory{
 use super::*;
''' + directory[directory.index('pub(super) const SYSTEM_FRAMEWORK'):directory.index('pub(in crate::subsystems::linux) fn getdents')] + 'pub(super) ' + method(directory,'getdents') + r'''
}
fn get(fd:i32,n:usize)->Result<Vec<u8>,i64>{
 OUT.lock().unwrap().clear();
 let len=directory::getdents([fd as u64,0,n as u64,0,0,0]).unwrap();
 if len<0{return Err(len)}
 let bytes=OUT.lock().unwrap().clone();
 assert_eq!(bytes.len() as i64,len);Ok(bytes)
}
fn record(idx:u64,name:&[u8],dir:bool)->Vec<u8>{
 let mut out=idx.to_le_bytes().repeat(2);
 let n=(name.len()+27)&!7;
 out.extend((n as u16).to_le_bytes());out.push(if dir{4}else{8});
 out.extend_from_slice(name);out.resize(n,0);out
}
'''


class HostOwners(unittest.TestCase):
    def test_snapshot_cost(self):
        run(listing(), r'''
let dir=File::open(".").unwrap();
for size in [0,1,256,4096]{
 let slot:Listing=Default::default();let before=CALLS.load(Relaxed);
 *NAMES.lock().unwrap()=None;
 assert!(matches!(volume::listed(&dir,&slot),Err(-5)));
 let mut v=vec![(b"hidden".to_vec(),false)];
 v.extend((0..size).map(|i|(vec![255,(i%254+1) as u8],i%2==0)));
 *NAMES.lock().unwrap()=Some(v);
 let old=volume::listed(&dir,&slot).unwrap();
 let start=ALLOC.load(Relaxed);
 let new=volume::listed(&dir,&slot).unwrap();
 assert_eq!(ALLOC.load(Relaxed)-start,0,"warm snapshot size={size}");
 assert_eq!(CALLS.load(Relaxed)-before,2);
 assert_eq!((&old).into_iter().count(),size);
 assert!((&new).into_iter().all(|x|x.0[0]==255));
 assert!((&new).into_iter().zip(&old).all(|(a,b)|std::ptr::eq(a,b)));
}
''')

    def test_snapshot_records(self):
        run(listing(), r'''
let names=vec![(vec![255],false),(vec![5;5],true),(vec![9;255],false)];
*NAMES.lock().unwrap()=Some(names.clone());
let mut all=vec![record(1,b".",true),record(2,b"..",true)];
all.extend(names.iter().enumerate().map(|(i,(n,d))|record(i as u64+3,n,*d)));
let slot:Listing=Default::default();
assert_eq!(get(5,24),Err(-9));
for start in 0..=all.len(){
 for n in [0,23,24,47,48,55,56,72,104,279,280,384,4096]{
  FILES.lock().unwrap().add(5,Backing::Direct(slot.clone()),start as u64);
  let mut want=Vec::new();
  for b in &all[start..]{if want.len()+b.len()>n{break} want.extend_from_slice(b)}
  if want.is_empty() && start<all.len(){assert_eq!(get(5,n),Err(-22))}
  else{
   if !want.is_empty(){for failure in [1,2]{FAIL.store(failure,Relaxed);assert_eq!(get(5,n),Err(-14))}}
   FAIL.store(0,Relaxed);assert_eq!(get(5,n).unwrap(),want);
  }
  want.extend(get(5,4096).unwrap());assert_eq!(want,all[start..].concat());
  assert!(get(5,24).unwrap().is_empty());
 }
}
FILES.lock().unwrap().add(5,Backing::SystemDirectory(Arc::new(File::open(".").unwrap())),0);
assert_eq!(get(5,24),Err(-13));
FILES.lock().unwrap().opened.get_mut(&5).unwrap().status_flags=O_PATH;
assert_eq!(get(5,24),Err(-9));
FILES.lock().unwrap().opened.get_mut(&5).unwrap().content=Content::Other;
FILES.lock().unwrap().opened.get_mut(&5).unwrap().status_flags=0;
assert_eq!(get(5,24),Err(-20));
assert_eq!(CALLS.load(Relaxed),1);
''')
        self.assertIn('struct Listed(', read(DS/'volume'))

    def test_snapshot_alias(self):
        run(listing(), r'''
let slot:Listing=Default::default();
*NAMES.lock().unwrap()=Some(vec![(vec![1],false),(vec![2],true)]);
FILES.lock().unwrap().add(5,Backing::Shared(slot.clone()),0);
let dots=get(5,48).unwrap();
let old=volume::listed(&File::open(".").unwrap(),&slot).unwrap();
{let mut files=FILES.lock().unwrap();let off=files.opened[&5].offset;
 files.add(6,Backing::Shared(slot.clone()),off);
 files.add(7,Backing::Shared(Default::default()),0);}
*NAMES.lock().unwrap()=Some(vec![(vec![3],true),(vec![4],false)]);
assert_eq!(get(5,24).unwrap(),record(3,&[1],false));
assert_eq!(get(6,24).unwrap(),record(3,&[1],false));
assert_eq!(get(5,24).unwrap(),record(4,&[2],true));
assert_eq!(get(7,72).unwrap(),[dots.clone(),record(3,&[3],true)].concat());
assert_eq!(FILES.lock().unwrap().volume_rewind(5),Some(0));
assert_eq!(get(6,24).unwrap(),record(4,&[4],false));
assert_eq!(get(5,48).unwrap(),dots);
assert_eq!(CALLS.load(Relaxed),3);
*NAMES.lock().unwrap()=Some(vec![(vec![9],true)]);
FILES.lock().unwrap().add(5,Backing::Direct(Default::default()),0);
assert_eq!(get(5,72).unwrap(),[dots,record(3,&[9],true)].concat());
assert_eq!((&old).into_iter().next().unwrap().0,[1]);
assert_eq!(CALLS.load(Relaxed),4);
''')
        self.assertIn('struct Listed(', read(DS/'volume'))


    def owners(self, base, table, frozen):
        # Keep digest failures before the obsolete-path check. Without a
        # frozen block, a stale path must still fail before opening any file.
        root = read(base) if frozen else None
        if root is not None:
            parent = root.encode()
            for marker, count, sha in frozen:
                offset = parent.index(('#[cfg(test)]\nmod ' + marker + ' {').encode())
                self.assertEqual(hashlib.sha256(parent[offset:offset+count]).hexdigest(), sha)
        self.assertFalse(base.with_suffix('.rs').exists(), base)
        if root is None:
            root = read(base)
        contents = {name: root if name == 'mod' else read(base, name) for name in table}
        for name, methods in table.items():
            if name != 'mod':
                self.assertEqual(root.count('mod ' + name + ';'), 1)
            for method_name in methods.split():
                found = [file for file,text in contents.items()
                         if re.search(r'\bfn ' + method_name + r'\b',text)]
                self.assertEqual(found,[name],method_name)

    def test_volume_owners(self):
        self.owners(DS/'volume', {
            'mod':'listed volume_rewind attach_app_volume',
            'opening':'volume_open parent_below open_found volume_access',
            'mutation':'volume_rename volume_set_times volume_remove',
            'publication':'publish apk_snapshot apk_child_status label_apk_stage',
        }, [('apk_tree_tests',2395,'62bf4c8099d0ed4e474221534d1a5427a9f7547916b4f4959142d22892c400e4')])

    def test_grant_owners(self):
        self.owners(DS/'private_directory', {
            'mod':'owned_cache_dir accepts',
            'opening':'place_directory private_open open_private_file',
            'mappings':'private_rename private_write sync_private_file',
        }, [('module_state_tests',127680,'373e1cb9856a8d8666d06deb83a77330f22ce5d5e2bf90a9e59c8fe1a594ae33')])

    def test_syscall_owners(self):
        self.owners(LINUX/'file_syscalls', {
            'mod':'openat faccessat with_path', 'metadata':'fstat statx_record explicit_times',
            'io':'private_write read_whole decode_lock',
        }, [('timestamp_tests',892,'8123f04484d912ef38cc06abfa251d033f9025b86038481774b3c6ddec5cd82f')])

    def test_worker_owners(self):
        src=read(WORKER,'admission')
        start=src.index('    let adapt_tls = profile')
        self.assertEqual(hashlib.sha256(src[start:].encode()[:6945]).hexdigest(),
                         '9488cc587d4c9c0de153e53131d056a83d2df3448e2752f5163947ec1db9bd08')
        self.owners(WORKER,{'mod':'probe bootstrap_worker launch_worker launch_worker_with_trace',
                            'admission':'probe_impl','entry':'enter'},[])

    def test_process_owners(self):
        self.owners(MAC/'process',{'mod':'entropy signal_exit',
                        'limits':'limit_memory ensure_descriptor_capacity',
                        'watch':'watch_child wait_for_exit terminate_observed'},[
            ('reconstrucao_relogio',853,'bb9ffd63186ab56abfa0cbe249d864399a4858f1a7ff392a2573e10a7ff31dd3'),
            ('tests',8066,'4ec1c680f11e12f2fd570f0ae023681dc57725ffd5b256840791253c44c9fbc0')])

    def test_file_owners(self):
        self.owners(MAC/'private_files', {'mod':'same_version publish read_object',
                        'directory':'entry open_directory remove_tree',
                        'allocation':'space allocate_empty readonly_clone'},[
            ('tests',1103,'a12bd9137d83c581be36a77ef14fc8eb9583439d51e5275deb287e78c00cc9ea')])


    def test_read_offset(self):
        code = method(read(LINUX/'file_syscalls','io'),'read_whole')
        run(r'''
use std::sync::Mutex;
struct Files;
static FILES:Mutex<Files>=Mutex::new(Files);
static LOG:Mutex<Vec<[u64;6]>>=Mutex::new(vec![]);
type Pending=();
const READ_PART:u64=1024*1024;
impl Files{fn is_file(&self,fd:i32)->bool{fd!=4}}
fn read(a:[u64;6],_:bool)->Result<i64,Pending>{
 LOG.lock().unwrap().push(a);
 match (a[0],a[1]){
  (1,_)=>Ok(-14), (2,0)=>Ok(1),(3,READ_PART)=>Ok(-22),(5,READ_PART)=>Err(()),
  _=>Ok(a[2] as i64)
 }
}
''' + code, r'''
let r=|fd,off,pos|read_whole([fd,0,READ_PART+1,off,0,0],pos);
assert_eq!(r(1,0,false),Ok(-14));
assert_eq!(r(2,0,false),Ok(1));
assert_eq!(r(3,0,false),Ok(READ_PART as i64));
assert_eq!(r(4,0,false),Ok(READ_PART as i64));
assert_eq!(r(5,0,false),Err(()));
assert_eq!(r(6,123,true),Ok(READ_PART as i64+1));
assert_eq!(LOG.lock().unwrap().last().unwrap()[3],READ_PART+123);
assert_eq!(r(6,u64::MAX,false),Ok(READ_PART as i64+1));
assert_eq!(&LOG.lock().unwrap().last().unwrap()[..3],&[6,READ_PART,1]);
''')

    def test_write_lookups(self):
        code=method(read(LINUX/'file_syscalls','io'),'private_write')
        run("mod core {" + UNIT_CONTRACT + "}" + r'''
use std::sync::{Mutex,atomic::{AtomicUsize,Ordering::Relaxed}};
#[derive(Debug,PartialEq)] struct Pending(&'static str);
const EBADF:i64=9;const EFAULT:i64=14;
struct Files;struct Space;
static FILES:Mutex<Files>=Mutex::new(Files);
static SPACE:Mutex<Space>=Mutex::new(Space);
static GET:AtomicUsize=AtomicUsize::new(0);
static CHECK:AtomicUsize=AtomicUsize::new(0);
static COPY:AtomicUsize=AtomicUsize::new(0);
static HEAD:AtomicUsize=AtomicUsize::new(0);
struct File(i32);
impl File{
 fn private_regular(&self)->bool{self.0>1}
 fn in_volume(&self)->bool{CHECK.fetch_add(1,Relaxed); self.0==3}
}
impl Files{
 fn writable_document(&self,fd:i32)->Option<()>{(fd==1).then_some(())}
 fn resource(&self,fd:i32)->Option<File>{GET.fetch_add(1,Relaxed);(fd!=0).then_some(File(fd))}
 fn volume_write(&self,_:i32,b:&[u8],_:Option<u64>)->Option<i64>{Some(b.len() as i64)}
 fn private_write(&mut self,_:i32,b:&[u8])->i64{b.len() as i64}
 fn written_search_header(&self,_:i32)->Option<()>{Some(())}
}
impl Space{
 fn accessible(&self,addr:usize,_:usize,_:bool)->Result<bool,Pending>{Ok(addr!=0)}
 fn materialize_header(&mut self,_:())->Result<(),Pending>{HEAD.fetch_add(1,Relaxed);Ok(())}
}
mod copy{pub fn read(a:usize,_:&mut[u8])->bool{super::COPY.fetch_add(1,super::Relaxed);a!=1}}
fn write_document(_: &(),b:&[u8],_:Option<u64>)->Result<i64,Pending>{Ok(b.len() as i64)}
''' + code,r'''
let max=1<<20;
assert_eq!(private_write(0,2,1,None),Ok(-9));
assert_eq!(private_write(2,2,1,Some(u64::MAX)),Err(Pending("pwrite64 fora do volume de dados")));
assert_eq!(private_write(2,2,max+1,None),Ok(-27));
assert_eq!(private_write(3,2,1,Some(u64::MAX)),Ok(-22));
assert_eq!(private_write(3,0,1,None),Ok(-14));
assert_eq!(private_write(2,0,0,None),Ok(0));
assert_eq!(COPY.load(Relaxed),0);
assert_eq!(HEAD.load(Relaxed),0);
assert_eq!(private_write(2,1,1,None),Ok(-14));
GET.store(0,Relaxed);
assert_eq!(private_write(1,2,1,Some(u64::MAX)),Ok(-22));
assert_eq!(private_write(1,2,max+2,None),Ok(max as i64));
assert_eq!(HEAD.load(Relaxed),0);
assert_eq!(GET.load(Relaxed),0);
CHECK.store(0,Relaxed);
assert_eq!(private_write(3,2,max+1,Some(5)),Ok(max as i64));
assert_eq!(CHECK.load(Relaxed),1);
assert_eq!(HEAD.load(Relaxed),1);
''')

    def test_env_bytes(self):
        source=read(MAC/'process','limits')
        start=source.index('    let mut variables =')
        code=source[start:source.index('    let pointers =',start)]
        run(ALLOC + r'''
use std::{io,ffi::{CString,OsStr},os::unix::ffi::OsStrExt,process::Command};
fn serialize(command:&Command)->io::Result<Vec<CString>>{
''' + code + 'Ok(variables)}',r'''
let mut cmd=Command::new("inert");
let long=vec![255;4096];
cmd.env_clear().env("A",OsStr::from_bytes(&long)).env_remove("B").env("C","");
let before=ALLOC.load(Relaxed);let args=serialize(&cmd).unwrap();
let alloc=ALLOC.load(Relaxed)-before;
assert_eq!(args.len(),2);
assert_eq!(args[0].to_bytes(),[&b"A="[..],&long].concat());
assert_eq!(args[1].to_bytes_with_nul(),b"C=\0");
cmd.env("D","a\0z");
assert_eq!(serialize(&cmd).unwrap_err().kind(),io::ErrorKind::InvalidInput);
assert!(alloc<=3,"{alloc} allocations for two strings plus their vector");
''')

    def test_entry_component(self):
        source = read(MAC/'private_files','directory')
        code=source[source.index("pub(crate) struct Entry {"):source.index("/// Compare the exact spelling")]
        run(ALLOC + r'''
use std::{ffi::{CString,CStr},io,fs::File};
static PATH:AtomicUsize=AtomicUsize::new(0);
fn path_of(_: &File)->io::Result<Vec<u8>>{
 PATH.fetch_add(1,Relaxed);
 let mut out=Vec::with_capacity(100);out.push(b'.');Ok(out)
}
fn stored_name_matches(_: &CStr,name:&[u8])->io::Result<bool>{Ok(name!=b"alias")}
''' + method(source,'validate_component')+method(source,'component')+code,r'''
let dir=File::open(".").unwrap();
for name in [&b""[..],b".",b"..",b"a/b",b"a\0b"]{
 assert_eq!(entry(&dir,name).err().unwrap().kind(),io::ErrorKind::InvalidInput);
}
assert_eq!(PATH.load(Relaxed),0);
std::fs::write("alias",[]).unwrap();
assert_eq!(entry(&dir,b"alias").err().unwrap().kind(),io::ErrorKind::AlreadyExists);
std::os::unix::fs::symlink("missing","ok").unwrap();
let before=ALLOC.load(Relaxed);
let mut path=path_of(&dir).unwrap();path.extend_from_slice(b"/ok");
let meta=std::fs::symlink_metadata("./ok").unwrap();
let full=CString::new(path).unwrap();
let needed=ALLOC.load(Relaxed)-before;
assert!(meta.is_symlink());assert_eq!(full.as_bytes(),b"./ok");
let before=ALLOC.load(Relaxed);let object=entry(&dir,b"ok").unwrap();
let count=ALLOC.load(Relaxed)-before;
assert_eq!(object.path.as_bytes(),b"./ok");assert!(object.metadata.is_symlink());
assert_eq!(count,needed);
''')


    def test_rename_cost(self):
        src = read(DS/'private_directory','mappings')
        rename = method(src,'private_rename').replace('super::super::','super::')
        run(r'''
use std::{collections::{BTreeMap,BTreeSet},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static PROBES:AtomicUsize=AtomicUsize::new(0);
static RECORD:AtomicUsize=AtomicUsize::new(0);
static MODE:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
mod linux{
 #[derive(Debug,PartialEq)] pub struct Pending(pub &'static str);
 pub mod inotify{pub const MOVED_FROM:u32=1;pub const MOVED_TO:u32=2;}
}
mod exports{pub fn absolute(s:&[u8])->bool{s.starts_with(b"/")}}
mod platforms{pub mod private_files{
 use super::super::*;
 pub fn rename(_:&(),_:&[u8],_:&(),_:&[u8],replace:bool)->Result<(),i64>{
  CALLS.fetch_add(1,Relaxed);assert_eq!(replace,MODE.load(Relaxed)&1!=0);
  if MODE.load(Relaxed)&2!=0{Err(-5)}else{Ok(())}
 }
}}
struct Resource{file:(),observed_inode:u64}
enum Content{File(Resource)}
struct Descriptor{name:Vec<u8>,content:Content}
#[derive(Default)]struct Directory{allowed:Option<()>,entries:BTreeSet<Vec<u8>>}
#[derive(Default)]struct Exports(BTreeMap<Vec<u8>,Resource>);
impl Exports{fn contains_key(&self,k:&[u8])->bool{PROBES.fetch_add(1,Relaxed);self.0.contains_key(k)}}
impl std::ops::Deref for Exports{type Target=BTreeMap<Vec<u8>,Resource>;fn deref(&self)->&Self::Target{&self.0}}
impl std::ops::DerefMut for Exports{fn deref_mut(&mut self)->&mut Self::Target{&mut self.0}}
struct Records;
impl Records{fn change_name(&mut self,_:&[u8],_:Option<&[u8]>)->Result<(),()>{Err(())}}
#[derive(Default)] struct Table{
 exports:Exports,opened:BTreeMap<usize,Descriptor>,private_directories:BTreeMap<Vec<u8>,Directory>,
 integrity:Option<Records>,move_cookie:u32,log:Vec<(u32,u32)>
}
mod mappings{
 use super::*;
 fn errno(e:i64)->i64{e}
 impl Table {
 fn private_child<'a>(&self,s:&'a[u8])->Option<(&'a[u8],&'a[u8])>{
   (s.len()>3).then(||(&s[..2],&s[3..]))
 }
 fn record_path(&self,n:&[u8])->bool{
  RECORD.fetch_add(1,Relaxed);self.integrity.is_some()||n.ends_with(b"record")
 }
 fn notify_parent(&mut self,_:&[u8],evt:u32,cookie:u32){self.log.push((evt,cookie))}
 pub(super) ''' + rename + r'''
 }
}
fn setup(n:usize,exists:bool,mode:usize)->Table{
 let mut t=Table::default();t.move_cookie=u32::MAX;
 for p in [b"/a",b"/b"]{t.private_directories.insert(p.to_vec(),Directory::default());}
 let to=t.private_directories.get_mut(b"/b".as_slice()).unwrap();
 for i in 0..n{to.entries.insert(i.to_le_bytes().to_vec());}
 for p in [b"/a".as_slice(),b"/b",b"/a/x",b"/b/y"]{
  if p!=b"/b/y"||exists{t.exports.insert(p.to_vec(),Resource{file:(),observed_inode:1});}
 }
 for i in [1,2]{t.opened.insert(i,Descriptor{name:b"/a/x".to_vec(),content:Content::File(Resource{file:(),observed_inode:i as u64})});}
 MODE.store(mode,Relaxed);PROBES.store(0,Relaxed);RECORD.store(0,Relaxed);CALLS.store(0,Relaxed);t
}
''',r'''
let (a,b)=(b"/a/x",b"/b/y");
let mut t=setup(1024,false,0);
assert_eq!(t.private_rename(b"/a/z",b,true),Ok(-2));
assert_eq!(t.private_rename(a,b,true),Ok(-28));
assert_eq!(t.private_rename(a,b"/a/record",true),Ok(-13));
assert_eq!(CALLS.load(Relaxed),0);
let mut t=setup(1024,true,1);
assert_eq!(t.private_rename(a,b,false),Ok(-17));
t.private_directories.get_mut(b"/b".as_slice()).unwrap().allowed=Some(());
assert_eq!(t.private_rename(a,b,true),Ok(-13));
assert_eq!(t.private_rename(a,a,true),Ok(0));
assert_eq!(CALLS.load(Relaxed),1);
assert!(t.log.is_empty());
let mut t=setup(1,false,2);
assert_eq!(t.private_rename(a,b,true),Ok(-5));
assert!(t.log.is_empty());
let mut t=setup(1,false,0);t.integrity=Some(Records);
assert!(t.private_rename(a,b,true).is_err());
assert!(t.log.is_empty());
for (n,replace,exists) in [(1023,false,false),(1023,true,false),(1024,true,true)]{
 let mut t=setup(n,exists,exists as usize);
 assert_eq!(t.private_rename(a,b,replace),Ok(0));
 assert_eq!(t.opened[&1].name,b);assert_eq!(t.opened[&2].name,a);
 assert_eq!(t.log,[(1,1),(2,1)]);
 assert_eq!(CALLS.load(Relaxed),1);
 assert_eq!(PROBES.load(Relaxed),2);
 assert_eq!(RECORD.load(Relaxed),2);
}
''')


    def test_worker_pages(self):
        src = read(WORKER)
        if (WORKER/'entry.rs').exists():
            for leaf in ('entry','admission'):
                src=src.replace('mod '+leaf+';', 'mod '+leaf+' {\n'+read(WORKER,leaf)+'\n}')
        # Entry points below call only inert stand-ins. All "addresses" are integers.
        code=r'''
use std::{io,sync::{Mutex,atomic::{AtomicUsize,Ordering::Relaxed}}};
static NAMES:AtomicUsize=AtomicUsize::new(0);
static BASE:AtomicUsize=AtomicUsize::new(0);
static STACK:AtomicUsize=AtomicUsize::new(0);
static RANGE:AtomicUsize=AtomicUsize::new(0);
static OFFSET:AtomicUsize=AtomicUsize::new(0);
static TRACE:Mutex<Vec<u8>>=Mutex::new(Vec::new());
fn mark(v:u8){TRACE.lock().unwrap().push(v)}
mod platforms { pub mod thread_pointer{
  pub const ARTD:&str="artd";pub const SERVICE_MANAGER:&str="svc";
  pub const BOOTSTRAP_LINKER:&str="link";pub const DALVIKVM:&str="dalvik";
  #[derive(PartialEq,Clone,Copy)] pub enum Strategy{PRODUCTION}
  pub fn in_session<R>(f:impl FnOnce()->R)->R{f()}
  pub fn current_cell()->usize{0}
  pub fn reset_x18(){panic!("must stop at publication")}
}}
mod shared {pub mod algorithms {pub mod digest{
 pub fn sha256_hex(b:&[u8])->String{String::from_utf8(b.to_vec()).unwrap()}
}}}
mod subsystems {
 pub mod execution{
  pub mod elf{
   use super::super::super::*;
   pub const PAGE_SIZE:u64=16384;
   pub struct ProcessImage<'a>{pub interpreter:Option<&'a str>,pub relro:Option<Relro>,pub segments:Vec<Segment>}
   pub struct Segment; pub struct Flags{pub write:bool,pub execute:bool}
   #[derive(Copy,Clone)]pub struct Relro;
   impl Relro{pub fn page_range(self)->(u64,u64){(PAGE_SIZE,2*PAGE_SIZE)}}
   impl Segment{
    pub fn flags(&self)->Flags{Flags{write:true,execute:false}}
    pub fn page_range(&self)->(u64,u64){(0,3*PAGE_SIZE)}
    pub fn vaddr(&self)->u64{RANGE.fetch_add(1,Relaxed);0}
    pub fn filesz(&self)->u64{PAGE_SIZE+1}
    pub fn offset(&self)->u64{OFFSET.fetch_add(1,Relaxed);PAGE_SIZE+5}
   }
   impl<'a> ProcessImage<'a>{
    pub fn parse(b:&'a[u8])->io::Result<Self>{
     Ok(Self{interpreter:match b{b"absent"|b"link"=>None,b"nested"=>Some("more"), _=>Some("/interp")},
       relro:Some(Relro),segments:vec![Segment]})
    }
   }
  }
  pub mod process{
   use super::elf::*;use super::super::super::*;
   pub const BIONIC_BOOTSTRAP_INTERP:&str="b";pub const BIONIC_INTERP:&str="i";pub const PROBE_INTERP:&str="/interp";
   pub struct Invocation<'a>{pub argv:&'a[&'a str],pub env:&'a[&'a str],pub cwd:&'a str,pub stack_pages:usize}
   pub enum MainLoad{Dalvik,Original,Service(&'static str)}
   pub enum InterpreterLoad{Original,Tls,Linux(crate::platforms::thread_pointer::Strategy)}
   pub struct PreparedProcess{pub entry:usize,pub sp:usize}
   impl PreparedProcess{
    pub fn load(_: &ProcessImage,_:&ProcessImage,i:&Invocation,c:bool,_:MainLoad,_:InterpreterLoad,_:&mut impl io::Write)->io::Result<Self>{
     assert!(c);assert_eq!(i.argv,["aether-entry","arg"]);assert_eq!(i.env,["k=v"]);
     assert_eq!(i.stack_pages,4);Ok(Self{entry:4,sp:42})
    }
    pub fn release(self)->io::Result<()>{mark(9);Ok(())}
    pub fn stack_base(&self)->usize{STACK.fetch_add(1,Relaxed);0}
    pub fn interpreter_base(&self)->usize{BASE.fetch_add(1,Relaxed);8*16384}
    pub fn pie_base(&self)->usize{16*16384}
    pub fn vdso_base(&self)->Option<usize>{Some(5*16384)}
   }
   pub unsafe fn enter_bionic(_:usize,_:usize)->!{panic!("never transfer control")}
   pub unsafe fn aether_enter_fixture(e:usize,sp:usize)->i64{assert_eq!((e,sp),(4,42));mark(8);17}
  }
 }
 pub mod linux{
  use super::super::*;
  #[derive(PartialEq,Debug)]pub enum ImagePurpose{Code(usize),Data,Stack,Relro{sealed:bool},ReadOnly}
  pub struct ImagePage{pub address:usize,pub purpose:ImagePurpose,pub bss:bool,pub image:Option<(std::sync::Arc<str>,u64)>}
  pub fn inherit_streams()->io::Result<()>{mark(1);Ok(())}
  pub fn run_thread<T>(f:impl FnOnce()->T)->io::Result<T>{Ok(f())}
  pub fn prepare_signals(){mark(2)}
  pub fn set_guest_name(n:&str){assert_eq!(n,"aether-entry");mark(3)}
  pub fn set_guest_cwd(n:&str)->io::Result<()>{assert_eq!(n,"/");mark(4);Ok(())}
  pub fn check_art_address_space(){panic!()}
  pub fn set_trace(t:bool){assert!(t);mark(5)}
  pub fn start_bootstrap_timer(){panic!()}
  pub unsafe fn publish_image(p:Vec<ImagePage>,sp:usize)->io::Result<()>{
   use ImagePurpose::*;
   assert_eq!(sp,42);mark(6);
   assert_eq!(p.iter().map(|x|x.address/16384).collect::<Vec<_>>(),[1,2,3,4,5,8,9,10,16,17,18]);
   assert!(p[..4].iter().all(|x|x.purpose==Stack));
   assert_eq!(p[4].purpose,Code(5*16384));
   for i in [5,8]{assert_eq!(p[i].purpose,Data);assert_eq!(p[i+1].purpose,Relro{sealed:false});
    assert!(!p[i+1].bss);assert!(p[i+2].bss);assert!(p[i+2].image.is_none());}
   assert!(p[8..].iter().all(|x|x.image.is_none()));
   for i in 0..2{let (n,o)=p[i+5].image.as_ref().unwrap();assert_eq!(&**n,"/interp");assert_eq!(*o,(i as u64+1)*16384)}
   Err(io::Error::other("publication"))
  }
 }
}
mod worker {
''' + src.replace('mod artifact;','').replace('pub use artifact::Artifact;','') + r'''
}
fn resolve(n:&str)->io::Result<Option<Vec<u8>>>{assert_eq!(n,"/interp");NAMES.fetch_add(1,Relaxed);Ok(Some(b"link".to_vec()))}
'''
        run(code,r'''
use platforms::thread_pointer::Strategy;
use worker::*;
let mut out=Vec::new();
unsafe{
 assert!(launch_worker(b"bad",resolve,&[],&[],"/",&mut out).is_err());
 assert!(bootstrap_worker(b"bad",resolve,"arg","k=v",&mut out,Strategy::PRODUCTION,true).is_err());
 assert!(probe(b"absent",resolve,"arg","k=v",&mut out).is_err());
 assert_eq!(NAMES.load(Relaxed),0);
 assert!(probe(b"x",|_|Ok(Some(b"nested".to_vec())),"arg","k=v",&mut out).is_err());
 assert_eq!(measure_original_prefix(b"x",resolve,"arg","k=v",&mut out).unwrap(),17);
 assert_eq!(bootstrap_worker(b"artd",resolve,"arg","k=v",&mut out,Strategy::PRODUCTION,true).unwrap_err().to_string(),"publication");
}
assert_eq!(*TRACE.lock().unwrap(),[8,9,1,2,3,4,5,6]);
assert_eq!(NAMES.load(Relaxed),2);
assert_eq!(BASE.load(Relaxed),1);assert_eq!(STACK.load(Relaxed),1);
assert_eq!(RANGE.load(Relaxed),2);assert_eq!(OFFSET.load(Relaxed),1);
''',('vdso-clock-diagnostics',))


    def test_document_io(self):
        src = read(LINUX/'file_syscalls','io')
        limit = src[src.index('const MAX_DOCUMENT:'):src.index('fn write_document(')]
        # Keep the same Linux errno boundary, but use a real file for both
        # positional and cursor writes. No open description escapes this folder.
        run(r'''
use std::{fs::{self,File},io::{Seek,SeekFrom}};
type Pending=();
mod subsystems {pub mod linux {pub mod errno {
 pub fn of(e:&std::io::Error)->i64{
    assert_eq!(e.raw_os_error(),Some(9));
    9
 }
}}}
''' + limit + method(src, 'write_document'), r'''
assert_eq!(MAX_DOCUMENT,1<<30);
let mut file=File::create_new("owned").unwrap();
let mut alias=file.try_clone().unwrap();
assert_eq!(write_document(&file,b"abcdef",None),Ok(6));
alias.seek(SeekFrom::Start(2)).unwrap();
assert_eq!(write_document(&file,b"Z",Some(0)),Ok(1));
assert_eq!(file.stream_position().unwrap(),2);
assert_eq!(write_document(&file,b"XY",None),Ok(2));
assert_eq!(alias.stream_position().unwrap(),4);
assert_eq!(write_document(&file,b"bad",Some(MAX_DOCUMENT-2)),Ok(-27));
assert_eq!(write_document(&file,b"x",Some(u64::MAX)),Ok(-27));
assert_eq!(write_document(&file,b"",Some(MAX_DOCUMENT)),Ok(0));
assert_eq!(file.stream_position().unwrap(),4);
let ro=File::open("owned").unwrap();
assert_eq!(write_document(&ro,b"no",None),Ok(-9));
assert_eq!(write_document(&ro,b"no",Some(1)),Ok(-9));
assert_eq!(fs::read("owned").unwrap(),b"ZbXYef");
''')
