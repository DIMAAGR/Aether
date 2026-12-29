"""Admission of small guest writes. Inert pages, no Mach call and no live guest."""
import os
from pathlib import Path
import re
import subprocess
import unittest

from .selecao import ROOT, function, pilot

LINUX = Path(os.environ.get("AETHER_LINUX_COPY", ROOT / "src/subsystems/linux"))
MEMORY = LINUX / "memory"


def method(source, name):
    return re.search(r"^    (?:pub\(super\) )?fn " + name + r"\(.*?^    }", source, re.M | re.S)[0].replace("pub(super) ", "")


def fixture(case, eager=False):
    access = (MEMORY / "access.rs").read_text()
    write = access[access.index("pub(in crate::subsystems::linux) fn write_control("):]
    write = write[:write.index("\n}\n") + 3].replace("pub(in crate::subsystems::linux) ", "")
    if eager:
        # Mutant: admit and copy page by page, as a stream would.
        body = "space.accessible(at, bytes.len(), true)?"
        assert write.count(body) == 1
        write = write.replace(body, """{
        let first = bytes.len().min(PAGE_SIZE - at % PAGE_SIZE);
        let head = space.accessible(at, first, true)?;
        head && unsafe { copy::write(at, &bytes[..first]) }
            && space.accessible(at + first, bytes.len() - first, true)?
    }""")
    root = (MEMORY / "mod.rs").read_text()
    space = "\n".join(method(root, name) for name in ("accessible", "mapping_at", "owns_page"))
    return r"""
use std::{ops::Range,sync::Mutex,io};
const PAGE_SIZE:usize=16384;
#[derive(Clone,Copy,Debug,PartialEq)]
struct Pending(&'static str);
fn host(_:io::Error)->Pending {Pending("host")}
struct Mapping {range:Range<usize>}
struct ImagePage {address:usize}
struct AddressSpace {owned:Vec<Mapping>,image:Vec<ImagePage>}
#[derive(Clone,Copy)]
enum Page {Writable,ReadOnly,Hole,Refused}
struct P {read:bool,write:bool}
struct Host {pages:[Page;2],bytes:Vec<u8>,events:Vec<String>,fails_after:Option<usize>}
static HOST:Mutex<Host>=Mutex::new(Host{pages:[Page::Writable;2],bytes:Vec::new(),
    events:Vec::new(),fails_after:None});
static SPACE:Mutex<AddressSpace>=Mutex::new(AddressSpace{owned:Vec::new(),image:Vec::new()});
fn protection_at(at:usize)->io::Result<Option<P>> {
    let mut h=HOST.lock().unwrap();
    h.events.push(format!("query {}",at/PAGE_SIZE));
    match h.pages[at/PAGE_SIZE-1] {
        Page::Writable=>Ok(Some(P{read:true,write:true})),
        Page::ReadOnly=>Ok(Some(P{read:true,write:false})),
        Page::Hole=>Ok(None),
        Page::Refused=>Err(io::ErrorKind::PermissionDenied.into()),
    }
}
mod copy {
    use super::*;
    pub unsafe fn write(at:usize,src:&[u8])->bool {
        assert!(SPACE.try_lock().is_err(),"SPACE released before the copy");
        let mut h=HOST.lock().unwrap();
        h.events.push(format!("write {}",src.len()));
        let done=h.fails_after.unwrap_or(src.len());
        let from=at-PAGE_SIZE;
        h.bytes[from..from+done].copy_from_slice(&src[..done]);
        done==src.len()
    }
}
impl AddressSpace {
""" + space + "\n}\n" + write + r"""
fn attempt(pages:[Page;2],fails_after:Option<usize>)->(Result<bool,Pending>,Vec<String>,Vec<u8>) {
    *SPACE.lock().unwrap()=AddressSpace{
        owned:vec![Mapping{range:PAGE_SIZE..3*PAGE_SIZE}],image:Vec::new()};
    {
        let mut h=HOST.lock().unwrap();
        h.pages=pages; h.fails_after=fails_after;
        h.bytes=vec![0xaa;2*PAGE_SIZE]; h.events.clear();
    }
    let result=write_control(2*PAGE_SIZE-2,&[1,2,3,4]);
    assert!(SPACE.try_lock().is_ok());
    let h=HOST.lock().unwrap();
    (result,h.events.clone(),h.bytes[PAGE_SIZE-3..PAGE_SIZE+3].to_vec())
}
fn main(){
""" + case + "\n}\n"


PENDING = r"""
    for pages in [[Page::Writable,Page::Refused],[Page::Refused,Page::Writable]] {
        let (result,events,bytes)=attempt(pages,None);
        assert_eq!(result,Err(Pending("host")));
        assert!(events.iter().all(|e|e.starts_with("query")),"write before admission: {events:?}");
        assert_eq!(bytes,[0xaa;6]);
    }
"""


class GuestWrites(unittest.TestCase):
    def test_pending_before_write(self):
        pilot(fixture(PENDING))

    def test_eager_mutant_is_caught(self):
        with self.assertRaises(subprocess.CalledProcessError) as caught:
            pilot(fixture(PENDING, eager=True))
        # The mutant must compile and fail in the pilot, not in rustc.
        self.assertEqual(caught.exception.cmd, ["./pilot"])

    def test_denied_page(self):
        pilot(fixture(r"""
    for second in [Page::ReadOnly,Page::Hole] {
        let (result,events,bytes)=attempt([Page::Writable,second],None);
        assert_eq!(result,Ok(false));
        assert_eq!(events,["query 1","query 2"]);
        assert_eq!(bytes,[0xaa;6]);
    }
    let (result,events,bytes)=attempt([Page::Writable;2],None);
    assert_eq!(result,Ok(true));
    assert_eq!(events,["query 1","query 2","write 4"]);
    assert_eq!(bytes,[0xaa,1,2,3,4,0xaa]);
"""))

    def test_native_failure_keeps_prefix(self):
        # Documented limit: once Mach started, there is no rollback or retry.
        pilot(fixture(r"""
    let (result,events,bytes)=attempt([Page::Writable;2],Some(2));
    assert_eq!(result,Ok(false));
    assert_eq!(events,["query 1","query 2","write 4"]);
    assert_eq!(bytes,[0xaa,1,2,0xaa,0xaa,0xaa]);
"""))

    def test_one_writer(self):
        """The answers of the metadata calls share the admitted write."""
        source = (LINUX / "file_syscalls/metadata.rs").read_text()
        body = "".join(function(source, name) for name in
                       ("copy_attribute", "write_filesystem", "write_stat_bytes"))
        pilot(fixture(r"""
    attempt([Page::Writable;2],None);
    let at=2*PAGE_SIZE-2;
    let fresh=|pages|{let mut h=HOST.lock().unwrap();h.pages=pages;h.events.clear();};
    assert_eq!(copy_attribute(at,0,b"label"),Ok(5));
    assert_eq!(copy_attribute(at,4,b"label"),Ok(-34));
    fresh([Page::Writable;2]);
    assert_eq!(copy_attribute(at,5,b"label"),Ok(5));
    assert_eq!(write_filesystem(at,&[7;120]),Ok(0));
    assert_eq!(write_stat_bytes(&[8;128],at),Ok(0));
    assert_eq!(HOST.lock().unwrap().events,["query 1","query 2","write 5","query 1","query 2","write 120",
        "query 1","query 2","write 128"]);
    fresh([Page::Writable,Page::Hole]);
    assert_eq!((copy_attribute(at,5,b"label"),write_filesystem(at,&[7;120]),write_stat_bytes(&[8;128],at)),
        (Ok(-14),Ok(-14),Ok(-14)));
    fresh([Page::Writable,Page::Refused]);
    assert_eq!(write_stat_bytes(&[8;128],at),Err(Pending("host")));
    assert!(HOST.lock().unwrap().events.iter().all(|e|e.starts_with("query")));
""").replace("fn attempt(", "const EFAULT:i64=14;\n" + body + "\nfn attempt("))
        # Each private copy of this write would need its own proof of the limit.
        self.assertNotIn("unsafe", source)
