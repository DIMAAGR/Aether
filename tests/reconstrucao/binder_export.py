"""Flatten local Binder references without changing field order or registration flags."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT, function


ANDROID = ROOT / "src/subsystems/android"
SERVICE = ANDROID / "binder/host_service"
CONTRACT = (SERVICE / "contract.rs").read_text()
REGISTRATION = (SERVICE / "registration.rs").read_text()


def local_binder(source):
    return function(source, "write_local_binder").replace("pub(super) ", "") + "\n"


class BinderExport(unittest.TestCase):
    def test_service_request(self):
        remote = REGISTRATION[REGISTRATION.index("    pub(super) fn remote_registration("):]
        remote = remote.split("\n    }", 1)[0].replace("pub(super) ", "") + "\n}"
        prefix = function(CONTRACT, "service_request")
        pilot(f'#[path="{ANDROID}/binder/wire.rs"] mod wire;\n' + r"""
use wire::{Reader, Writer};
use crate::core::constants::android::binder::TYPE_FD;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
mod contract { use super::*;
""" + prefix + "\n}\n" + remote + r"""
fn main() {
    for name in ["", "artd", "relógio", "🖼.service"] {
        let (request, offsets) = remote_registration(name, 17);
        let mut reader = Reader::with_objects(&request.bytes, &offsets);
        reader.interface(SERVICE_MANAGER_DESCRIPTOR).unwrap();
        assert_eq!(reader.string().unwrap(), name);
        assert_eq!(offsets, [reader.position()]);
        assert_eq!(reader.handle().unwrap(), 17);
        assert!(reader.is_empty());
    }
}
""")
        for file, count in [("client", 1), ("registration", 3), ("artd", 1)]:
            source = (SERVICE / f"{file}.rs").read_text()
            self.assertEqual(source.count("contract::service_request("), count)
            self.assertNotIn("SERVICE_MANAGER_DESCRIPTOR", source)

    def test_encoding(self):
        stability = CONTRACT[CONTRACT.index("pub(crate) enum Stability"):CONTRACT.index("/// What a service does")]
        methods = REGISTRATION[REGISTRATION.index("    pub(crate) fn add_service("):].split("\n    }", 1)[0]
        emitter = (local_binder(CONTRACT)
                   + "mod contract { use super::{Writer, SERVICE_MANAGER_DESCRIPTOR}; "
                   + "pub(super) use super::write_local_binder; "
                   + function(CONTRACT, "service_request") + "\n}")
        pilot(f'#[path="{ANDROID}/binder/wire.rs"] mod wire;\n' + stability + emitter
              + function(CONTRACT, "push_stable_binder") + r'''
use std::io;
use std::cell::RefCell;
use wire::{Reader, Writer};
use crate::core::constants::android::binder::{TYPE_FD, TYPE_BINDER};
const SERVICE_MANAGER_DESCRIPTOR: &str = "fixture.Manager";
struct HostService(RefCell<Option<(Writer, Vec<u64>)>>);
impl HostService {
    fn register_object(&self, request: Writer, offsets: Vec<u64>) -> io::Result<()> {
        *self.0.borrow_mut() = Some((request, offsets));
        Ok(())
    }
''' + methods + r'''
    }
}
fn check(bytes: &[u8], flags: i32, node: u64, stability: i32) {
    let mut fields = 0x73622a85u32.to_le_bytes().to_vec();
    fields.extend(flags.to_le_bytes());
    fields.extend(node.to_le_bytes());
    fields.extend(node.to_le_bytes());
    fields.extend(stability.to_le_bytes());
    assert_eq!(bytes, fields);
}
fn main() {
    use crate::core::constants::android::binder::{
        FLAT_BINDER_FLAG_TXN_SECURITY_CTX, FLAT_BINDER_FLAG_ACCEPTS_FDS,
    };
    assert_eq!(FLAT_BINDER_FLAG_TXN_SECURITY_CTX, 0x1000);
    assert_eq!(FLAT_BINDER_FLAG_ACCEPTS_FDS, 0x100);
    assert_eq!(FLAT_BINDER_FLAG_TXN_SECURITY_CTX | FLAT_BINDER_FLAG_ACCEPTS_FDS, 0x1100);
    for node in [1, u64::MAX] {
        let mut w=Writer::default();
        w.i32(-1);
        let mut offsets = vec![0];
        push_stable_binder(&mut w, &mut offsets, node, Stability::System);
        push_stable_binder(&mut w, &mut offsets, node, Stability::Vintf);
        assert_eq!(offsets, [0,4,32]);
        check(&w.bytes[4..32], 0x1000, node, 12);
        check(&w.bytes[32..], 0x1000, node, 63);
        for flags in [0,0x1000,0x100,0x1100] {
            let service=HostService(RefCell::new(None));
            service.add_service("test",node,Stability::Vintf,flags).unwrap();
            let (request,listed)=service.0.into_inner().unwrap();
            let mut r=Reader::new(&request.bytes);
            r.interface(SERVICE_MANAGER_DESCRIPTOR).unwrap();
            assert_eq!(r.string().unwrap(), "test");
            assert_eq!(listed,[r.position()]);
            check(r.rest(),flags,node,63);
        }
    }
}
''')

    def test_routes(self):
        self.assertEqual(CONTRACT.count("fn write_local_binder("), 1)
        self.assertIn("write_local_binder(", function(CONTRACT, "push_stable_binder"))
        self.assertIn("contract::write_local_binder(", REGISTRATION)
        for name, count in (("binder/host_service/contract.rs", 1),
                            ("binder/host_service/registration.rs", 1),
                            ("binder/context_transport/endpoint.rs", 1),
                            ("netd/resolver.rs", 1), ("activity/authority/opening.rs", 6),
                            ("audio/mod.rs", 1), ("keystore/mod.rs", 1),
                            ("display/surface_flinger/endpoint.rs", 1)):
            source = (ANDROID / name).read_text()
            uses = [line for line in source.splitlines() if not line.strip().startswith("use ")]
            self.assertEqual(sum("FLAT_BINDER_FLAG_TXN_SECURITY_CTX" in line for line in uses), count, name)
            self.assertNotIn("0x1000", source)
        self.assertIn("FLAT_BINDER_FLAG_TXN_SECURITY_CTX | FLAT_BINDER_FLAG_ACCEPTS_FDS", source)
        self.assertNotIn("0x1100", source)
