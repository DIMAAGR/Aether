"""AET-247. Wire-level checks for package replies, no APK, emulator or legacy test."""
import unittest

from .account_choice import counter, part
from .selecao import ROOT
from .constant_modules import pilot
from .wire_text import HARNESS


def example(case):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    package = android / "package"
    owner = package / "parcel_info"
    source = (owner / "mod.rs").read_text().split("#[cfg(test)]\nmod tests {")[0]
    for module in ["application", "permission", "primitives", "replies", "resolution"]:
        child = (owner / (module + ".rs")).read_text()
        if module == "resolution":
            child = child.replace("fn write_filter(", "pub(super) fn write_filter(")
        source = source.replace(f"mod {module};", "mod " + module + "{\n" + child + "\n}")
    source += "\nuse crate::{bundle,wire::Writer,manifest::ServiceFilter};\n"
    source += "use {primitives::Out, resolution::write_filter};\n"
    wire = (binder / "wire.rs").read_text()
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    wire = counter(wire, "pub(crate) fn string8(&mut self, value: Option<&str>) -> &mut Self {", "STRINGS")
    wire = counter(wire, "pub(crate) fn nullable_string(&mut self, value: Option<&str>) -> &mut Self {", "UTF16_CALLS")
    source = counter(source, "fn typed<T>(&mut self, items: Option<&[T]>, mut write: impl FnMut(&mut Self, &T)) {", "ARRAYS")
    value = part((package / "axml.rs").read_text(), "pub(super) enum Value {", "\n}")
    filter_type = part((package / "manifest.rs").read_text(), "pub(super) struct ServiceFilter {", "\n}")
    decl = (package / "permission_decl.rs").read_text()
    definition = part(decl, "pub(crate) struct Definition {", "\n}")
    described = part(decl, "pub(crate) struct Described {", "\n}")
    body = (HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n" + limit + "\n"
            + "static UTF16_CALLS:AtomicUsize=AtomicUsize::new(0);\n"
            + "pub(crate) mod wire{\n" + wire + "}\n"
            + f'#[path="{binder}/kept.rs"] mod kept;\n'
            + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] pub(crate) mod bundle;\n'
            + "mod subsystems{pub mod android{pub mod binder{pub(crate) use crate::{bundle,wire};}}}\n"
            + "mod axml{" + value + "}}\n"
            + "mod manifest{use super::axml::Value;#[derive(Default)]" + filter_type + "}}\n"
            + "mod permission_decl{" + definition + "}#[derive(Default)]" + described + "}}\n"
            + "static ARRAYS:AtomicUsize=AtomicUsize::new(0);static STRINGS:AtomicUsize=AtomicUsize::new(0);\n"
            + "#[allow(unfulfilled_lint_expectations)] mod parcel_info{\n" + source + "\n"
            + "use crate::{Reader,measured,ARRAYS,STRINGS,Relaxed};\n"
            + case + "\n}\nfn main(){parcel_info::run()}")
    pilot(body)


class ParcelInfo(unittest.TestCase):
    def test_nullable_utf16(self):
        example(r"""
pub(super) fn run(){
    let mut w=Writer::default();
    w.i32(101);
    let mut expected=101_i32.to_le_bytes().to_vec();
    let cases=[None,Some(""),Some("A"),Some("é"),Some("💫"),Some("a\0b")];
    for value in cases {
        Out(&mut w).s16(value);
        if let Some(text)=value {
            expected.extend((text.encode_utf16().count() as i32).to_le_bytes());
            for unit in text.encode_utf16().chain([0]) {
                expected.extend(unit.to_le_bytes());
            }
            while expected.len()%4!=0 { expected.push(0); }
        } else {
            expected.extend((-1_i32).to_le_bytes());
        }
        assert_eq!(w.bytes,expected);
    }
    assert_eq!(crate::UTF16_CALLS.load(Relaxed),cases.len());
}
""")

    def test_string8(self):
        example(r"""
pub(super) fn run(){
    let mut w=Writer::default();w.i32(101);
    let mut expected=101_i32.to_le_bytes().to_vec();
    let cases=[None,Some(""),Some("a"),Some("ab"),Some("abc"),Some("é"),Some("💫"),Some("a\0b")];
    STRINGS.store(0,Relaxed);
    for value in cases{
        Out(&mut w).s8(value);
        if let Some(text)=value{
            expected.extend((text.len() as i32).to_le_bytes());
            expected.extend(text.as_bytes());expected.push(0);
            while expected.len()%4!=0{expected.push(0);}
        }else{expected.extend((-1_i32).to_le_bytes());}
    }
    assert_eq!(w.bytes,expected);
    assert_eq!(STRINGS.load(Relaxed),cases.len());
}
""")

    def test_arrays(self):
        example(r"""
pub(super) fn run(){
    let mut a=ProviderInfo::default();
    a.component.item.name=Some("Fixture".into());
    a.component.application.shared_library_infos=Some(vec![SharedLibraryInfo::builtin("lib","/example")]);
    a.component.application.uid=10009;
    a.authority=Some("one".into());
    a.uri_permission_patterns=Some(vec![PathPattern{kind:PathPattern::PREFIX,path:"/é".into()}]);
    a.path_permissions=Some(vec![]);
    let mut b=a.clone();b.authority=Some("two".into());b.uri_permission_patterns=None;
    b.path_permissions=Some(vec![PathPermission{pattern:PathPattern{kind:PathPattern::LITERAL,
        path:"/a".into()},read:Some("read".into()),write:None}]);
    let mut first=Writer::default();a.write_to(&mut first);
    let mut second=Writer::default();b.write_to(&mut second);
    let mut item=Writer::default();a.component.item.write(&mut Out(&mut item));
    let mut application=Writer::default();a.component.application.write_to(&mut application);
    let at=item.bytes.len();
    assert_eq!(&first.bytes[at..at+application.bytes.len()],application.bytes.as_slice());
    let mut expected=Writer::default();
    expected.i32(9).i32(2).i32(1).bytes.extend_from_slice(&first.bytes);
    expected.i32(1).bytes.extend_from_slice(&second.bytes[..at]);
    expected.i32((first.bytes.len()+4) as i32);
    expected.bytes.extend_from_slice(&second.bytes[at+application.bytes.len()..]);
    let mut list=Writer::default();list.i32(9);ARRAYS.store(0,Relaxed);
    ProviderInfo::write_list(&[a,b],&mut list);
    assert_eq!(list.bytes,expected.bytes);
    let calls=ARRAYS.load(Relaxed);
    let mut empty=Writer::default();ProviderInfo::write_list(&[],&mut empty);
    assert_eq!(empty.bytes,[0;4]);
    assert_eq!(calls,6,"list, shared libraries once, patterns and permissions twice");
}
""")

    def test_filter(self):
        example(r"""
pub(super) fn run(){
    let mut filter=ServiceFilter{actions:vec!["VIEW".into(),"OPEN".into()],priority:9,order:42,..Default::default()};
    let mut costs=vec![];
    for n in [0,1,32]{
        let categories:Vec<_>=(0..n).map(|i|format!("category-{i}💡")).collect();
        filter.categories=categories.iter().chain(categories.iter().rev()).cloned().collect();
        let mut expected=Writer::default();
        expected.i32(2).string("VIEW").string("OPEN").i32((n>0).into());
        if n>0{
            expected.i32(n);for name in &categories{expected.string(name);}
        }
        for _ in 0..7{expected.i32(0);}
        expected.i32(9).i32(0).i32(0).i32(0).i32(0).i32(42).i32(0).i32(0);
        let mut w=Writer::default();w.bytes.reserve(8192);
        let (_,cost)=measured(||write_filter(&filter,&mut w));
        assert_eq!(w.bytes,expected.bytes);costs.push(cost);
    }
    assert_eq!(costs,[(0,0);3]);
}
""")

    def test_metadata(self):
        example(r"""
fn verify(items:Vec<(String,MetaValue)>)->(usize,usize){
    let info=ItemInfo{metadata:Some(items.clone().into_boxed_slice()),..Default::default()};
    let mut expected=Writer::default();
    expected.i32(-1).i32(-1).i32(0).i32(1).i32(-1).i32(0).i32(0);
    let mut body=Writer::default();
    if items.is_empty(){expected.i32(0);}
    else{
        body.i32(items.len() as i32);
        let mut ordered=items;ordered.sort_by_key(|(k,_)|bundle::java_hash(k));
        for (key,value) in ordered{
            body.string(&key);
            match value{
                MetaValue::String(text)=>{body.i32(0).string(&text);}
                MetaValue::Integer(n)=>{body.i32(1).i32(n);}
                MetaValue::Boolean(b)=>{body.i32(9).i32(b.into());}
                MetaValue::Float(bits)=>{body.i32(7).i32(bits as i32);}
            }
        }
        expected.i32(body.bytes.len() as i32).i32(0x4c44_4e42).bytes.extend(body.bytes);
    }
    expected.i32(0).i32(0).i32(0);
    let mut w=Writer::default();w.bytes.reserve(expected.bytes.len());
    let (_,cost)=measured(||info.write(&mut Out(&mut w)));
    assert_eq!(w.bytes,expected.bytes);cost
}
pub(super) fn run(){
    let empty=verify(vec![]);
    let numeric=verify(vec![("Aa".into(),MetaValue::Float(0x7fc00005)),("BB".into(),MetaValue::Boolean(true)),
        ("i".into(),MetaValue::Integer(-15))]);
    let mixed=verify(vec![("Aa".into(),MetaValue::String("ação🔍".into())),("BB".into(),MetaValue::Integer(5)),
        ("x".into(),MetaValue::String("".into())),("y".into(),MetaValue::String("a\0b".into()))]);
    let many=verify((0..16).map(|n|(format!("field-{n}"),MetaValue::String("é💡abc".repeat(n+1)))).collect());
    assert_eq!((empty,numeric,mixed,many),((0,0),(1,0),(3,0),(3,0)));
}
""")

    def test_permissions(self):
        example(r"""
fn expected(info:&PermissionInfo,certs:i32)->Vec<u8>{
    let mut w=Writer::default();
    let i=&info.item;
    w.string8(i.name.as_deref()).string8(i.package_name.as_deref()).i32(i.label_res).i32(1)
        .string8(i.non_localized_label.as_deref()).i32(i.icon).i32(i.logo).i32(-1)
        .i32(i.banner).i32(i.show_user_icon).i32(i.archived.into())
        .i32(info.protection_level).i32(info.flags).string8(info.group.as_deref())
        .string8(info.background.as_deref()).i32(info.description_res).i32(0).i32(1).i32(-1).i32(certs);
    w.bytes
}
pub(super) fn run(){
    let declarations:Vec<_>=["android","demo"].into_iter().map(|owner|{
        let mut p=PermissionInfo::of(super::permission_decl::Definition{
            name:format!("{owner}.custom"),package:owner.into(),protection_level:2,
            described:super::permission_decl::Described{
                group:Some(format!("{owner}.group")),description_res:0x01040002,label:Some("Permissão".into()),
                flags:32,background:(owner=="android").then(||"android.background".into()),..Default::default()
            }
        });
        p.item.show_user_icon=-10000;p
    }).collect();
    for info in &declarations{
        let mut w=Writer::default();info.write_to(&mut w);
        assert_eq!(w.bytes,expected(info,-1));
    }
    for (permissions,count) in [(None,-1),(Some(Vec::new()),0)]{
        let package=PackageInfo{
            permissions,requested_permissions:Some(vec!["demo.custom".into()]),
            requested_permissions_flags:Some(vec![1]),..Default::default()
        };
        let bytes=package_reply(Some(&package));
        let mut check=Reader::new(&bytes);
        check.take(22*4).unwrap();
        assert_eq!(check.i32().unwrap(),count);
        assert_eq!(check.i32().unwrap(),1);
        assert_eq!(check.string8().unwrap().as_deref(),Some("demo.custom"));
        assert_eq!(check.i32().unwrap(),1);assert_eq!(check.i32().unwrap(),1);
    }
    let package=PackageInfo{
        permissions:Some(declarations.clone()),requested_permissions:Some(vec!["demo.custom".into()]),
        requested_permissions_flags:Some(vec![3]),..Default::default()
    };
    let reply=package_reply(Some(&package));let mut r=Reader::new(&reply);
    for word in [0,1,-1,-1,0,0,-1,0,-1,-1,0,0]{assert_eq!(r.i32().unwrap(),word);}
    assert_eq!(r.i64().unwrap(),0);assert_eq!(r.i64().unwrap(),0);
    for _ in 0..6{assert_eq!(r.i32().unwrap(),-1);}
    assert_eq!(r.i32().unwrap(),2);
    for info in &declarations{
        assert_eq!(r.i32().unwrap(),1);
        let body=expected(info,0);
        assert_eq!(r.take(body.len()).unwrap(),body.as_slice());
    }
    assert_eq!(r.i32().unwrap(),1);assert_eq!(r.string8().unwrap().as_deref(),Some("demo.custom"));
    assert_eq!(r.i32().unwrap(),1);assert_eq!(r.i32().unwrap(),3);assert_eq!(r.i32().unwrap(),-1);
}
""")
