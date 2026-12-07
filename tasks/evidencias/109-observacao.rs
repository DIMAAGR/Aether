use super::{AddressSpace, ImagePage, ImagePurpose, PAGE_SIZE, procfs::Node};
use crate::platforms::memory::{Protection, Reservation};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::hint::black_box;
use std::time::Instant;

struct Counting;
static COUNT: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOCATOR: Counting = Counting;
// This executable runs only the named local measurement. Forward each operation
// unchanged to System and count allocation requests (including reallocations).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr,layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size:usize) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr,layout,size) }
    }
    unsafe fn alloc_zeroed(&self, layout:Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
}
#[test]
fn snapshot() {
    for pages in [1, 64, 1024] {
        let size = pages*PAGE_SIZE;
        let mut stack=Reservation::new(size).unwrap();
        stack.load(0..size,0,&vec![1u8;size],Protection::ReadWrite).unwrap();
        let base=stack.base();
        let mut s=AddressSpace::new();
        s.publish_image((0..pages).map(|n| ImagePage {address:base+n*PAGE_SIZE,purpose:ImagePurpose::Stack,bss:false,image:None}).collect()).unwrap();
        s.set_initial_sp(base+16).unwrap();
        for (name,node) in [("maps",Node::Maps),("stat",Node::Stat),("status",Node::Status),("smaps_rollup",Node::SmapsRollup)] {
            let expected=node.render(&mut s).unwrap();
            let alloc=COUNT.load(Relaxed);
            let bytes=node.render(&mut s).unwrap();
            let num=COUNT.load(Relaxed)-alloc;
            assert_eq!(expected,bytes);
            let count=64; let start=Instant::now();
            for _ in 0..count {
                black_box(node.render(black_box(&mut s)).unwrap());
            }
            let ns=start.elapsed().as_nanos();
            let hex=bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
            println!("SNAP {pages} {name} {:x} {} {num} {ns} {count} {hex}",base,std::process::id());
        }
    }
}
