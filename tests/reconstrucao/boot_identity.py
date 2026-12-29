"""Check the guest ashmem grant with a private, seekable descriptor."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


class BootIdentity(unittest.TestCase):
    def test_file(self):
        src = ROOT / "src/subsystems/linux"
        ashmem = (src / "ashmem.rs").read_text()
        grant = function((src / "mod.rs").read_text().replace(
            "pub fn grant_shared_memory", "fn grant_shared_memory"), "grant_shared_memory")
        constants = ashmem[ashmem.index("const DEVICE:"):ashmem.index("// include/uapi")]
        pilot(FRESH_COUNTER + "\nmod ashmem {\n" + constants +
              function(ashmem, "device_path") + "\n}\n" + grant + r'''
use std::{fs::File, io::{self,ErrorKind::*,Seek}, sync::Mutex};
const ID: &[u8]=b"01234567-89ab-cdef-0123-456789abcdef";
static FILES: Mutex<Files> = Mutex::new(Files{published:0,grants:0,reject:false});
struct Files{published:usize,grants:usize,reject:bool}
impl Files {
    fn publish(&mut self,key:&[u8],mut file:File,_owner:Option<()>)->io::Result<()>{
        assert_eq!(key,b"/proc/sys/kernel/random/boot_id");
        assert_eq!(file.stream_position()?,0);
        self.published+=1;
        if self.reject {return Err(PermissionDenied.into())}
        Ok(())
    }
    fn grant_shared_memory(&mut self,path:Vec<u8>)->io::Result<()>{
        assert_eq!(path,b"/dev/ashmem01234567-89ab-cdef-0123-456789abcdef");
        self.grants+=1;
        Ok(())
    }
}
fn exercise(bytes:&[u8],err:Option<io::ErrorKind>)->usize{
    std::fs::write("boot",bytes).unwrap();
    let file=File::open("boot").unwrap();
    let before=FRESH.load(Relaxed);
    let result=grant_shared_memory(file);
    let n=FRESH.load(Relaxed)-before;
    assert_eq!(result.err().map(|e|e.kind()),err);
    n
}
fn main(){
    // Separate the first lock of the fixture from the allocation billed
    // to each call. A worker has already entered FILES before this grant.
    let start=FRESH.load(Relaxed);
    drop(FILES.lock().unwrap());
    let init=FRESH.load(Relaxed)-start;
    let accepted=[exercise(ID,None),exercise(&[ID,b"\n"].concat(),None)];
    FILES.lock().unwrap().reject=true;
    exercise(ID,Some(PermissionDenied));
    let invalid=[&ID[..35],b"",b"01234567-89ab-cdef-0123-456789abcdeF",
                 &[ID,b"\n\n"].concat(),&[ID,&[1;256]].concat()];
    let refused=invalid.map(|value|exercise(value,Some(InvalidData)));
    let f=FILES.lock().unwrap();
    assert_eq!((f.published,f.grants),(3,2));
    println!("first_lock={init}, accepted={accepted:?}, refused={refused:?}");
    assert_eq!((accepted,refused),([1,1],[0;5]));
}
''')
