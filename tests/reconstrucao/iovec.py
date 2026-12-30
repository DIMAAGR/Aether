"""Guest vector wire format, same-task copying and CPU masks, with inert memory."""
import unittest

from .allocations import FRESH_COUNTER
from .linux_words import WORDS
from .selecao import ROOT, function, pilot

SRC = ROOT / "src/subsystems"
DISPATCH = (SRC / "linux/dispatch.rs").read_text()
ABI = SRC / "guest_abi/iovec.rs"


def abi():
    return "mod iovec {\n" + ABI.read_text() + "\n}" if ABI.exists() else ""


MEMORY = r'''
use std::sync::Mutex;
#[derive(Debug,PartialEq)]
struct Pending(&'static str);
const EFAULT:i64=14;
static RAM:Mutex<[u8;2048]>=Mutex::new([0;2048]);
static DENY:AtomicUsize=AtomicUsize::new(2048);
static SPACE:Mutex<Space>=Mutex::new(Space);
struct Space;
impl Space{
    fn accessible(&self, at:usize,n:usize,_write:bool)->Result<bool,Pending>{
        Ok(at.checked_add(n).is_some_and(|end| end<=2048 &&
            !(at<=DENY.load(Relaxed)&&DENY.load(Relaxed)<end)))
    }
}
mod copy{
    use super::*;
    pub fn read(at:usize,out:&mut[u8])->bool{
        assert!(SPACE.try_lock().is_err());
        out.copy_from_slice(&RAM.lock().unwrap()[at..at+out.len()]);true
    }
    pub unsafe fn write(at:usize,bytes:&[u8])->bool{
        assert!(SPACE.try_lock().is_err());
        RAM.lock().unwrap()[at..at+bytes.len()].copy_from_slice(bytes);true
    }
}
mod process{pub fn pid()->i32{42}}
mod memory{pub const PAGE_SIZE:usize=64;}
mod threads{use super::*;pub fn tid()->Result<i64,Pending>{Ok(99)}}
static CPUS:AtomicUsize=AtomicUsize::new(1);
fn cpus()->Result<usize,Pending>{Ok(CPUS.load(Relaxed))}
'''


def case(name, body):
    method = function(DISPATCH, name).replace("super::memory::", "memory::")
    pilot(FRESH_COUNTER + MEMORY + WORDS + abi() + method + "\n" + body)


class Iovec(unittest.TestCase):
    def test_snapshot(self):
        case("process_vm_readv", r'''
fn put(at:usize,pairs:&[(u64,u64)]){
    let mut ram=RAM.lock().unwrap();
    for (i,&(p,n)) in pairs.iter().enumerate(){
        let base=at+i*16;
        ram[base..base+8].copy_from_slice(&p.to_le_bytes());
        ram[base+8..base+16].copy_from_slice(&n.to_le_bytes());
    }
}
fn run(args:[u64;6],value:i64)->usize{
    FRESH.store(0,Relaxed);
    let r=process_vm_readv(args);
    let cost=FRESH.load(Relaxed);
    assert_eq!(r,Ok(value));cost
}
fn main(){
    run([42,0,0,0,0,0],0); // Exclude thread-local initialization of the lock.
    let args=[42,32,3,128,2,0];
    put(32,&[(144,8),(u64::MAX,0),(400,5)]);
    put(128,&[(575,8),(640,5)]);
    RAM.lock().unwrap()[575..583].copy_from_slice(b"abcdefgh");
    RAM.lock().unwrap()[640..645].copy_from_slice(b"ijklm");
    let cost=run(args,13);
    assert_eq!(&RAM.lock().unwrap()[144..152],b"abcdefgh");
    assert_eq!(&RAM.lock().unwrap()[400..405],b"ijklm");
    put(128,&[(575,8),(640,5)]);
    DENY.store(576,Relaxed);
    run(args,1);
    DENY.store(575,Relaxed);run(args,-14);
    DENY.store(144,Relaxed);run(args,-14);
    DENY.store(32,Relaxed);run(args,-14);
    DENY.store(2048,Relaxed);
    run([43,32,3,128,2,0],-3);
    run([43,32,1025,128,2,0],-22);
    run([42,32,3,128,1025,0],-22);
    run([42,32,3,128,2,1],-22);
    put(32,&[(1,0),(2,0),(3,0)]);
    let empty=run(args,0);
    let none=run([42,0,0,0,0,0],0);
    assert_eq!((cost,empty,none),(3,2,0));
}
''')

    def test_affinity(self):
        case("affinity", r'''
fn main(){
    affinity([0,128,16,0,0,0]).unwrap(); // Warm the same lock path.
    let mut extra=0;
    for n in 1..=257usize{
        CPUS.store(n,Relaxed);
        RAM.lock().unwrap().fill(0x55);
        FRESH.store(0,Relaxed);
        let result=affinity([99,128,16,0,0,0]);
        let count=FRESH.load(Relaxed);
        assert_eq!(result,Ok((n.div_ceil(64)*8) as i64));
        if n<=64{extra+=count}else{assert!(count<=1)}
        let ram=RAM.lock().unwrap();
        for i in 0..n.div_ceil(64)*64{
            assert_eq!((ram[16+i/8]>>(i%8))&1,u8::from(i<n));
        }
        assert_eq!(ram[16+n.div_ceil(64)*8],0x55);
    }
    assert_eq!(affinity([0,32,16,0,0,0]),Ok(-22));
    assert_eq!(affinity([0,43,16,0,0,0]),Ok(-22));
    assert!(affinity([98,128,16,0,0,0]).is_err());
    DENY.store(16,Relaxed);
    assert_eq!(affinity([0,128,16,0,0,0]),Ok(-14));
    assert_eq!(extra,0);
}
''')

    def test_words(self):
        self.assertTrue(ABI.exists(), "guest vector layout has no common contract")
        pilot(FRESH_COUNTER + WORDS + abi() + r'''
fn main(){
    assert_eq!((iovec::MAX_IOVECS,iovec::IOVEC_SIZE),(1024,16));
    let mut raw=vec![55u8];
    for (a,n) in [(0u64,0),(u64::MAX,0),(0x123456789abcdef0,9),(9,u64::MAX)]{
        raw.extend(a.to_le_bytes());raw.extend(n.to_le_bytes());
    }
    FRESH.store(0,Relaxed);
    let mut entries=iovec::entries(&raw[1..]);
    assert_eq!(entries.next(),Some((0,0)));
    assert_eq!(entries.next(),Some((usize::MAX,0)));
    assert_eq!(entries.next(),Some((0x123456789abcdef0,9)));
    assert_eq!(entries.next(),Some((9,usize::MAX)));
    assert_eq!(entries.next(),None);
    assert_eq!(FRESH.load(Relaxed),0);
}
''')
