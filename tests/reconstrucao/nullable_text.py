"""Nullable UTF-16 fields in Android Binder replies."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


class NullableText(unittest.TestCase):
    def test_list_counts(self):
        android = ROOT / "src/subsystems/android"
        authority = android / "activity/authority"
        installer = (authority / "package_installer/protocol.rs").read_text()
        start = installer.index("let whitelisted_restricted_permissions =")
        field = installer[start:installer.index("let auto_revoke_permissions_mode", start)]
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{android}/binder/wire.rs"] mod wire;
""" + r"""
use std::io::{self,ErrorKind::InvalidData};
use wire::Reader;
fn malformed(e:io::Error)->io::Error { e }
fn permissions(request:&mut Reader)->io::Result<Option<Vec<String>>>{
""" + field + r"""
    Ok(whitelisted_restricted_permissions)
}
fn main(){
    for n in [-1_i32,0,1,128,129] {
        let mut bytes=n.to_le_bytes().to_vec();
        for _ in 0..n {bytes.extend([1,0,0,0,65,0,0,0]);}
        bytes.extend(71_i32.to_le_bytes());
        let mut r=Reader::new(&bytes);
        let optional=r.nullable_list(None,Reader::string).unwrap();
        assert_eq!(optional.as_ref().map(Vec::len),usize::try_from(n).ok());
        assert_eq!(r.i32().unwrap(),71);
        let mut r=Reader::new(&bytes);
        if n>128 {
            assert_eq!(permissions(&mut r).unwrap_err().kind(),InvalidData);
            assert_eq!(r.rest(),&bytes[4..]);
        } else {
            assert_eq!(permissions(&mut r).unwrap(),optional);
            assert_eq!(r.i32().unwrap(),71);
        }
        let required=Reader::new(&bytes).list(Reader::string);
        if n<0 {assert_eq!(required.unwrap_err().kind(),InvalidData);}
        else {assert_eq!(required.unwrap(),vec!["A";n as usize]);}
    }
    for n in [-2_i32,2,i32::MAX] {
        let mut bytes=n.to_le_bytes().to_vec();
        bytes.extend(1_i32.to_le_bytes());
        let mut r=Reader::new(&bytes);
        let result=r.nullable_list(None,|_|->io::Result<i32>{panic!("item before count check")});
        assert_eq!(result.unwrap_err().kind(),InvalidData);
    }
    for len in 0..4 {
        let mut r=Reader::new(&[0;4][..len]);
        assert!(permissions(&mut r).is_err());
        assert_eq!(r.position(),0);
        assert!(r.nullable_list(None,Reader::string).is_err());
        assert_eq!(r.position(),0);
    }
    let mut negative=Reader::new(&[254,255,255,255]);
    assert_eq!(permissions(&mut negative).unwrap_err().kind(),InvalidData);
    assert_eq!(negative.position(),4);
    let short=[2,0,0,0,0,0,0,0];
    let mut r=Reader::new(&short);
    assert!(r.nullable_list(None,Reader::string).is_err());
    assert_eq!(r.position(),4);
    let mut r=Reader::new(&short);
    assert!(permissions(&mut r).is_err());
    assert_eq!(r.position(),8);
    // A null list and a present list containing a null string are distinct.
    let bytes=[1,0,0,0,255,255,255,255];
    assert_eq!(permissions(&mut Reader::new(&bytes)).unwrap_err().kind(),InvalidData);
    assert_eq!(Reader::new(&bytes).list(Reader::nullable_string).unwrap(),[None]);
}
""")
        self.assertNotIn("fn read_string_list(", installer)
        accounts = (authority / "accounts/protocol.rs").read_text()
        self.assertNotIn("fn strings(", accounts)

    def test_reply_fields(self):
        android = ROOT / "src/subsystems/android"
        authority = android / "activity/authority"
        network = android / "facades/connectivity"

        def section(path, start, end):
            src = path.read_text()
            at = src.index(start)
            return src[at:src.index(end, at)]

        caller = section(authority / "requests.rs", "match (code, package, class) {", "\n                    }")
        media = section(authority / "media/cursor.rs", "GET_TYPE => {", "DELETE => {")
        fields = section(network / "mod.rs", "pub(crate) struct Capabilities {", "\n}")
        write = section(network / "projection.rs", "fn write(&self, w: &mut Writer, uid:", "\n    }")
        pilot(f"""
use crate::core::constants::android::binder::TYPE_FD;
#[path="{android}/binder/wire.rs"] mod wire;
""" + r"""
use wire::Writer;
const UID_RANGE:&str="android.net.UidRange";
const INVALID_UID:i32=-1;
const GET_TYPE:u32=1;
const GET_CALLING_PACKAGE:u32=2;
struct Media(Option<&'static str>);
impl Media {
    fn kind(&self,_:&str)->Option<&'static str>{self.0}
    fn answer(&self)->Vec<u8>{
        let uri="probe";
        let mut reply=Writer::default();
        match GET_TYPE {
""" + media + r"""
            _=>unreachable!(),
        }
        reply.bytes
    }
}
fn calling(code:u32,package:Option<&str>,class:Option<&str>)->Vec<u8>{
    let mut reply=Writer::default();
""" + caller + r"""
    reply.bytes
}
""" + fields + "\n}\nimpl Capabilities {\n" + write + r"""
    }
}
fn bytes(words:&[i32])->Vec<u8>{words.iter().flat_map(|v|v.to_le_bytes()).collect()}
fn main(){
    for (value,words) in [
        (None,&[-1][..]), (Some(""),&[0,0][..]),
        (Some("A"),&[1,65][..]), (Some("💫"),&[2,0xdcabd83du32 as i32,0][..]),
    ] {
        assert_eq!(Media(value).answer(),bytes(words));
        assert_eq!(calling(GET_CALLING_PACKAGE,value,Some("K")),bytes(words));
        let caps=Capabilities{capabilities:0,forbidden:0,transports:0,bandwidth:[3,4],
            signal_strength:5,own_uid:false,ssid:value.map(str::to_owned),sub_ids:vec![17],enterprise:8};
        let mut w=Writer::default();
        caps.write(&mut w,73,"P");
        let mut expected=bytes(&[0,0,0,0,0,0,3,4,-1,-1,5,-1,0]);
        expected.extend(bytes(words));
        expected.extend(bytes(&[0,0,-1,73,1,80,1,17,-1,8]));
        assert_eq!(w.bytes,expected);
    }
    // GET_CALLING_ACTIVITY returns a typed component, not a nullable String16.
    assert_eq!(calling(3,None,Some("K")),bytes(&[0]));
    assert_eq!(calling(3,Some("A"),None),bytes(&[0]));
    assert_eq!(calling(3,Some("A"),Some("K")),bytes(&[1,1,65,1,75]));
}
""")
        for branch in (media, caller, write):
            self.assertEqual(branch.count(".nullable_string("), 1)
        web = section(authority / "pages.rs", "GET_CURRENT_PACKAGE_NAME => {", "GET_CURRENT_PACKAGE => {")
        self.assertEqual(web.count(".nullable_string("), 1)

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
