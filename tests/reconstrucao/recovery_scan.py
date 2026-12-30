"""Check staged recovery policy separately from the native directory stream."""
import unittest

from .selecao import ROOT, function, pilot


class RecoveryScan(unittest.TestCase):
    def test_owned_candidates(self):
        host = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text()
        env = (ROOT / "src/core/app/activity/visual/environment.rs").read_text()
        visitor = function(host, "visit_staged") if "fn visit_staged(" in host else ""
        pilot(r'''
use std::{cell::Cell, io::{self,ErrorKind}, time::Duration};
struct File(u8);
struct Held(File);
thread_local! {
    static CHECKED_FILES: Cell<usize> = Cell::new(0);
    static LOCK: Cell<u8> = Cell::new(0);
    static VOLUME: Cell<bool> = Cell::new(false);
    static REMOVED: Cell<usize> = Cell::new(0);
    static DENIED: Cell<bool> = Cell::new(false);
}
impl Held {
    fn exclusive(file:File)->io::Result<Self>{
        if file.0==2 {return Err(ErrorKind::WouldBlock.into())}
        assert_eq!(LOCK.replace(file.0),0);
        Ok(Self(file))
    }
}
impl Drop for Held {fn drop(&mut self) {assert_eq!(LOCK.replace(0),self.0.0);}}
impl File {
    fn metadata(&self)->io::Result<&Self>{Ok(self)}
    fn modified(&self)->io::Result<&Self>{Ok(self)}
    fn elapsed(&self)->Result<Duration,()>{
        if self.0==3 {Err(())} else {Ok(Duration::from_secs(5))}
    }
}
struct Volume;
impl Drop for Volume {fn drop(&mut self){assert!(VOLUME.replace(false));}}
fn hold_app(dir:&File)->io::Result<Volume>{
    assert_eq!(LOCK.get(),dir.0);
    if dir.0==4 {return Err(ErrorKind::WouldBlock.into());}
    assert!(!VOLUME.replace(true));
    Ok(Volume)
}
mod files {
    use super::*;
    pub fn staged(name:&[u8],prefix:&str,suffix:&str)->bool{
        if name==b"file"{CHECKED_FILES.set(CHECKED_FILES.get()+1)}
        match name {
            b"foreign"|b"file"=>false,
            b"6"=>prefix=="activity-" && suffix==".scratch",
            _=>prefix=="temporary-" && suffix.is_empty(),
        }
    }
    pub fn entries_matching(_: &File,select:impl Fn(&[u8],bool)->bool)
        ->io::Result<Vec<(Vec<u8>,bool)>>{
        Ok(["file","foreign","1","2","3","4","5","6","7"].into_iter()
            .filter(|n|select(n.as_bytes(),*n!="file"))
            .map(|n|(n.as_bytes().to_vec(),n!="file")).collect())
    }
    pub fn entries(parent:&File)->io::Result<Vec<(Vec<u8>,bool)>>{
        entries_matching(parent,|_,_|true)
    }
    pub fn open_directory(_: &File,n:&[u8])->io::Result<File>{
        match n {
            b"1"=>Err(ErrorKind::NotFound.into()),
            b"file"|b"foreign"=>panic!("unrelated entry"),
            _=>Ok(File(n[0]-b'0')),
        }
    }
    pub fn remove_tree(_: &File,n:&[u8],dir:&File)->io::Result<()>{
        assert_eq!(LOCK.get(),dir.0);
        assert!(VOLUME.get());
        assert!(matches!(n,b"5"|b"6"|b"7"));
        if n==b"5" {return Err(ErrorKind::NotFound.into())}
        if DENIED.get() {return Err(ErrorKind::PermissionDenied.into())}
        REMOVED.set(REMOVED.get()+1);
        Ok(())
    }
''' + visitor + "\n}\n" + function(env, "leftovers") + r'''
fn main(){
    assert_eq!(leftovers(&File(0),Duration::from_secs(5)).unwrap(),2);
    assert_eq!(REMOVED.get(),2);
    DENIED.set(true);
    assert_eq!(leftovers(&File(0),Duration::from_secs(5)).unwrap_err().kind(),
               ErrorKind::PermissionDenied);
    assert_eq!(LOCK.get(),0);
    assert!(!VOLUME.get());
    assert_eq!(CHECKED_FILES.get(),0);
}
''')
