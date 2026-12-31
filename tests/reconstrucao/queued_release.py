"""AET-241. Verify queued frame release ordering and the first failed send."""
import unittest

from .presentation_owners import FOLDER, body
from .selecao import pilot


class QueuedRelease(unittest.TestCase):
    def test_release(self):
        source = (FOLDER / "control.rs").read_text()
        owners = "\n".join(body(source, name).removeprefix("pub(in super::super) ")
                           for name in ("release_hidden", "release_queued"))
        helper = body(source, "return_frame") if "fn return_frame(" in source else ""
        pilot(r"""
use std::{collections::{BTreeSet, VecDeque}, io};
mod scene {
    #[derive(Clone, Copy)] pub struct LayerId(pub u32);
    impl LayerId { pub fn sequence(self) -> u32 { self.0 } }
}
type Parcel = (u64,i64,u8);
struct Frame { listener:u32, buffer:u64, number:i64, mask:u8 }
fn release_id(buffer:u64, number:i64) -> Parcel { (buffer,number,0) }
fn release(frame:&Frame) -> Parcel { release_id(frame.buffer,frame.number) }
fn stats(id:scene::LayerId, f:&Frame, previous:Option<(u64,i64)>, presented:bool,
         latch:i64, commit:bool) -> Option<Parcel> {
    assert_eq!((id.0,previous,presented,latch), (7,None,false,-1));
    let bit = if commit {1} else {2};
    (f.mask & bit != 0).then_some((f.buffer,f.number,bit))
}
struct Image;
impl Image { fn readable(self) -> io::Result<Self> { Ok(self) } }
#[derive(Default)]
struct Queue {
    listener:u32, frames:VecDeque<(Frame,())>, charges:BTreeSet<u64>,
    released_closing:Option<i64>, withdrawn_after:Option<i64>, previous:Option<(u64,i64)>,
    released:bool, composed:bool, shown:Option<Image>, held:Option<()>, waiting:bool,
}
""" + helper + r"""
impl Queue {
    fn withdrawn(&self)->bool { self.withdrawn_after.is_some() }
    fn awaiting_receipt(&self)->bool { self.waiting }
""" + owners + r"""
}
fn main() {
    for hidden in [true,false] {
        for mask in 0..4 {
            let mut expected = vec![(9,2,(21,4,0))];
            if mask & 1 != 0 { expected.push((9,1,(21,4,1))); }
            if mask & 2 != 0 { expected.push((9,1,(21,4,2))); }
            expected.push((10,2,(22,5,0)));
            for stop in 0..=expected.len() {
                let mut q = Queue { withdrawn_after:hidden.then_some(2),
                    released_closing:(!hidden).then_some(6), ..Queue::default() };
                for (listener,buffer,number,bits) in [(9,21,4,mask),(10,22,5,0)] {
                    q.frames.push_back((Frame {listener,buffer,number,mask:bits},()));
                    q.charges.insert(buffer);
                }
                let mut got = vec![];
                let send = |listener,code,parcel| {
                    got.push((listener,code,parcel));
                    if got.len()==stop { return Err(io::ErrorKind::BrokenPipe.into()); }
                    Ok(())
                };
                let id=scene::LayerId(7);
                let result=if hidden {q.release_hidden(id,send)} else {q.release_queued(id,send)};
                if stop==0 { result.unwrap(); }
                else { assert_eq!(result.unwrap_err().kind(),io::ErrorKind::BrokenPipe); }
                let count=if stop==0 {expected.len()} else {stop};
                assert_eq!(got,&expected[..count]);
                let left=count<expected.len();
                assert_eq!(q.frames.len(),usize::from(left));
                assert_eq!(q.charges.contains(&22),left);
                assert!(!q.charges.contains(&21));
                assert_eq!(q.withdrawn_after,hidden.then_some(if left {4} else {5}));
                assert_eq!(q.released_closing,(!hidden).then_some(6));
            }
        }
    }
    let mut q=Queue {listener:3,previous:Some((1,2)),..Queue::default()};
    let id=scene::LayerId(7);
    q.release_hidden(id,|_,_,_|panic!()).unwrap();
    q.withdrawn_after=Some(2);
    q.waiting=true;
    q.release_hidden(id,|_,_,_|panic!()).unwrap();
    q.waiting=false;
    q.release_hidden(id,|l,c,p|{assert_eq!((l,c,p),(3,2,(1,2,0)));Ok(())}).unwrap();
    assert!(q.released);
    q.release_hidden(id,|_,_,_|panic!()).unwrap();
}
""")
        self.assertEqual(owners.count("return_frame("), 2)
        self.assertNotIn("stats(", owners)
