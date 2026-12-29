"""Probe the syscall bodies with an instrumented memory boundary."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


RUNTIME = ROOT / "src/subsystems/linux/runtime"
SPACE = r'''
use std::sync::{Mutex, MutexGuard};
const EFAULT:i64 = 14;
#[derive(Debug, PartialEq)]
struct Pending(&'static str);
mod descriptors { pub const OPEN_FILES: i32 = 32768; }
static LOCKS: AtomicUsize = AtomicUsize::new(0);
static STACK: AtomicUsize = AtomicUsize::new(0);
static CHECKS: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
static OUTPUT: Mutex<[u8;16]> = Mutex::new([0;16]);
struct AddressSpace(Option<u64>);
static MEMORY: Mutex<AddressSpace> = Mutex::new(AddressSpace(None));
struct Monitor;
static SPACE: Monitor = Monitor;
impl Monitor {
    fn lock(&self) -> std::sync::LockResult<MutexGuard<'static, AddressSpace>> {
        LOCKS.fetch_add(1,Relaxed);
        assert!(MEMORY.try_lock().is_ok()); MEMORY.lock()
    }
}
impl AddressSpace {
    fn initial_stack_size(&self)->Option<u64> {
        STACK.fetch_add(1,Relaxed);
        self.0
    }
    fn accessible(&self,at:usize,n:usize,write:bool)->Result<bool,Pending>{
        CHECKS.fetch_add(1,Relaxed);
        assert!(MEMORY.try_lock().is_err());
        assert_eq!((n,write),(16,true));
        Ok(at==1 || at==2)
    }
}
mod copy {
    use super::*;
    pub unsafe fn write(at:usize,data:&[u8])->bool{
        assert!(MEMORY.try_lock().is_err());
        WRITES.fetch_add(1,Relaxed);
        if at!=1 {return false}
        OUTPUT.lock().unwrap().copy_from_slice(data);
        true
    }
}
fn counts()->[usize;4] {
    [&LOCKS,&STACK,&CHECKS,&WRITES].map(|n|n.swap(0,Relaxed))
}
mod runtime {
    use super::*;
'''


def limits(body):
    src = (RUNTIME / "mod.rs").read_text()
    pilot(FRESH_COUNTER + SPACE + src[src.index("pub(super) fn getrlimit"):]
          + "\n}\nuse runtime::getrlimit;\nfn main(){\n" + body + "\n}")


class LinuxRuntime(unittest.TestCase):
    def test_limits(self):
        limits(r'''
        *MEMORY.lock().unwrap()=AddressSpace(Some(0x1020304050607080));
        for (resource,word) in [(3,0x1020304050607080u64),(7,32768)] {
            getrlimit(resource,1).unwrap();
            counts();
            *OUTPUT.lock().unwrap()=[255;16];
            let before=FRESH.load(Relaxed);
            let rc=getrlimit(resource,1);
            let allocs=FRESH.load(Relaxed)-before;
            assert_eq!(rc,Ok(0));
            assert_eq!(counts(),[1,usize::from(resource==3),1,1]);
            for part in OUTPUT.lock().unwrap().chunks_exact(8) {
                assert_eq!(u64::from_le_bytes(part.try_into().unwrap()),word);
            }
            println!("resource={resource} allocations={allocs}");
            assert_eq!(allocs,0);
        }
        ''')

    def test_faults(self):
        limits(r'''
        assert!(getrlimit(0,0).is_err());
        assert_eq!(counts(),[0;4]);
        assert!(getrlimit(3,0).is_err());
        assert_eq!(counts(),[1,1,0,0]);
        *MEMORY.lock().unwrap()=AddressSpace(Some(16384));
        for key in [3,7] {
            for at in [0,2] {
                assert_eq!(getrlimit(key,at),Ok(-14));
                assert_eq!(counts(),[1,usize::from(key==3),1,usize::from(at==2)]);
                assert_eq!(*OUTPUT.lock().unwrap(),[0;16]);
            }
        }
        ''')

    def test_snapshot(self):
        identity(r'''
        for input in [&b"0123456789ABCDEF"[..],b"before\0tail",b"",b"\xffabc"] {
            runtime::set_name(input);
            let before=FRESH.load(Relaxed);
            let captured=runtime::name();
            let allocs=FRESH.load(Relaxed)-before;
            runtime::set_name(b"later");
            let expected=input.split(|b|*b==0).next().unwrap();
            let expected=&expected[..expected.len().min(15)];
            assert_eq!(&captured[..],expected);
            assert_eq!(String::from_utf8_lossy(&captured),String::from_utf8_lossy(expected));
            std::thread::spawn(move ||{
                runtime::set_name(&captured);
                assert_eq!(&runtime::name()[..],expected);
            }).join().unwrap();
            println!("len={} allocations={allocs}",expected.len());
            assert_eq!(allocs,0);
        }
        ''')

    def test_prctl(self):
        identity(r'''
        use runtime::thread_name;
        let call=|option,address| thread_name([option,address,0,0,0,0]);
        assert_eq!(call(15,10),Ok(0));
        assert_eq!(counts(),[1,0,3,0]);
        assert_eq!(call(15,9),Ok(-14));
        assert_eq!(counts(),[1,0,1,0]);
        assert_eq!(call(16,1),Ok(0));
        assert_eq!(counts(),[1,0,1,1]);
        assert_eq!(&OUTPUT.lock().unwrap()[..],b"ok\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
        for at in [0,2] {
            assert_eq!(call(16,at),Ok(-14));
            assert_eq!(counts(),[1,0,1,usize::from(at==2)]);
        }
        ''')


def identity(body):
    src = (RUNTIME / "mod.rs").read_text()
    names = (RUNTIME / "identity.rs").read_text()
    names = names[names.index("use std::"):].replace("pub(in crate::subsystems::linux)", "pub(super)")
    space = SPACE.replace("assert_eq!((n,write)", """
        if !write {
            assert_eq!(n,1);
            return Ok((10..=12).contains(&at));
        }
        assert_eq!((n,write)""").replace("pub unsafe fn write", """
    pub fn read(at:usize, buf:&mut[u8])->bool {
        assert!(MEMORY.try_lock().is_err());
        buf[0]=match at { 10=>b'o', 11=>b'k', 12=>0, _=>panic!() };
        true
    }
    pub unsafe fn write""")
    pilot(FRESH_COUNTER + """
    mod platforms {pub mod process {pub fn is_initial_thread()->bool{false}}}
    """ + space + src[src.index("fn write_result("):]
          + "\n"
          + names + "\n}\nfn main(){\n" + body + "\n}")
