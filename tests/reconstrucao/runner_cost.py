"""Exercise admission only up to the ELF parse, with no FFI or guest execution."""
import os
import unittest

from .selecao import ROOT, function, pilot
from .wire_text import HARNESS


SRC = ROOT / "src"
EXEC = SRC / "subsystems/execution"
METER = HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "")


def abi():
    source = (EXEC / "abi.rs").read_text()
    definitions = source[source.index("/// Assinatura fixa"):source.index("/// Invoca uma função")]
    return "use std::fmt;\n" + definitions


class RunnerCost(unittest.TestCase):
    def test_text(self):
        pilot(METER + abi() + r'''
fn main(){
    let cases:&[(&[i64],&str,&str)] = &[
        (&[],"void",""),
        (&[-123],"int64_t","-123"),
        (&[i64::MIN,i64::MAX],"int64_t, int64_t","-9223372036854775808, 9223372036854775807"),
        (&[0,1,2],"int64_t, int64_t, int64_t","0, 1, 2"),
    ];
    let mut worst=(0,0);
    for &(args,params,values) in cases {
        let request=Invocation::Int64(args);
        let (decl,a)=measured(||request.declaration("ação"));
        let (call,b)=measured(||request.render("ação"));
        assert_eq!(decl,format!("int64_t ação({params})"));
        assert_eq!(call,format!("ação({values})"));
        println!("args={} declaration={a:?} render={b:?}",args.len());
        worst=(worst.0.max(a.0).max(b.0),worst.1.max(a.1).max(b.1));
    }
    assert_eq!(worst,(1,0));
}
''')

    def test_order(self):
        source = (EXEC / "runner/mod.rs").read_text()
        entry = source[source.index("pub fn call("):source.index('    writeln!(out, "arquivo:')]
        check = "pub fn check(&self) -> Result<(), ArityError> {"
        assert abi().count(check) == 1
        pilot(abi().replace(check, check + " CHECKS.fetch_add(1,Relaxed);") + r'''
use std::{sync::atomic::{AtomicUsize,Ordering::Relaxed},path::Path,io::Write};
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
const MAX_FILE_SIZE:u64=4;
#[derive(Debug)] enum RunnerError{ Arity(ArityError), TooLarge(u64) }
mod input{
    use super::*;
    pub fn read_limited(_: &Path)->Result<Vec<u8>,RunnerError>{
        assert_eq!(CHECKS.load(Relaxed),1);
        READS.fetch_add(1,Relaxed);
        Ok(vec![1;4])
    }
}
''' + entry + r'''
Ok(bytes.len() as i64)
}
fn main(){
    let mut out=Vec::new();
    let bad=Invocation::Int64(&[1,2,3]);
    let path=Path::new("no-file");
    assert!(matches!(call(path,"f",bad,&mut out),Err(RunnerError::Arity(_))));
    assert_eq!(CHECKS.swap(0,Relaxed),1);
    assert_eq!(READS.load(Relaxed),0);
    assert!(matches!(call_image("x",&[1;5],"f",bad,&mut out),Err(RunnerError::Arity(_))));
    assert_eq!(CHECKS.swap(0,Relaxed),1);
    let ok=Invocation::Int32NoArgs;
    assert!(matches!(call_image("x",&[1;5],"f",ok,&mut out),Err(RunnerError::TooLarge(5))));
    assert_eq!(CHECKS.swap(0,Relaxed),1);
    assert_eq!(call_image("x",&[0;4],"f",ok,&mut out).unwrap(),4);
    assert_eq!(CHECKS.swap(0,Relaxed),1);
    assert_eq!(call(path,"f",ok,&mut out).unwrap(),4);
    assert_eq!(READS.load(Relaxed),1);
    assert_eq!(CHECKS.load(Relaxed),1);
}
''')

    def test_provider(self):
        source = (EXEC / "runner/input.rs").read_text().replace(".metadata()", ".metered()")
        pilot(f"mod libc {{pub const O_NOFOLLOW:i32={os.O_NOFOLLOW}; "
              f"pub const O_NONBLOCK:i32={os.O_NONBLOCK};}}" + r'''
use std::{io, path::Path,fs::{self,File},sync::atomic::{AtomicUsize, Ordering::Relaxed}};
#[derive(Debug)] enum RunnerError{Read(io::Error), Dependency(String), TooLarge(u64)}
mod shared {pub mod algorithms {pub mod digest {pub fn sha256_hex(_: &[u8])->String{"hash".into()}}}}
mod subsystems {pub mod execution {pub mod elf {pub const MAX_FILE_SIZE:u64=4;}}}
static CALLS:AtomicUsize=AtomicUsize::new(0);
static GROW:AtomicUsize=AtomicUsize::new(0);
trait Count {fn metered(&self)->io::Result<fs::Metadata>;}
impl Count for File{
    fn metered(&self)->io::Result<fs::Metadata>{
        CALLS.fetch_add(1,Relaxed);
        let meta=self.metadata()?;
        if GROW.swap(0,Relaxed)==1 {fs::write("lib",b"longer")?}
        Ok(meta)
    }
}
mod input {
    use super::{Count,libc};
''' + source + r'''
}
fn main(){
    use input::*;
    fs::write("lib",b"1234").unwrap();
    std::os::unix::fs::symlink("lib","alias").unwrap();
    let mut out=vec![];
    let dir=Some(Path::new("."));
    for (d,name) in [(None,"lib"),(dir,"alias"),(dir,".")] {
        assert!(matches!(read_provider(d,name,&mut out),Err(RunnerError::Dependency(_))));
    }
    assert!(out.is_empty());
    CALLS.store(0,Relaxed);
    assert_eq!(read_provider(dir,"lib",&mut out).unwrap(),b"1234");
    assert_eq!(out,b"provedor: lib sha256 hash\n");
    let count=CALLS.swap(0,Relaxed);
    assert_eq!(read_limited(Path::new("lib")).unwrap(),b"1234");
    assert_eq!(CALLS.swap(0,Relaxed),1);
    GROW.store(1,Relaxed);
    assert!(matches!(read_provider(dir,"lib",&mut out),Err(RunnerError::TooLarge(_))));
    assert!(matches!(read_limited(Path::new("lib")),Err(RunnerError::TooLarge(6))));
    assert_eq!(count,1);
}
''')

    def test_hosted(self):
        adapter = (SRC / "hosted.rs").read_text()
        exposed = (SRC / "lib.rs").read_text().replace("pub fn append_hex", "fn append_hex")
        digest = (SRC / "shared/algorithms/digest.rs").read_text()
        pilot(METER + """
use std::fmt::Write;
extern crate self as aether;
mod shared {pub mod algorithms {pub mod digest {
""" + function(digest, "append_hex") + "\n}}}\n" + function(exposed, "append_hex")
              + "\n" + function(adapter, "digest_hex") + r'''
fn main(){
    let data: Vec<u8>=(0..=255).collect();
    let (hex,cost)=measured(||digest_hex(&data));
    assert_eq!(hex,"''' + bytes(range(256)).hex() + r'''");
    assert!(digest_hex(&[]).is_empty());
    let (text,hash)=measured(||digest_hex(&data[..32]));
    assert_eq!(text,hex[..64]);
    println!("full={cost:?} digest={hash:?}");
    assert_eq!((cost,hash),((1,0),(1,0)));
}
''')
