"""Synthetic interface list. No connection, DNS, host enumeration or guest boot."""
import unittest

from .selecao import ROOT, pilot


class InetStream(unittest.TestCase):
    def test_own_stops_and_releases(self):
        adapter = (ROOT / "src/platforms/macos/inet.rs").read_text()
        owner = (ROOT / "src/subsystems/android/netd/apps/server.rs").read_text()
        own = adapter[adapter.index("/// The addresses of this Mac at one moment"):adapter.index("pub(crate) struct Query")]
        refusal = owner[owner.index("fn refusal("):owner.index("\nfn open(")]
        codes = "\n".join(line.removeprefix("pub(super) ") for line in owner.splitlines()
                          if line.startswith(("pub(super) const ENETUNREACH:", "pub(super) const ECONNREFUSED:")))
        pilot(r"""
use std::{io, net::{IpAddr, SocketAddr}, ptr, sync::atomic::{AtomicPtr, AtomicUsize, Ordering::SeqCst}};
static HEAD: AtomicPtr<libc::ifaddrs> = AtomicPtr::new(ptr::null_mut());
static ACQUIRE: AtomicUsize = AtomicUsize::new(0);
static RELEASE: AtomicUsize = AtomicUsize::new(0);
static VISITS: AtomicUsize = AtomicUsize::new(0);
static ERROR: AtomicUsize = AtomicUsize::new(0);

mod libc {
    use super::*;
    #[allow(non_camel_case_types)]
    pub struct ifaddrs {
        pub ifa_addr: *const Option<SocketAddr>,
        pub ifa_next: *mut ifaddrs,
    }
    pub unsafe fn getifaddrs(list: &mut *mut ifaddrs) -> i32 {
        ACQUIRE.fetch_add(1,SeqCst);
        if ERROR.load(SeqCst) != 0 { return -1; }
        *list = HEAD.load(SeqCst);
        0
    }
    pub unsafe fn freeifaddrs(head: *mut ifaddrs) {
        assert_eq!(head, HEAD.load(SeqCst));
        RELEASE.fetch_add(1,SeqCst);
    }
}
mod inet {
    use super::*;
    fn check(status: i32) -> io::Result<()> {
        if status < 0 { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(()) }
    }
    unsafe fn read_address(raw: *const Option<SocketAddr>) -> Option<SocketAddr> {
        assert_eq!(RELEASE.load(SeqCst),0);
        VISITS.fetch_add(1,SeqCst);
        // The list and every pointed-to entry are owned by attempt until refusal returns.
        if raw.is_null() { None } else { unsafe { *raw } }
    }
""" + own + "\n}\n" + codes + "\n" + refusal + r"""
fn attempt(ip: IpAddr, values: &[Option<SocketAddr>], fail: bool,
           result: Option<i32>, queries: usize) -> usize {
    let mut nodes: Vec<_> = values.iter().map(|value| libc::ifaddrs {
        ifa_addr: value, ifa_next: ptr::null_mut(),
    }).collect();
    let mut head = ptr::null_mut();
    for (i,node) in nodes.iter_mut().enumerate().rev() {
        if i == 0 && values[i].is_none() { node.ifa_addr = ptr::null(); }
        node.ifa_next = head;
        head = ptr::from_mut(node);
    }
    HEAD.store(head, SeqCst);
    ERROR.store(fail as usize, SeqCst);
    assert_eq!(refusal(ip),result);
    HEAD.store(ptr::null_mut(),SeqCst);
    assert_eq!(ACQUIRE.swap(0,SeqCst),queries);
    assert_eq!(RELEASE.swap(0,SeqCst),if fail {0} else {queries});
    VISITS.swap(0,SeqCst)
}

fn main() {
    let v4: IpAddr = "192.0.2.7".parse().unwrap();
    let v6: IpAddr = "2001:db8::7".parse().unwrap();
    let a = Some(SocketAddr::new(v4,1));
    let b = Some(SocketAddr::new(v6,2));
    let hits = [
        attempt("127.0.0.1".parse().unwrap(), &[a,b],false,Some(111),0),
        attempt(v4,&[a,b],true,Some(101),1),
        attempt(v4,&[],false,None,1),
        attempt(v4,&[a,b,a],false,Some(111),1),
        attempt(v4,&[None,b,None,b],false,None,1),
        attempt(v6,&[None,a,None,b,a],false,Some(111),1),
        attempt(v6,&[a,b],false,Some(111),1),
        attempt(v6,&[a],false,None,1),
    ];
    assert_eq!(hits, [0,0,0,1,4,4,2,1]);
}
""")
