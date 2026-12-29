"""AET-248, row 15 of the shutdown triage. The adapter waits on a real socket."""
import unittest

from .selecao import pilot
from .unix_retire import host
from .visual_dispatch import DISPATCH, FIXTURE

START = FIXTURE.index("struct UnixStream {")
SOCKET = FIXTURE[:START] + "use std::os::unix::net::UnixStream;\n" + FIXTURE[FIXTURE.index("struct File;"):]

WORKER = r"""
thread_local!{static ENDED:std::cell::RefCell<Option<mpsc::Receiver<()>>> =Default::default();}
static STUCK:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
mod app_worker {use super::*;
    pub struct ManagedWorker(mpsc::Receiver<()>);
    impl ManagedWorker {
        pub fn start(_:&mut UnixStream,_:&Hosted,_:&Path,_:&File,_:App,_:u64,_:bool)->io::Result<Self>{
            Ok(Self(ENDED.take().unwrap()))
        }
        pub fn id(&self)->i32{123}
        /// The app only ends after its adapter sees the channel close.
        pub fn supervise(self)->io::Result<()>{
            if self.0.recv_timeout(Duration::from_secs(2)).is_err(){
                STUCK.store(true,std::sync::atomic::Ordering::SeqCst);
            }
            Ok(())
        }
    }
}
"""

CASE = r"""
use std::io::{Read,Write};
use std::net::Shutdown;
fn run(cut:usize,half:bool)->(io::Error,Vec<u8>){
    let (mut core,mut peer)=UnixStream::pair().unwrap();
    let mut input=ID.to_vec();input.extend(App.digest().as_bytes());input.push(1);
    for stage in *b"CI\x09"{input.extend(ID);input.push(stage)}
    input.extend(ID);
    for n in [42u64,7,8,10,11]{input.extend(n.to_le_bytes())}
    input.extend(ID);input.push(b'J');
    for stage in *b"AF"{input.extend(ID);input.push(stage);input.extend(123i32.to_le_bytes())}
    input.truncate(input.len()-cut);
    let (end,ended)=mpsc::channel();
    ENDED.set(Some(ended));
    let adapter=std::thread::spawn(move||{
        peer.write_all(&input).unwrap();
        // The adapter stopped reporting and still waits for a confirmation.
        if half {peer.shutdown(Shutdown::Write).unwrap();}
        else {peer.write_all(&[0;21]).unwrap();}
        let mut seen=Vec::new();
        let _=peer.set_read_timeout(Some(Duration::from_secs(5)));
        let closed=peer.read_to_end(&mut seen).is_ok();
        if closed {let _=end.send(());}
        assert!(closed,"no end of file for the adapter");
        seen
    });
    let root=Path::new(".");
    let decisions=Decisions{trace:false,dispatch:Grant,receipt:Grant};
    let error=visual_request::plan(true).authorize(&mut core,root,&File,&ID,
        Some(Hosted{logs:root,decisions:&decisions,projection:(),record:None})).unwrap_err();
    // Both belong to this process: joining the worker must not need this drop.
    assert!(!STUCK.load(std::sync::atomic::Ordering::SeqCst),"the worker waited for the channel");
    drop(core);
    (error,adapter.join().unwrap())
}
fn main(){
    // A partial frame at each boundary, then a refused one with both ways open.
    for (cut,half,kind) in [(1,true,io::ErrorKind::UnexpectedEof),(20,true,io::ErrorKind::UnexpectedEof),
                            (21,true,io::ErrorKind::UnexpectedEof),(21,false,DENIED)]{
        let (error,seen)=run(cut,half);
        assert_eq!(error.kind(),kind);
        // No acknowledgement beyond the attach that was really observed.
        assert!(seen.ends_with(b"+A"),"{seen:?}");
    }
}
"""


class VisualRetire(unittest.TestCase):
    def test_half_closed(self):
        text = SOCKET
        old = text[text.index("mod app_worker {"):text.index("#[derive(Debug,PartialEq)]\nenum VisualOutcome")]
        pilot(text.replace(old, WORKER) + "mod dispatch {\n" + DISPATCH.read_text() + "\n}\n}\n"
              + host() + CASE)
