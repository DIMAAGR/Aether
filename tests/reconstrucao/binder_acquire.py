"""Preserve per-node Binder acknowledgements and the first transport error."""
import unittest

from .selecao import ROOT, pilot


BINDER = ROOT / "src/subsystems/android/binder"


class BinderAcquire(unittest.TestCase):
    def test_routes(self):
        for path, receiver in (("bridge/outgoing.rs", "self.domain"),
                               ("bridge/mod.rs", "domain"),
                               ("host_service/client.rs", "self.domain")):
            source = (BINDER / path).read_text()
            call = f"{receiver}.acknowledge_acquired(binder, cookie, acquire)?;"
            self.assertEqual(source.count(call), 1, path)
            self.assertNotIn("for kind in [WEAK, STRONG]", source, path)

    def test_order(self):
        source = (BINDER / "domain/connection.rs").read_text()
        signature = "    pub(in super::super) fn acknowledge_acquired("
        self.assertEqual(source.count(signature), 1)
        method = signature + source.split(signature)[1].split("\n    }", 1)[0] + "\n    }"
        refs = (BINDER / "node_refs.rs").read_text()
        bits = "\n".join(s for s in refs.splitlines() if s.startswith("pub(crate) const "))
        pilot(bits + r'''
mod domain {
    pub struct Domain {
        pub sent: std::cell::RefCell<Vec<(u64, u64, u8)>>,
        pub fail: u8,
    }
    mod connection {
        impl super::Domain {
            fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> std::io::Result<()> {
                self.sent.borrow_mut().push((binder, cookie, kind));
                if self.fail == kind {
                    return Err(std::io::Error::from_raw_os_error(70 + i32::from(kind)));
                }
                Ok(())
            }
''' + method + r'''
        }
    }
}
fn main() {
    assert_eq!((WEAK, STRONG), (1, 2));
    for mask in 0..=255u8 {
        for fail in [0, 1, 2] {
            let d = domain::Domain { sent: Default::default(), fail };
            let error = d.acknowledge_acquired(u64::MAX, 0x1_0000_0001, mask)
                .err().map(|e| e.raw_os_error().unwrap());
            let mut expected = match mask & 3 {
                0 => vec![], 1 => vec![1], 2 => vec![2], _ => vec![1, 2],
            };
            if fail == 1 && mask & 1 != 0 { expected.truncate(1); }
            assert_eq!(error, (fail & mask != 0).then_some(70 + i32::from(fail)));
            assert_eq!(d.sent.into_inner(),
                expected.into_iter().map(|k| (u64::MAX, 0x1_0000_0001, k)).collect::<Vec<_>>());
        }
    }
}
''')
