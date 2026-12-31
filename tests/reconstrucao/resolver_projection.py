"""Connectivity probes must not read the system resolver without a host route."""
import unittest

from .selecao import ROOT, function, pilot


class ResolverProjection(unittest.TestCase):
    def test_link(self):
        path = ROOT / "src/subsystems/android/facades/connectivity/projection.rs"
        link = function(path.read_text(), "host_link").removeprefix("pub(super) ")
        self.assertNotIn("/etc/resolv.conf", link)
        self.assertIn("inet::resolver_config()", link)
        pilot(r"""
use std::net::IpAddr;
struct Link { addresses: Vec<u32>, servers: Vec<IpAddr> }
mod inet {
    use std::cell::RefCell;
    thread_local! {
        static STATE: RefCell<(u32, Vec<char>)> = RefCell::new((0, vec![]));
    }
    pub fn start(mode: u32) {
        STATE.with_borrow_mut(|s| *s = (mode, vec![]));
    }
    pub fn events() -> Vec<char> {
        STATE.with_borrow(|s| s.1.clone())
    }
    pub fn outgoing() -> Vec<u32> {
        STATE.with_borrow_mut(|s| {
            s.1.push('A');
            if s.0 == 0 { vec![] } else { vec![7, 11] }
        })
    }
    pub fn resolver_config() -> std::io::Result<String> {
        STATE.with_borrow_mut(|s| {
            s.1.push('R');
            if s.0 == 1 { return Err(std::io::ErrorKind::PermissionDenied.into()); }
            Ok(concat!(
                "nameserver 127.0.0.1\nnameserver 192.0.2.1  \nnameserver ::1\n",
                "nameserver invalid\nnameserver 2001:db8::9\nnameserver 192.0.2.1\n",
                "search example\nnameserver\t192.0.2.2\n",
            ).into())
        })
    }
}
""" + link + r"""
fn main() {
    inet::start(0);
    assert!(host_link().is_none());
    assert_eq!(inet::events(), ['A']);
    inet::start(1);
    let failed = host_link().unwrap();
    assert_eq!(inet::events(), ['A', 'R']);
    assert_eq!(failed.addresses, [7, 11]);
    assert!(failed.servers.is_empty());
    inet::start(2);
    let ok = host_link().unwrap();
    assert_eq!(inet::events(), ['A', 'R']);
    assert_eq!(ok.addresses, [7, 11]);
    assert_eq!(ok.servers, ["192.0.2.1", "2001:db8::9", "192.0.2.1"].map(|s| s.parse::<IpAddr>().unwrap()));
}
""")
