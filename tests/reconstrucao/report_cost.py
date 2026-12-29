"""Isolate work before PackageInfo owns the requested fields."""
import unittest

from .package_visibility import PACKAGE, PARTS, projection, region
from .selecao import pilot


def fixture(body):
    policy = (PACKAGE / "microg.rs").read_text()
    declarations = region(policy, "pub const GMS_PACKAGE:", "pub const GOOGLE_SIGNER_DER:")
    flags = region(PARTS, "const GET_ACTIVITIES:", "const MATCH_DISABLED:")
    getter = region(PARTS, "impl PackageInfo {", "\n}").replace(
        "pub(in crate::subsystems::android::package) ", "")
    pilot(PREAMBLE + "mod microg{\n" + declarations[:declarations.rfind(";")+1]
          + '\nconst GOOGLE_SIGNER_DER:&[u8]=b"unused";\n'
          + region(policy, "pub fn is_official_microg(", "mod preference;")
          + "\n}\n" + flags + getter + "\n}\n" + projection() + body)


PREAMBLE = r"""
use std::cell::Cell;
thread_local! {
  static HASHES:Cell<usize>=Cell::new(0);
  static COPIES:Cell<usize>=Cell::new(0);
}
mod shared{pub mod algorithms{pub mod digest{
    pub fn sha256_hex(data:&[u8])->String{
        assert_eq!(data,b"current");
        crate::HASHES.set(crate::HASHES.get()+1);
        "not-an-official-identity".into()
    }
}}}
pub struct PackageInfo{signature:Option<Vec<u8>>, signing:Option<SigningInfo>}
mod parcel_info{pub use super::PackageInfo; pub type SigningInfo=super::SigningInfo;}
struct Manifest{package:String}
struct Installed{manifest:Manifest,signing:Option<SigningInfo>}
#[derive(Debug,PartialEq)]
struct SigningInfo{scheme:i32,certificate:Vec<u8>,past:Vec<(Vec<u8>,i32)>}
impl Clone for SigningInfo{
 fn clone(&self)->Self{
    COPIES.set(COPIES.get()+1);
    Self{scheme:self.scheme,certificate:self.certificate.clone(),past:self.past.clone()}
 }
}
impl SigningInfo{fn oldest(&self)->&[u8]{&self.past[0].0}}
fn record(name:&str)->Installed{
    Installed{manifest:Manifest{package:name.into()},signing:Some(SigningInfo{
      scheme:3,certificate:b"current".to_vec(),past:vec![(b"oldest".to_vec(),7),(b"other".to_vec(),3)]})}
}
"""


class ReportCost(unittest.TestCase):
    def test_report_cost(self):
        fixture(r"""
fn main(){
    let mut counts=vec![];
    for enabled in [false,true]{
        for name in ["org.example",microg::GMS_PACKAGE,microg::COMPANION_PACKAGE]{
            let item=record(name);
            HASHES.set(0);
            let report=item.reported_signing(GET_SIGNATURES,enabled).unwrap();
            assert!(std::ptr::eq(report.as_ref(),item.signing.as_ref().unwrap()));
            assert_eq!(report.scheme,3);
            assert_eq!(report.certificate,b"current");
            assert_eq!(report.past,item.signing.as_ref().unwrap().past);
            counts.push(HASHES.get());
        }
    }
    assert_eq!(counts,[0,0,0,0,1,1]);
}
""")

    def test_package_fields(self):
        complete = region(PARTS, "if PackageInfo::requests_signing", "if flags & GET_CONFIGURATIONS")
        fixture(r"""
fn unsupported(_: &str)->(){panic!("missing signer passed to field writer")}
fn project(item:&Installed,flags:i64)->Result<PackageInfo,()>{
    let value=item.reported_signing(flags,true);
    let signing:Option<&SigningInfo>=value.as_deref();
    let mut info=PackageInfo{signature:None,signing:None};
""" + complete + r"""
    Ok(info)
}
fn main(){
    let item=record("org.example");
    let mut counts=vec![];
    for flags in [0,GET_SIGNATURES,GET_SIGNING_CERTIFICATES,GET_SIGNATURES|GET_SIGNING_CERTIFICATES]{
        COPIES.set(0);
        let result=project(&item,flags).unwrap();
        assert_eq!(result.signature.as_deref(),(flags&GET_SIGNATURES!=0).then_some(&b"oldest"[..]));
        assert_eq!(result.signing.as_ref(),(flags&GET_SIGNING_CERTIFICATES!=0).then(||item.signing.as_ref().unwrap()));
        counts.push(COPIES.get());
    }
    let mut absent=record("org.example");absent.signing=None;
    assert!(absent.reported_signing(GET_SIGNATURES,true).is_none());
    assert_eq!(counts,[0,0,1,1]);
}
""")
