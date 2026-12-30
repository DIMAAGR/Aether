"""Measure copies in the requested-permissions reader, independently of grants."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import PACKAGE


class RequestedPermissions(unittest.TestCase):
    def test_selection(self):
        rust = (PACKAGE / "permission_decl.rs").read_text()
        readers = rust[rust.index("fn unsupported("):rust.index("/// A permission a package defines.")]
        requests = rust[rust.index("pub(crate) struct Requested"):rust.index("/// Declare a private service")]
        pilot(METER + r"""
use std::io::{self,ErrorKind};
use crate::core::constants::android::manifest::{AndroidAttr,MAX_SDK,MIN_SDK,NAME,
    REQUIRED_FEATURE,REQUIRED_NOT_FEATURE,USES_PERMISSION_FLAGS};
use crate::core::constants::android::permission as permission_names;
const DEVICE_SDK:i32=35;
enum Value { Str(String),Int(i64) }
type Attribute=(AndroidAttr,Value);
fn find(attrs:&[Attribute],key:AndroidAttr)->Option<&Value>{
    attrs.iter().find(|a|a.0.id==key.id).map(|a|&a.1)
}
fn unknown_feature_flag(_:&[Attribute])->bool{false}
struct SystemFeatures;
impl SystemFeatures {fn has(&self,name:&str,_:u32)->bool{name=="available"}}
struct SplitPermission { target_sdk:i32, split:String, new:Vec<String> }
struct Declared {uses_permissions:Vec<(String,Vec<Attribute>)>}
struct Manifest {declared:Declared}
""" + readers + requests + r"""
fn main(){
    let row=|extra| ("uses-permission".to_string(),
        vec![(NAME,Value::Str("sample.permission".into())),extra]);
    let mut m=Manifest{declared:Declared{uses_permissions:(0..32)
        .map(|_|row((MIN_SDK,Value::Int(36)))).collect()}};
    let (none,skip)=measured(||requested(&m,35,None,||panic!()).unwrap());
    assert!(none.is_empty());
    m.declared.uses_permissions=(0..32)
        .map(|_|row((REQUIRED_FEATURE,Value::Str("available".into())))).collect();
    assert!(requested(&m,35,None,||panic!()).is_err());
    let (one,kept)=measured(||requested(&m,35,Some(&SystemFeatures),||Ok(vec![])).unwrap());
    assert_eq!(one.len(),1);
    assert!(!one[0].implicit);
    let split=requested(&m,35,Some(&SystemFeatures),||Ok(vec![SplitPermission{
        target_sdk:36,split:"sample.permission".into(),new:vec!["new".into()]}])).unwrap();
    assert!(split[1].implicit && split[1].name=="new");
    m.declared.uses_permissions.push(row((USES_PERMISSION_FLAGS,Value::Int(1))));
    assert!(requested(&m,35,Some(&SystemFeatures),||panic!()).is_err());
    for condition in [(REQUIRED_FEATURE,"missing"),(REQUIRED_NOT_FEATURE,"available")] {
        m.declared.uses_permissions=vec![row((condition.0,Value::Str(condition.1.into())))];
        assert!(requested(&m,35,Some(&SystemFeatures),||panic!()).unwrap().is_empty());
    }
    m.declared.uses_permissions=vec![row((REQUIRED_FEATURE,Value::Int(0)))];
    assert!(requested(&m,35,Some(&SystemFeatures),||panic!()).is_err());
    println!("skipped={skip:?} repeated={kept:?}");
    assert_eq!(skip,(0,0));
    assert_eq!(kept,(2,0));
}
""")
