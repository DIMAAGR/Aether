"""Inspect private synthetic bytes. No assembly, RX mapping or guest execution."""
import re
import unittest

from .selecao import ROOT, pilot


def inspection():
    source = (ROOT / "src/platforms/macos/thread_pointer/library.rs").read_text()
    source = source[source.index("use std::{"):source.index("/// Pages that the linker")]
    # Keep the selector's pinned test fixture, while simulating only the hash
    # boundary. Nothing in this pilot computes or admits a real executable.
    probe = re.search(r'// Native Probe[^\n]*\n\s*"([a-f0-9]{64})"', source)[1]
    catalog = r'"art 4000 04 10 20\nart 8000 08 11 21\nincomplete 4000 04"'
    first = source.index("include_str!(")
    source = source[:first] + catalog + source[source.index(")", first)+1:]
    at = source.index("{", source.index("fn art_image(")) + 1
    return source[:at] + " CATALOG.fetch_add(1,SeqCst);" + source[at:] + f'''
const PROBE: &str = "{probe}";
''' + r"""
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
const PAGE:usize = 16384;
static CATALOG:AtomicUsize=AtomicUsize::new(0);
static CLASSIFIED:AtomicUsize=AtomicUsize::new(0);
static PAGES:AtomicUsize=AtomicUsize::new(0);
fn page_size()->usize { PAGES.fetch_add(1,SeqCst); PAGE }
fn sha256_hex(bytes:&[u8])->String {
    CLASSIFIED.fetch_add(1,SeqCst);
    assert_eq!(bytes.len(),PAGE+4);
    match bytes[0] {
        1=>"art", 2=>PROBE, 3=>"unknown", 4=>"incomplete",
        5=>"package", 6=>"empty", 7=>"other",
        _=>panic!("unexpected synthetic input"),
    }.to_owned()
}
fn image(id:&str,segments:&[usize])->CodeImage {
    CodeImage {
        digest:id.into(), len:(PAGE+4) as u64, late:None,
        segments:segments.iter().map(|&offset| CodeSegment{offset,size:4,data:0}).collect()
    }
}
fn inspect(tag:u8,offset:usize,foreign:bool)->io::Result<FixedCode>{
    let mut bytes=vec![0;PAGE+4];
    bytes[0]=tag;
    // Data only, using the same refusal pattern as the frozen unit contract.
    if foreign {
        let position=if tag==2 { 0x25c } else { PAGE };
        bytes[position..position+4].copy_from_slice(&0xd400_1001u32.to_le_bytes());
    }
    std::fs::write("fixture.bin",bytes).unwrap();
    PAGES.store(0,SeqCst);
    CATALOG.store(0,SeqCst);
    CLASSIFIED.store(0,SeqCst);
    let result=inspect_fixed_code(&File::open("fixture.bin")?,offset,PAGE);
    assert_eq!(CLASSIFIED.load(SeqCst),1);
    result
}
fn kind(result:io::Result<FixedCode>)->io::ErrorKind { result.err().unwrap().kind() }
"""


class ThreadPointer(unittest.TestCase):
    def test_catalog_once(self):
        pilot(inspection() + r"""
fn main() {
    use io::ErrorKind::*;
    admit_package_code(vec![image("art",&[0]),image(PROBE,&[PAGE])]).unwrap();
    assert_eq!(art_relro("art"),Some(0x10..0x20));
    assert!(art_relro("incomplete").is_none());
    let lookup=|tag,offset,foreign| {
        let answer=inspect(tag,offset,foreign);
        assert_eq!(CATALOG.load(SeqCst),1,"tag {tag}");
        answer
    };
    let art=lookup(1,PAGE,false).unwrap();
    assert_eq!(art.text,0..4);
    assert_eq!(art.payload,vec![0;PAGE]);
    assert_eq!(art.data,0);
    assert_eq!(art.hash,"art");
    assert_eq!(kind(lookup(1,0,false)),Other);
    // Only check package classification here. Publication is never reached.
    assert!(lookup(1,PAGE,true).is_ok());
    assert_eq!(lookup(2,0,false).unwrap().text,0x25c..0x264);
    assert_eq!(kind(lookup(2,0,true)),PermissionDenied);
    assert_eq!(kind(lookup(3,0,false)),Other);
    assert_eq!(kind(lookup(4,PAGE,false)),Other);
    assert_eq!(lookup(1,PAGE,false).unwrap().hash,"art");
}
""")

    def test_segment_pages(self):
        pilot(inspection() + r"""
fn main() {
    use io::ErrorKind::*;
    let mut images:Vec<_>=(0..40).map(|n|image(&format!("unrelated-{n}"),&[PAGE])).collect();
    images.push(image("package",&[0]));
    images.push(image("empty",&[]));
    images.push(image("other",&[0]));
    admit_package_code(images).unwrap();
    assert_eq!(kind(inspect(5,PAGE,false)),Other);
    admit_neighbor_code(image("package",&[PAGE])).unwrap();
    let selected=inspect(5,PAGE,false).unwrap();
    assert_eq!(selected.hash,"package");
    assert_eq!(selected.text,0..4);
    assert_eq!(selected.payload.len(),PAGE);
    // Two digest matches (the first has the wrong page), one fixed_code check.
    assert_eq!(PAGES.load(SeqCst),3);
    assert_eq!(kind(inspect(5,PAGE,true)),PermissionDenied);
    assert_eq!(kind(inspect(6,PAGE,false)),PermissionDenied);
    assert_eq!(kind(inspect(7,PAGE,false)),Other);
    assert_eq!(kind(inspect(3,PAGE,false)),Other);
    assert_eq!(PAGES.load(SeqCst),0);
}
""")
