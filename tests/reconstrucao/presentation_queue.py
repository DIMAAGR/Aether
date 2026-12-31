"""Queue admission and stats with inert descriptors, no platform or guest calls."""
import unittest

from .allocations import FRESH_COUNTER
from .binder_export import local_binder
from .selecao import ROOT, function
from .constant_modules import pilot

ANDROID = ROOT / "src/subsystems/android"
PRESENTATION = ANDROID / "display/surface_flinger/presentation"
SRC = PRESENTATION.with_suffix(".rs").read_text().split("#[test]", 1)[0]


def leaf(name):
    # Each synthetic owner is one module shallower than the source.
    src = (PRESENTATION / (name + ".rs")).read_text()
    return src.replace("pub(in super::super)", "pub(super)").replace("super::super::", "super::")


def section(text, start, stop):
    i = text.index(start)
    return text[i:text.index(stop, i)]


def method(src, name):
    start = src.index("fn " + name + "(")
    return src[start:src.index("\n    }", start)+6]


def queue(body):
    methods = leaf("control") + leaf("pacing")
    pilot(r'''
use std::{collections::{VecDeque,BTreeMap},io,sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}}};
struct SharedSlot;
struct File(u64);
static CLONES:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicUsize=AtomicUsize::new(0);
impl File{
 fn try_clone(&self)->io::Result<Self>{
    CLONES.fetch_add(1,Relaxed);
    if self.0==0{return Err(io::ErrorKind::BrokenPipe.into())}
    LIVE.fetch_add(1,Relaxed);Ok(Self(self.0))
 }
}
impl Drop for File{fn drop(&mut self){LIVE.fetch_sub(1,Relaxed);}}
fn file(n:u64)->File{LIVE.fetch_add(1,Relaxed);File(n)}
mod q{
 use super::*;
 mod scene{pub type LayerId=u64;}
 struct Image;
 enum Keys{Remote(u128),Local(BTreeMap<u32,(i64,i32)>)}
 struct Frame{
   listener:u32,callbacks:Vec<(i64,i32)>,width:i32,height:i32,format:i32,
   buffer:u64,generation:i32,producer_id:i32,number:i64,slot:Option<Arc<SharedSlot>>
 }
''' + section(SRC,"pub(super) type Credit", "#[derive(Debug, PartialEq)]") +
        section(SRC,"#[derive(Clone, Copy, Default)]\nstruct Ahead", "/// What the presenter says") +
        section(SRC,"pub(super) struct Queue", "\n}") + "\n}\nimpl Queue {\n" +
        "\n".join(method(methods, name) for name in (
            "new", "authorize", "may_draw", "check", "supersede", "enqueue_charged",
            "unreturned", "frames_ahead")) + r'''
}
fn frame(id:u64,n:i64)->Frame{
 Frame{listener:11,callbacks:vec![(n,1)],width:400,height:600+id as i32,format:1,
       buffer:id,generation:4,producer_id:3,number:n,slot:None}
}
fn setup()->Queue{
 let mut q=Queue::new(&frame(1,1),true,9);
 for id in 1..=3{
    q.authorize([400,600+id as i32]);
    let src=file(id);
    let credit=Arc::new(file(id+30));
    let dropped=q.enqueue_charged(frame(id,id as i64),Some(&src),Some(credit),|f,file|{
       assert_eq!(file.0,f.buffer); Ok(None)
    }).unwrap();
    assert!(dropped.is_empty());
    q.frames.clear();q.charges.clear();
 }
 q.authorize([400,604]);
 assert_eq!(q.cache.len(),3);assert_eq!(LIVE.load(Relaxed),6);
 CLONES.store(0,Relaxed);
 q
}
fn reject(q:&mut Queue,f:Frame,src:Option<&File>){
 let before=LIVE.load(Relaxed);
 let credit=Arc::new(file(29));let dead=Arc::downgrade(&credit);
 let mut calls=0;
 let err=q.enqueue_charged(f,src,Some(credit),|f,file|{
    calls+=1;
    assert_eq!(f.buffer,file.0);
    Err(io::ErrorKind::PermissionDenied.into())
 }).err().unwrap();
 assert_eq!(calls,1);
 assert_eq!(err.kind(),io::ErrorKind::PermissionDenied);
 assert!(q.frames.is_empty()&&q.charges.is_empty());
 assert_eq!(q.recent,[[400,601],[400,602],[400,603]]);
 assert_eq!(q.cache.keys().copied().collect::<Vec<_>>(),[1,2,3]);
 assert!(dead.upgrade().is_none());assert_eq!(LIVE.load(Relaxed),before);
}
pub fn exercise(){
 let mut q=setup();
''' + body + r'''
}
}
fn main(){q::exercise();assert_eq!(LIVE.load(Relaxed),0)}
''')


class PresentationQueue(unittest.TestCase):
    def test_rejected_miss(self):
        queue(r'''
 let bad=file(0);
 let err=q.enqueue_charged(frame(4,4),Some(&bad),None,|_,_|panic!()).err().unwrap();
 assert_eq!(err.kind(),io::ErrorKind::BrokenPipe);
 let src=file(4);
 let mut wrong=frame(4,4);wrong.generation=1;
 assert!(q.enqueue_charged(wrong,Some(&src),None,|_,_|panic!()).is_err());
 assert_eq!(CLONES.swap(0,Relaxed),1);
 let oldest=Arc::downgrade(&q.cache[&1].file);
 reject(&mut q,frame(4,4),Some(&src));
 assert_eq!(CLONES.swap(0,Relaxed),1);
 assert!(oldest.upgrade().is_some());
 assert!(q.enqueue_charged(frame(4,4),None,None,|_,_|panic!()).is_err());
 q.enqueue_charged(frame(4,4),Some(&src),None,|_,_|Ok(Some(Arc::new(SharedSlot)))).unwrap();
 assert_eq!(CLONES.load(Relaxed),1);assert!(oldest.upgrade().is_none());
 assert_eq!(q.recent,[[400,602],[400,603],[400,604]]);
 assert!(Arc::ptr_eq(&q.cache[&4].file,&q.frames[0].1));
 assert!(q.frames[0].0.slot.is_some());
''')

    def test_rejected_hit(self):
        queue(r'''
 let first=Arc::clone(&q.cache[&1].file);
 let credit=q.cache[&1].credit.clone().unwrap();
 reject(&mut q,frame(1,4),None);
 assert!(Arc::ptr_eq(&q.cache[&1].file,&first));
 let mut mismatch=frame(1,4);mismatch.format=2;
 assert!(q.enqueue_charged(mismatch,None,None,|_,_|panic!()).is_err());
 assert!(q.enqueue_charged(frame(1,4),Some(&first),None,|_,_|panic!()).is_err());
 q.enqueue_charged(frame(1,4),None,None,|_,_|Ok(None)).unwrap();
 assert_eq!(CLONES.load(Relaxed),0);
 assert!(Arc::ptr_eq(&first,&q.frames[0].1));
 assert!(Arc::ptr_eq(&credit,q.charges[&1].as_ref().unwrap()));
 assert_eq!(q.recent,[[400,602],[400,603],[400,601]]);
 assert!(q.enqueue_charged(frame(1,5),None,None,|_,_|panic!()).is_err());
''')

    def test_stats(self):
        wire = (ANDROID / "binder/wire.rs").read_text()
        host = (ANDROID / "binder/host_service/contract.rs").read_text()
        pilot(FRESH_COUNTER + r'''
mod vsync{pub fn max_acquired_buffers(_:super::Refresh)->i32{3}}
struct Refresh;
impl Refresh{const DEFAULT:Self=Self; fn period(&self)->i64{16_666_667}}
mod sf{pub mod presentation{
 use super::super::*;
 use crate::core::constants::android::interfaces::COMPOSER_LISTENER;
 const INTERFACE_HEADER:u32=0x5359_5354;
 const TYPE_HANDLE:u32=0x7368_2a85;
 const TYPE_BINDER:u32=0x7362_2a85;
 enum Stability{System=12}
 mod scene{
  #[derive(Clone,Copy)]pub struct LayerId(pub u64);
  impl LayerId{pub fn binder(&self)->u64{self.0}}
 }
 struct Parcel{bytes:Vec<u8>,offsets:Vec<u64>}
 impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets}}}
 struct Frame{callbacks:Tracked,number:i64}
 struct Tracked(Vec<(i64,i32)>);
 static PASSES:AtomicUsize=AtomicUsize::new(0);
 impl Tracked{
  fn iter(&self)->std::slice::Iter<'_,(i64,i32)>{
   PASSES.fetch_add(1,Relaxed);self.0.iter()
  }
 }
 impl<'a> IntoIterator for &'a Tracked{
  type Item=&'a (i64,i32); type IntoIter=std::slice::Iter<'a,(i64,i32)>;
  fn into_iter(self)->Self::IntoIter{self.iter()}
 }
''' + section(wire,"#[derive(Default)]\npub(crate) struct Writer","\n#[cfg(test)]") +
        function(host,"push_binder") + function(host,"push_stable_binder") +
        local_binder(host) +
        function(leaf("metrics"),"stats") + r'''
fn expected(ids:&[(i64,i32)],commit:bool,release:bool,previous:Option<(u64,i64)>)->Option<Parcel>{
 let ids=ids.iter().filter(|x|x.1==i32::from(commit)).collect::<Vec<_>>();
 if ids.is_empty(){return None}
 let mut w=Writer::default();
 w.interface("android.gui.ITransactionComposerListener");
 w.i32(1).i32(1).i32(1).i32(ids.len() as i32);
 for &(id,kind) in ids {w.i32(1).i64(id).i32(kind);}
 w.i64(-7).i32(0).i32(1).i32(1);
 let offsets=vec![w.bytes.len() as u64];
 w.i32(0x73622a85).i32(4096).i64(91).i64(91).i32(12);
 let (b,n)=previous.unwrap_or_default();
 w.i32(0).i64(-1).i32(0).i32(0).i32(3).i32(1).i64(55).i64(n)
  .i32(0).i64(0).i64(16_666_667).i64(16_666_667).i64(-7).i64(0).i32(0).i32(1);
 if release&&!commit {w.i64(b as i64).i64(n);}else{w.i64(0).i64(0);}
 Some(Parcel{bytes:w.bytes,offsets})
}
pub fn exercise(){
 let mut extra=0;
 for callbacks in [vec![],vec![(1,0)],vec![(2,1)],vec![(9,1),(88,0),(9,1),(3,0)],
       (1..=32).map(|n|(n*9000000000,n as i32%2)).collect(),vec![(i64::MAX,1);32]]{
  let frame=Frame{callbacks:Tracked(callbacks),number:55};
  for commit in [false,true]{for release in [false,true]{for previous in [None,Some((u64::MAX,42))]{
   let reference=expected(&frame.callbacks.0,commit,release,previous);
   FRESH.store(0,Relaxed);PASSES.store(0,Relaxed);
   let actual=stats(scene::LayerId(91),&frame,previous,release,-7,commit);
   let cost=FRESH.load(Relaxed);assert!(PASSES.load(Relaxed)<=1);
   if let Some(parcel)=reference{
    let output=actual.unwrap();
    assert_eq!(output.bytes,parcel.bytes);
    assert_eq!(output.offsets,parcel.offsets);
    extra+=cost.saturating_sub(2);
   }else{assert!(actual.is_none());assert_eq!(cost,0);}
  }}}
 }
 assert_eq!(extra,0);
}
}}
fn main(){sf::presentation::exercise()}
''')
