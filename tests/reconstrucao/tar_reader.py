"""Controlled archive bodies, no external archive tool or application data."""
import unittest

from .selecao import ROOT, pilot
from .wire_text import HARNESS


def archive(body):
    path = ROOT / "src/shared/codecs"
    source = (path / "tar.rs").read_text().split("#[cfg(test)]")[0]
    skip, tail = source.split("    /// `None` after the two blocks")
    marker = "let mut buffer = [0; 8 * 1024];"
    assert skip.count(marker) == 1
    skip = skip.replace(marker, "crate::DISCARD.fetch_add(1,crate::Relaxed); " + marker)
    pilot(HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "") +
          f'#[path="{path}/entry_path.rs"] mod entry_path;\nmod tar {{\n' +
          skip + "    /// `None` after the two blocks" + tail + r"""
}
use std::io::{Read, ErrorKind::*};
use tar::TarReader;
static DISCARD: AtomicUsize = AtomicUsize::new(0);

fn add(data:&mut Vec<u8>, kind:u8, name:&str, prefix:&str, bytes:&[u8]) {
    let mut block = [0u8; 512];
    block[..name.len()].copy_from_slice(name.as_bytes());
    block[124..135].copy_from_slice(format!("{:011o}",bytes.len()).as_bytes());
    block[156]=kind;
    block[257..263].copy_from_slice(b"ustar\0");
    block[345..345+prefix.len()].copy_from_slice(prefix.as_bytes());
    block[148..156].fill(b' ');
    let sum:u32=block.iter().map(|&b| b as u32).sum();
    block[148..154].copy_from_slice(format!("{sum:06o}").as_bytes());
    data.extend(block);
    data.extend(bytes);
    data.resize(data.len().next_multiple_of(512),0);
}

fn main() {
""" + body + "\n}")


class TarReaderTests(unittest.TestCase):
    def test_names(self):
        archive(r'''
let mut data=vec![];
add(&mut data,b'0',"a","",b"");
add(&mut data,b'5',"é/","dir",b"");
add(&mut data,b'L',"x","",b"part/long\0ignored");
add(&mut data,b'0',"fake","",b"");
add(&mut data,b'x',"x","",b"15 path=dir/ab\n");
add(&mut data,b'0',"fake","",b"");
data.extend([0;1024]);
let mut tar=TarReader::new(&data[..],6);
let mut counts=vec![];
for (path,dir) in [("a",false),("dir/é",true),("part/long",false),("dir/ab",false)] {
    let (entry,cost)=measured(||tar.next_entry().unwrap().unwrap());
    assert_eq!((entry.path.as_str(),entry.directory),(path,dir));
    counts.push(cost.0);
}
assert!(tar.next_entry().unwrap().is_none());
for (kind,path,reason) in [(b'0',"../a",InvalidInput),(b'2',"a",InvalidInput),
                           (b'5',"d//",InvalidInput),(b'S',"a",Unsupported)] {
    let mut data=vec![];
    add(&mut data,kind,path,"",b"");
    assert_eq!(TarReader::new(&data[..],1).next_entry().unwrap_err().kind(),reason);
}
eprintln!("allocations={counts:?}");
assert_eq!(counts,[1,1,1,2]);
''')

    def test_skip(self):
        archive(r'''
let mut data=vec![];
add(&mut data,b'5',"dir/","",b"");
add(&mut data,b'0',"first","",b"123");
add(&mut data,b'0',"last","",b"x");
data.extend([0;1024]);
let mut tar=TarReader::new(&data[..],3);
for name in ["dir","first","last"] {
    assert_eq!(tar.next_entry().unwrap().unwrap().path,name);
    if name=="first" { let mut b=[0]; tar.read_exact(&mut b).unwrap(); assert_eq!(b,[b'1']); }
}
assert!(tar.next_entry().unwrap().is_none());
assert!(tar.next_entry().unwrap().is_none());
let skips=DISCARD.swap(0,Relaxed);
let mut cut=TarReader::new(&data[..1025],2);
cut.next_entry().unwrap();
cut.next_entry().unwrap();
assert_eq!(cut.next_entry().unwrap_err().kind(),UnexpectedEof);
data[0]^=1;
assert_eq!(TarReader::new(&data[..],3).next_entry().unwrap_err().kind(),InvalidData);
eprintln!("discard setup={skips}");
assert_eq!(skips,2);
''')
# The distribution API is separate from the generic tar codec.
class DistributionTests(unittest.TestCase):
    def test_copy(self):
        pilot(distribution() + r"""
struct Distribution(Vec<(&'static str,&'static [u8])>);
impl Distribution {
    fn walk(&self, _: &Component,
            mut visit: impl FnMut(&str,u64,&mut dyn Read)->Result<(),GappsError>)
        -> Result<(),GappsError> {
        for &(path,mut data) in &self.0 {
            visit(path,data.len() as u64,&mut data)?;
        }
        Ok(())
    }
""" + method("snapshot", "    pub fn copy(", "    /// Everything") + r"""
}
fn main(){
    let part=Component{name:"unit".into(),group:String::new(),compressed:0,entry:String::new()};
    let mut out=vec![];
    let mut dist=Distribution(vec![("a",b"first"),("b",b"other")]);
    assert_eq!(dist.copy(&part,"z",&mut out).unwrap_err().kind,ErrorKind::Unknown);
    assert_eq!(dist.copy(&part,"a",&mut out).unwrap(),5);
    assert_eq!(out,b"first");
    for second in [b"first".as_slice(),b"second"] {
        out.clear();
        dist.0.truncate(2);
        dist.0.push(("a",second));
        assert_eq!(dist.copy(&part,"a",&mut out).unwrap_err().kind,ErrorKind::Conflict);
        eprintln!("written={}",out.len());
        assert_eq!(out,b"first");
    }
}
""")

    def test_stamp(self):
        src = distribution() + method("archive", "impl Stamp {", "impl Distribution {") + r"""
struct Distribution;
impl Distribution {
""" + method("archive", "    pub fn open(", "        let zip = ZipFile::open") + r"""
        let _=stamp;
        Ok(Distribution)
    }
}
fn main(){
    assert_eq!(Distribution::open(File::open(".").unwrap()).err().unwrap().kind,ErrorKind::Unknown);
    SAMPLES.store(0,Relaxed);
    Distribution::open(File::open("pilot.rs").unwrap()).unwrap();
    let calls=SAMPLES.load(Relaxed);
    eprintln!("samples before zip={calls}");
    assert_eq!(calls,1);
}
"""
        pilot(src.replace("file.metadata()?", "{ SAMPLES.fetch_add(1,Relaxed); file.metadata()? }"))


def method(module, first, end):
    src = (ROOT / f"src/subsystems/android/package/gapps/{module}.rs").read_text()
    return src[src.index(first):src.index(end, src.index(first))]


def distribution():
    return """
use std::{io::{self,Read},fs::{self,File},fmt,os::unix::fs::MetadataExt,
          sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static SAMPLES: AtomicUsize=AtomicUsize::new(0);
""" + method("mod", "#[derive(Clone, Copy, Debug, PartialEq, Eq)]", "/// A recognized package")
