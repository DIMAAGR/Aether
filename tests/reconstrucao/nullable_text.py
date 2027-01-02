"""Nullable UTF-16 in account replies and notification channels."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


class NullableText(unittest.TestCase):
    def test_install_source(self):
        android = ROOT / "src/subsystems/android"
        projection = (android / "package/authority/projection.rs").read_text()
        start = projection.index("GET_INSTALLER_PACKAGE_NAME =>", projection.index("let package = self.seen(call.uid, &name)?;"))
        branches = projection[start:projection.index("// COMPONENT_ENABLED_STATE_DEFAULT", start)]
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{android}/binder/wire.rs"] mod wire;
""" + r"""
use wire::Writer;
struct Source {
    initiating_package: Option<String>, originating_package: Option<String>,
    installing_package: Option<String>, update_owner_package: Option<String>, package_source: i32,
}
struct Package { install_source: Source }
const GET_INSTALLER_PACKAGE_NAME:u32=1;
const GET_INSTALL_SOURCE_INFO:u32=2;
fn emit(package:&Package,code:u32)->Vec<u8>{
    let mut reply=Writer::default();
    match code {
""" + branches + r"""
        _ => unreachable!(),
    };
    reply.bytes
}
fn main(){
    let mut package=Package{install_source:Source{
        initiating_package:Some("A".into()), originating_package:None,
        installing_package:Some("💫".into()), update_owner_package:Some("".into()),
        package_source:3,
    }};
    assert_eq!(emit(&package,GET_INSTALLER_PACKAGE_NAME),[2,0,0,0,61,216,171,220,0,0,0,0]);
    assert_eq!(emit(&package,GET_INSTALL_SOURCE_INFO),[
        1,0,0,0, 1,0,0,0,65,0,0,0,
        255,255,255,255, 255,255,255,255,
        2,0,0,0,61,216,171,220,0,0,0,0,
        0,0,0,0,0,0,0,0, 3,0,0,0,
    ]);
    package.install_source.installing_package=None;
    assert_eq!(emit(&package,GET_INSTALLER_PACKAGE_NAME),[255;4]);
    package.install_source.originating_package=Some("x".into());
    assert_eq!(emit(&package,GET_INSTALL_SOURCE_INFO),[
        1,0,0,0, 1,0,0,0,65,0,0,0, 255,255,255,255,
        1,0,0,0,120,0,0,0, 255,255,255,255,
        0,0,0,0,0,0,0,0, 3,0,0,0,
    ]);
}
""")
        self.assertEqual(branches.count(".nullable_string("), 5)
        self.assertNotIn("let opt =", branches)

    def test_bytes(self):
        wire = ROOT / "src/subsystems/android/binder/wire.rs"
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{wire}"] mod wire;
""" + r"""
fn main() {
    let mut writer = wire::Writer { bytes: vec![1, 2, 3, 4] };
    for value in [None, Some(""), Some("A"), Some("🦀"), Some("Ω")] {
        writer.nullable_string(value);
    }
    assert_eq!(writer.bytes, [
        1, 2, 3, 4,
        255, 255, 255, 255,
        0, 0, 0, 0, 0, 0, 0, 0,
        1, 0, 0, 0, 65, 0, 0, 0,
        2, 0, 0, 0, 62, 216, 128, 221, 0, 0, 0, 0,
        1, 0, 0, 0, 169, 3, 0, 0,
    ]);
    let mut reader = wire::Reader::new(&writer.bytes[4..]);
    for value in [None, Some(""), Some("A"), Some("🦀"), Some("Ω")] {
        assert_eq!(reader.nullable_string().unwrap().as_deref(), value);
    }
    assert!(reader.is_empty());
}
""")

    def test_routes(self):
        for name, count in [("accounts", 4), ("channels", 3)]:
            src = ROOT / "src/subsystems/android/facades" / name / "protocol.rs"
            text = src.read_text()
            self.assertNotIn("write_nullable", text)
            self.assertEqual(text.count("reply.nullable_string(") +
                             text.count("writer.nullable_string("), count)
