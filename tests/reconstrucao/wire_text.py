"""AET-249. Meter the real Binder text codec with independent UTF-16 fixtures."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


HARNESS = r"""
use std::{
    alloc::{GlobalAlloc, Layout, System},
    io::ErrorKind::{InvalidData, PermissionDenied},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};
const TYPE_FD: u32 = 0x6664_2a85;
use wire::{Reader, Writer};

struct Meter;
static ALLOC: AtomicUsize = AtomicUsize::new(0);
static GROW: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static SYSTEM: Meter = Meter;

// SAFETY: the adapter forwards every request to the same System allocator.
// Counters never allocate or panic and never inspect or retain the pointer.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        GROW.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

// Single-threaded executable. No fixture creation, assertions or logs in f.
fn measured<T>(f: impl FnOnce() -> T) -> (T, (usize, usize)) {
    ALLOC.store(0, Relaxed);
    GROW.store(0, Relaxed);
    let value = std::hint::black_box(f());
    (value, (ALLOC.load(Relaxed), GROW.load(Relaxed)))
}

const VALUES: &[(&str, &[u16])] = &[
    ("", &[]), ("A", &[65]), ("AB", &[65,66]), ("A\0B", &[65,0,66]),
    ("é", &[0xe9]), ("中", &[0x4e2d]), ("🙂", &[0xd83d,0xde42]),
    ("A🙂中", &[65,0xd83d,0xde42,0x4e2d]), ("�", &[0xfffd]),
];
fn body(units: &[u16]) -> Vec<u8> {
    let mut bytes = (units.len() as i32).to_le_bytes().to_vec();
    for unit in units { bytes.extend(unit.to_le_bytes()); }
    bytes.extend([0,0]);
    if units.len() % 2 == 0 { bytes.extend([0,0]); }
    bytes
}
fn header() -> Vec<u8> {
    vec![0,0,0,128, 255,255,255,255, 0x54,0x53,0x59,0x53]
}
fn bad() -> Vec<(Vec<u8>,usize)> {
    let mut wrong_end = body(&[65]);
    wrong_end[7] = 1;
    let mut no_pad = body(&[65,66]);
    no_pad.pop();
    vec![
        (vec![1,0,0],0), ((-2i32).to_le_bytes().to_vec(),4),
        (i32::MAX.to_le_bytes().to_vec(),4), (no_pad,4), (wrong_end,8),
        (body(&[0xd800]),8), (body(&[0xdc00]),8), (body(&[65,0xd800]),12),
        (body(&[65,0xdc00,0xd800]),12),
    ]
}
"""


def codec(main):
    path = ROOT / "src/subsystems/android/binder/wire.rs"
    pilot(f'#[path="{path}"] mod wire;\n' + HARNESS + main)


class WireText(unittest.TestCase):
    def test_shared_interface_header(self):
        source = (ROOT / "src/subsystems/android/binder/wire.rs").read_text()
        self.assertEqual(source.count("self.interface_header()?"), 2)
        self.assertEqual(source.count("self.i32()? as u32 == INTERFACE_HEADER"), 1)

    def test_writer(self):
        codec(r"""
fn main() {
    let mut worst = (0,0);
    for &(value,units) in VALUES {
        let mut expected = header();
        expected.extend(body(units));
        let mut token = Writer::default();
        token.interface(value);
        assert_eq!(token.bytes, expected);
        for reserve in [false,true] {
            let mut out = Writer::default();
            if reserve { out.bytes.reserve(64); }
            out.i32(17);
            let (_, cost) = measured(|| { out.string(value); });
            if reserve { worst = worst.max(cost); }
            let mut bytes = 17i32.to_le_bytes().to_vec();
            bytes.extend(body(units));
            assert_eq!(out.bytes,bytes);
            let mut offsets = Vec::new();
            out.i32(71).handle(&mut offsets,9);
            assert_eq!(offsets,[bytes.len() as u64 + 4]);
            assert_eq!(&out.bytes[bytes.len()..bytes.len()+4], &71i32.to_le_bytes());
        }
    }
    println!("reserved writer allocations and reallocations {worst:?}");
    assert_eq!(worst,(0,0));
}
""")

    def test_reader(self):
        codec(r"""
fn main() {
    let null = (-1i32).to_le_bytes();
    assert_eq!(Reader::new(&null).nullable_string().unwrap(),None);
    assert_eq!(Reader::new(&null).string().unwrap_err().kind(),InvalidData);
    for (data,pos) in bad() {
        let mut r = Reader::new(&data);
        assert_eq!(r.nullable_string().unwrap_err().kind(),InvalidData);
        assert_eq!(r.position(),pos as u64);
    }
    let mut worst = 0;
    let mut ascii = (0,0);
    for &(value,units) in VALUES {
        let mut bytes = vec![99];
        bytes.extend(body(units));
        if units.len()%2 == 0 { *bytes.last_mut().unwrap() = 91; }
        bytes.extend(71i32.to_le_bytes());
        let mut r = Reader::new(&bytes[1..]);
        let (read,cost) = measured(|| r.string());
        assert_eq!(read.unwrap(),value);
        assert_eq!(r.position(),bytes.len() as u64 - 5);
        assert_eq!(r.i32().unwrap(),71);
        assert!(r.is_empty());
        worst = worst.max(cost.0);
        if value.is_ascii() { ascii = ascii.max(cost); }
        println!("reader units {} allocations and reallocations {cost:?}",units.len());
    }
    assert_eq!(ascii,(1,0));
    assert_eq!(worst,1);
}
""")

    def test_interface(self):
        codec(r"""
fn main() {
    for n in 0..12 {
        let bytes = header();
        let mut r = Reader::new(&bytes[..n]);
        assert_eq!(r.interface("A").unwrap_err().kind(),InvalidData);
        assert_eq!(r.position(),if n<8 {0} else {8});
        let mut observed = Reader::new(&bytes[..n]);
        assert_eq!(observed.descriptor().unwrap_err().kind(), InvalidData);
        assert_eq!(observed.position(), r.position());
    }
    let mut wrong = header();
    wrong[8] ^= 1;
    wrong.extend(body(&[0xdc00]));
    let mut r = Reader::new(&wrong);
    assert_eq!(r.interface("A").unwrap_err().kind(),PermissionDenied);
    assert_eq!(r.position(),12);
    let mut observed = Reader::new(&wrong);
    assert_eq!(observed.descriptor().unwrap_err().kind(), InvalidData);
    assert_eq!(observed.position(), 12);
    let mut malformed = bad();
    let mut rejected = (0,0);
    malformed.push(((-1i32).to_le_bytes().to_vec(),4));
    for (tail,pos) in malformed {
        let mut bytes = header();
        bytes.extend(tail);
        for expected in ["Z","�","ZZ",""] {
            let mut r = Reader::new(&bytes);
            let (result,cost) = measured(|| r.interface(expected));
            assert_eq!(result.unwrap_err().kind(),InvalidData);
            rejected = rejected.max(cost);
            assert_eq!(r.position(),12+pos as u64);
        }
    }
    let mut worst = (0,0);
    for &(value,units) in VALUES {
        let mut bytes = header();
        bytes.extend(body(units));
        bytes.extend(71i32.to_le_bytes());
        assert_eq!(Reader::new(&bytes).descriptor().unwrap(),value);
        for expected in [value, "", "A", "AB", "ZZ", "A🙂中"] {
            let mut r = Reader::new(&bytes);
            let (result,cost) = measured(|| r.interface(expected));
            assert_eq!(result.map_err(|e| e.kind()),
                       if value == expected {Ok(())} else {Err(PermissionDenied)});
            assert_eq!(r.i32().unwrap(),71);
            assert!(r.is_empty());
            worst = worst.max(cost);
        }
    }
    println!("interface allocations and reallocations {worst:?}");
    println!("malformed allocations and reallocations {rejected:?}");
    assert_eq!(worst,(0,0));
    assert_eq!(rejected,(0,0));
}
""")
