"""Public surfaces and private ownership, without Android processes or real apps."""
from hashlib import sha256
import unittest

from .parcel_info import example
from .selecao import PACKAGE
from .constant_modules import pilot


class IconParcel(unittest.TestCase):
    def ownership(self, owner, split, digest):
        self.assertFalse((PACKAGE / f"{owner}.rs").exists(), f"{owner} still monolithic")
        folder = PACKAGE / owner
        body = (folder / "mod.rs").read_bytes()
        suffix = body[body.index(b"#[cfg(test)]\nmod tests {"):]
        self.assertEqual(sha256(suffix).hexdigest(), digest)
        facade = body[:-len(suffix)].decode()
        files = {name: (folder / f"{name}.rs").read_text() for name in split}
        for name, symbols in split.items():
            self.assertIn(f"mod {name};", facade)
            for symbol in symbols:
                self.assertIn(symbol, files[name])
                self.assertNotIn(symbol, facade)
                self.assertEqual(sum(s.count(symbol) for s in files.values()), 1)
        if owner == "icon":
            fields = "use crate::core::constants::android::manifest::{ICON, LABEL};"
            self.assertEqual(files["metadata"].count(fields), 1)
            files["metadata"] = files["metadata"].replace(fields, "")
        for text in [facade, *files.values()]:
            self.assertNotIn("crate::core", text)

    def test_icon_structure(self):
        self.ownership("icon", {
            "metadata": ("fn launcher_fields(", "fn launcher_metadata(", "fn check_png("),
            "vector": ("fn path_data(", "fn vector(", "fn paint(", "fn paths("),
        }, "3ad27ade47018b80276acd625e525d9f62b2b41ceae2d7b362154d5737d20817")

    def test_render(self):
        icon = PACKAGE / "icon/mod.rs"
        pilot(f'#[path="{icon}"] mod icon;\n' + r'''
use std::{io,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const DEVICE_SDK:i32=35;
const MAX_ENTRY_SIZE:u64=64<<20;
const MAX_MANIFEST_SIZE:u64=4<<20;
static READS:AtomicUsize=AtomicUsize::new(0);
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
use crate::core::constants::android::apk::{self as apk_limits, MANIFEST_ENTRY, RESOURCES_ENTRY};
use crate::core::constants::android::manifest::{ICON, LABEL};
mod shared { pub mod codecs {
    pub mod binary {pub mod little_endian{
        pub fn u16_at(data:&[u8],i:usize)->u16{u16::from_le_bytes([data[i],data[i+1]])}
    }}
    pub mod zip {
        use crate::*;
        use std::borrow::Cow;
        pub struct ZipArchive<'a>(&'a [u8]);
        impl<'a> ZipArchive<'a>{
            pub fn parse(data:&'a [u8])->io::Result<Self>{Ok(Self(data))}
            pub fn find<'p>(&self,name:&'p str)->Option<&'p str>{Some(name)}
            pub fn read(&self,name:&str,limit:u64)->io::Result<Cow<'a,[u8]>>{
                READS.fetch_add(1,Relaxed);
                match name{
                    "AndroidManifest.xml"=>assert_eq!(limit,MAX_MANIFEST_SIZE),
                    "resources.arsc"=>assert_eq!(limit,MAX_ENTRY_SIZE),
                    "res/app.png"=>{
                        assert_eq!(limit,4<<20);
                        let png=b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x02";
                        return Ok(Cow::Borrowed(if self.0[0]==3{&png[..23]}else{&png[..]}))
                    }
                    _=>panic!("unexpected entry")
                }
                Ok(Cow::Borrowed(self.0))
            }
        }
    }
}}
mod axml{
    use super::*;
    #[derive(Clone)] pub enum Value{Color(u32),Reference(u32),Str(String),Int(i32),FloatBits(u32)}
    pub struct Attribute{pub name:String,pub value:Value}
    pub enum Event{Start{name:String,attributes:Vec<Attribute>},End{name:String}}
    pub fn drawable(_: &[u8])->io::Result<Vec<Event>>{panic!("unexpected XML")}
}
mod manifest{
    use super::{*,axml::*};
    pub(crate) use crate::core::constants::android::manifest::AndroidAttr;
    pub struct Declared{pub application:Option<Vec<Attribute>>}
    pub struct Manifest{pub declared:Declared}
    pub fn find(attrs:&[Attribute],key:AndroidAttr)->Option<&Value>{
        attrs.iter().find(|a|a.name==key.name).map(|a|&a.value)
    }
    pub fn parse(bytes:&[u8])->io::Result<Manifest>{
        Ok(Manifest{declared:Declared{application:Some(vec![
            Attribute{name:"label".into(),value:Value::Str("unit".into())},
            Attribute{name:"icon".into(),value:Value::Reference(bytes[0] as u32)}
        ])}})
    }
}
use manifest::Manifest;
mod resource_table{
    use super::*;
    pub struct Pool;
    impl Pool{pub fn get(&self,data:u32)->io::Result<String>{assert_eq!(data,4);Ok("res/app.png".into())}}
    pub fn lookup(_: &[u8],id:u32,mut visit:impl FnMut(&[u8],u8,u32)->io::Result<()>)->io::Result<Pool>{
        LOOKUPS.fetch_add(1,Relaxed);
        if id==2 {visit(&[0;28],1,2)?} else {visit(&[0;28],3,4)?}
        Ok(Pool)
    }
}
fn main(){
    let archive=shared::codecs::zip::ZipArchive::parse(&[1]).unwrap();
    let (label,icon)=icon::launcher_fields(&archive,&manifest::parse(&[1]).unwrap(),false).unwrap();
    assert_eq!(label.as_deref(),Some("unit"));assert!(icon.is_none());
    assert_eq!(READS.load(Relaxed),0);
    for (id,reads,lookups) in [(1,3,1),(2,2,8),(3,3,1)]{
        let (name,image)=icon::launcher_metadata(&[id]).unwrap();
        assert_eq!(name.as_deref(),Some("unit"));
        if id==1 {assert_eq!(image.unwrap().len(),24)}
        else {assert_eq!(image.unwrap_err().kind(),io::ErrorKind::InvalidData)}
        assert_eq!(READS.swap(0,Relaxed),reads);assert_eq!(LOOKUPS.swap(0,Relaxed),lookups);
    }
}
''')

    def test_parcel_structure(self):
        self.ownership("parcel_info", {
            "primitives": ("struct Out<", "fn write_metadata(", "struct ItemInfo "),
            "application": ("struct ApplicationInfo ", "struct ComponentInfo ", "struct ServiceInfo "),
            "permission": ("struct PermissionInfo ", "struct PackageInfo ", "fn write_fields("),
            "resolution": ("struct Matched<", "fn write_filter(", "struct ProviderInfo "),
            "replies": ("fn reply_of<", "fn package_reply(", "fn application_reply(", "fn service_reply("),
        }, "190fadcb24696d0d6f8d940722a0eaacacd63c776339935445287a420f490fd0")

    def test_replies(self):
        example(r"""
pub(super) fn run(){
    for empty in [service_reply(None),application_reply(None),package_reply(None)]{
        assert_eq!(empty,[0;8]);
    }
    let mut service=ServiceInfo::default();
    service.component.item.name=Some("example.S".into());service.flags=17;
    let mut app=ApplicationInfo::default();app.uid=10999;
    let mut pkg=PackageInfo::default();
    pkg.package_name=Some("example".into());pkg.application_info=Some(app.clone());
    let mut perm=PermissionInfo::default();perm.item.name=Some("permission.UNIT".into());
    perm.protection_level=9;
    pkg.permissions=Some(vec![perm.clone()]);
    let mut w=Writer::default();service.write_to(&mut w);
    let framed=|payload:Vec<u8>|{let mut b=vec![0,0,0,0,1,0,0,0];b.extend(payload);b};
    assert_eq!(service_reply(Some(&service)),framed(w.bytes));
    let mut w=Writer::default();app.write_to(&mut w);
    assert_eq!(application_reply(Some(&app)),framed(w.bytes));
    let mut w=Writer::default();pkg.write_to(&mut w);
    let package=package_reply(Some(&pkg));assert_eq!(package,framed(w.bytes));
    let mut w=Writer::default();perm.write_to(&mut w);
    assert_eq!(&w.bytes[w.bytes.len()-4..],&(-1i32).to_le_bytes());
    let mut embedded=w.bytes;let end=embedded.len();
    embedded[end-4..].fill(0);
    assert_eq!(package.windows(end).filter(|part|*part==embedded).count(),1);
}
""")

    def test_resolution(self):
        example(r"""
pub(super) fn run(){
    let filter=ServiceFilter{actions:vec!["demo".into()],priority:19,order:7,..Default::default()};
    for whole in [false,true] {
        let matched=Matched::new(Some(&filter),whole);
        assert_eq!(matched.code,0x00108000);
        for kind in [1i32,2]{
            let mut raw=Writer::default();let mut envelope=Writer::default();
            if kind==1 {
                let a=ActivityInfo::default();
                a.write_to(&mut raw);a.resolve_info(&matched,&mut envelope);
            }else{
                let s=ServiceInfo::default();
                s.write_to(&mut raw);s.resolve_info(&matched,&mut envelope);
            }
            let mut expected=Writer::default();
            expected.i32(kind).bytes.extend(raw.bytes);
            expected.i32(i32::from(whole));if whole {write_filter(&filter,&mut expected);}
            expected.i32(19).i32(0).i32(0x00108000).i32(-1).i32(0).i32(1).string8(None);
            expected.i32(0).string8(None).i32(-2);
            for _ in 0..7 {expected.i32(0);}
            assert_eq!(envelope.bytes,expected.bytes);
        }
    }
    assert_eq!(Matched::new(None,false).code,0);
    for (kind,pattern) in [(PathPattern::LITERAL,"/item"),(PathPattern::PREFIX,"/it"),
                            (PathPattern::SIMPLE_GLOB,"/it.*")]{
        let path=PathPattern{kind,path:pattern.into()};
        assert!(path.accepts("/item"));assert!(!path.accepts("/outside"));
    }
}
""")
