"""Logical counter versus pending bytes, and directory deltas without a watcher."""
import unittest

from .selecao import ROOT, pilot

LINUX = ROOT / "src/subsystems/linux"


def counter():
    source = (LINUX / "eventfd.rs").read_text()
    body = source[source.index("use std::{"):source.index("pub(super) fn create")]
    return body.replace("pub(super)", "pub(crate)") + r"""
const EINVAL:i64=22;
mod host {
    use super::*;
    use std::io;
    pub type PipeError = io::Error;
    pub static LIVE:AtomicUsize=AtomicUsize::new(0);
    pub static READS:AtomicUsize=AtomicUsize::new(0);
    pub static UNTIL:AtomicUsize=AtomicUsize::new(usize::MAX);
    pub static FAULT:Mutex<ErrorKind>=Mutex::new(ErrorKind::Interrupted);
    pub fn pipe(nonblocking:bool)->io::Result<[OwnedFd;2]>{
        assert!(nonblocking);
        let f=std::fs::File::open("pilot.rs")?;
        Ok([f.try_clone()?.into(), f.into()])
    }
    pub fn read_marker(fd:BorrowedFd<'_>)->io::Result<()>{
        read_pipe(fd,&mut [0]).map(|_|())
    }
    pub fn write_marker(_:BorrowedFd<'_>)->io::Result<()> {
        assert!(LIVE.fetch_add(1,Relaxed)<MARKERS);
        Ok(())
    }
    pub fn read_pipe(_:BorrowedFd<'_>, out:&mut [u8])->io::Result<usize>{
        READS.fetch_add(1,Relaxed);
        if UNTIL.load(Relaxed)==0 {
            let kind=*FAULT.lock().unwrap();
            return if kind==ErrorKind::UnexpectedEof { Ok(0) } else { Err(kind.into()) }
        }
        let n=LIVE.load(Relaxed).min(UNTIL.load(Relaxed)).min(out.len());
        assert!(n>0);
        out[..n].fill(1);
        LIVE.fetch_sub(n,Relaxed);
        UNTIL.fetch_sub(n,Relaxed);
        Ok(n)
    }
}
fn check(c:&Counter,value:u64,markers:usize) {
    assert_eq!(*c.value.lock().unwrap(),value);
    assert_eq!(host::LIVE.load(Relaxed),markers);
    assert_eq!(c.markers.load(Relaxed),markers);
    assert_eq!(markers>0,value>0);
}
"""


def outside():
    source = (LINUX / "inotify/outside.rs").read_text()
    # Only replace I/O. Count visits to values of the source maps, not
    # construction of the oracle or its independent output.
    data = source[source.index("type Names"):source.index("fn seen")]
    collect = source[source.index("    /// What the others"):].rstrip()[:-1]
    helper = ""
    if "fn contains_file(" in source:
        helper = source[source.index("fn contains_file("):].split("\n}",1)[0] + "\n}"
    real = (helper + "\nimpl Outside {\n" + collect + "\n}").replace(
        ".values()", ".values().inspect(|_|{VISITS.fetch_add(1,Relaxed);})")
    return r"""
use std::{collections::BTreeMap,io,cell::RefCell,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const CREATE:u32=0x100;
const DELETE:u32=0x200;
const MOVED_FROM:u32=0x40;
const MOVED_TO:u32=0x80;
const ISDIR:u32=1<<30;
const ROOT:(u64,u64)=(2,4);
static VISITS:AtomicUsize=AtomicUsize::new(0);
struct File;
impl File { fn as_raw_fd(&self)->i32 {7} }
struct DirectoryChanges(RefCell<Vec<i32>>);
impl DirectoryChanges { fn next(&self)->Option<i32>{self.0.borrow_mut().pop()} }
thread_local! {static NOW:RefCell<Option<Names>>=RefCell::new(None);}
fn names(_: &File)->io::Result<Names>{
    NOW.with(|n|n.take()).ok_or(io::ErrorKind::Other.into())
}
""" + (data + real).replace("pub(super)", "pub(crate)") + r"""
fn listing(count:u64,base:u64)->Names {
    (0..count).map(|i|((base+i).to_be_bytes().to_vec(),
                   (base+i,if i%3==0 {ISDIR} else {0}))).collect()
}
type Row=((u64,u64),u32,Vec<u8>,Option<u64>);
fn verify(old:Names,new:Names)->(usize,usize,Vec<Row>) {
    let mut reference=Vec::new();
    let mut probes=0;
    for (name,&(id,flags)) in &old {
        if new.contains_key(name) {continue}
        let seen=new.values().any(|v|{probes+=1;v.0==id});
        reference.push((ROOT,flags|if seen {MOVED_FROM}else{DELETE},
                        name.clone(),seen.then_some(id)));
    }
    for (name,&(id,flags)) in &new {
        if old.get(name).is_some_and(|v|v.0==id) {continue}
        let seen=old.contains_key(name)||old.values().any(|v|{probes+=1;v.0==id});
        reference.push((ROOT,flags|if seen {MOVED_TO}else{CREATE},
                        name.clone(),seen.then_some(id)));
    }
    let mut observer=Outside::default();
    observer.followed.insert(ROOT,Followed{directory:File,names:old.clone()});
    let signals=||DirectoryChanges(RefCell::new(vec![7,19]));
    assert!(observer.collect(&signals()).is_empty());
    assert_eq!(observer.followed[&ROOT].names,old);
    NOW.with(|n|n.replace(Some(new.clone())));
    VISITS.store(0,Relaxed);
    let got:Vec<_>=observer.collect(&signals()).into_iter()
        .map(|c|(c.inode,c.mask,c.name,c.moved)).collect();
    assert_eq!(observer.followed[&ROOT].names,new);
    assert_eq!(got,reference);
    (VISITS.load(Relaxed),probes,got)
}
"""


class LinuxEvents(unittest.TestCase):
    def test_edge_drain(self):
        pilot(counter() + r"""
fn main() {
    let c=Counter::empty().unwrap();
    assert_eq!(c.add(0,true),Ok(()));
    check(&c,0,0);
    assert_eq!(c.add(u64::MAX,true),Err(-EINVAL));
    c.add(u64::MAX-1,true).unwrap();
    assert_eq!(c.add(1,true),Err(-EAGAIN));
    assert_eq!(c.read(&mut [0;7]),Err(-EINVAL));
    assert_eq!(c.take(true),Ok(u64::MAX-1));
    for _ in 0..3 { c.add(1,true).unwrap() }
    check(&c,3,1);
    assert_eq!(c.take(true),Ok(3));
    c.mark_every_write();
    for _ in 0..3*MARKERS { c.add(1,true).unwrap() }
    c.add(0,true).unwrap();
    check(&c,192,64);
    host::READS.store(0,Relaxed);
    let mut out=[0;8];
    assert_eq!(c.read(&mut out),Ok(8));
    assert_eq!(u64::from_le_bytes(out),192);
    assert_eq!(c.take(true),Err(-EAGAIN));
    check(&c,0,0);
    assert_eq!(host::READS.load(Relaxed),1);
}
""")

    def test_interrupted_drain(self):
        pilot(counter() + r"""
fn main() {
    let c=Counter::empty().unwrap();
    c.mark_every_write();
    for (kind,errno) in [(ErrorKind::Interrupted,-EINTR),(ErrorKind::WouldBlock,-EAGAIN),
                         (ErrorKind::BrokenPipe,-EIO),(ErrorKind::UnexpectedEof,-EIO)] {
        for consumed in [0,1,7] {
            for _ in 0..8 {c.add(2,true).unwrap()}
            host::UNTIL.store(consumed,Relaxed);
            *host::FAULT.lock().unwrap()=kind;
            assert_eq!(c.take(true),Err(errno));
            check(&c,16,8-consumed);
            c.add(1,true).unwrap();
            check(&c,17,9-consumed);
            host::UNTIL.store(usize::MAX,Relaxed);
            assert_eq!(c.take(true),Ok(17));
            check(&c,0,0);
        }
    }
}
""")

    def test_outside_burst(self):
        pilot(outside() + r"""
fn main(){
    let (calls,prior,rows)=verify(listing(256,0),listing(256,1000));
    assert_eq!(rows.len(),512);
    assert_eq!(prior,2*256*256);
    assert!(calls<=2*5*256 && calls>0,"{calls} source probes");
    let mut old=listing(128,0);
    let mut new=listing(128,1000);
    for i in 0..16 {
        old.insert(vec![1,i],(17,0));
        new.insert(vec![2,i],(17,0));
    }
    new.insert(vec![1,2],(42,ISDIR));
    let (calls,_,rows)=verify(old,new);
    assert!(calls<=2*5*145);
    assert!(rows.iter().filter(|row|row.3==Some(17)).count()>16);
}
""")

    def test_outside_small(self):
        pilot(outside() + r"""
fn main(){
    let old=listing(256,0);
    assert_eq!(verify(old.clone(),old.clone()).0,0);
    for n in 1..=4 {
        let mut new=old.clone();
        for i in 0..n {
            new.remove(&(i as u64).to_be_bytes().to_vec());
            new.insert(vec![255,i],(i as u64,ISDIR));
        }
        let (calls,prior,rows)=verify(old.clone(),new);
        assert_eq!(calls,prior);
        assert_eq!(rows.len(),2*n as usize);
    }
    let (calls,prior,_)=verify(listing(8,0),listing(8,10));
    assert_eq!(calls,prior);
}
""")
