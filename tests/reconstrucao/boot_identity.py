"""Check the guest ashmem grant with a private, seekable descriptor."""
import textwrap
import unittest

from .allocations import FRESH_COUNTER
from .shared_hex import hex_module
from .selecao import ROOT, function, pilot

class BootIdentity(unittest.TestCase):
    def test_region_identifiers(self):
        ashmem = (ROOT / "src/subsystems/linux/ashmem.rs").read_text()
        foundation = (ROOT / "src/core/foundation/identity.rs").read_text()
        self.assertNotIn("uuid_text", foundation)
        self.assertNotIn("hex_text", foundation)
        self.assertNotIn("core::foundation", ashmem)
        constants = ashmem[ashmem.index("const SETTINGS_BYTES:"):ashmem.index("fn settings_array(")]
        methods = textwrap.dedent(ashmem[ashmem.index("    pub(super) fn profile("):
                                         ashmem.index("    pub(super) fn received_profile(")])
        pilot(FRESH_COUNTER + hex_module() + constants + function(ashmem, "uuid_text")
              + "\n" + function(ashmem, "settings_array") + r'''
use std::{fs::File, sync::Arc};
struct Region { name: Vec<u8>, size: u64, allowed: u64, memory: Option<Arc<File>> }
impl Region {
    fn state(&self) -> &Self { self }
''' + function(methods, "profile").replace("pub(super) fn", "fn") + r'''
}
fn main() {
    let id = *b"01234567-89ab-4def-8123-456789abcdef";
    assert!(settings_array(&id, 4096));
    assert!(!settings_array(&id, 4095));
    assert!(!settings_array(&id[..35], 4096));
    for (at, byte) in [(8,b'a'), (13,b'0'), (14,b'5'), (18,b'1'), (19,b'7'),
                       (19,b'c'), (23,b'a'), (24,b'-'), (35,b'F'), (35,255)] {
        let mut invalid = id;
        invalid[at] = byte;
        assert!(!settings_array(&invalid, 4096));
    }
    let mut region = Region { name: Vec::new(), size: 584, allowed: 3,
                              memory: Some(Arc::new(File::open("pilot.rs").unwrap())) };
    for (pid, want) in [("",None),("0",None),("01",None),("+1",None),("-1",None),
                        ("1 ",None),("4294967296",None),("1",Some(1)),("4294967295",Some(u32::MAX))] {
        region.name = format!("GFXStats-{pid}").into_bytes();
        assert_eq!(region.profile().map(|pair| pair.0), want);
    }
    let start = FRESH.load(Relaxed);
    assert_eq!(region.profile().unwrap().0, u32::MAX);
    let count = FRESH.load(Relaxed) - start;
    println!("profile fresh={count}");
    assert_eq!(count, 0);
}
''')

    def test_file(self):
        src = ROOT / "src/subsystems/linux"
        ashmem = (src / "ashmem.rs").read_text()
        grant = function((src / "mod.rs").read_text().replace(
            "pub fn grant_shared_memory", "fn grant_shared_memory"), "grant_shared_memory")
        constants = ashmem[ashmem.index("const DEVICE:"):ashmem.index("// include/uapi")]
        pilot(FRESH_COUNTER + hex_module() + "\nmod ashmem {\n" + constants +
              function(ashmem, "uuid_text") + "\n" +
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
