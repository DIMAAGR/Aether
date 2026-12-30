"""AET-247. Characterize package policy using the current tree and synthetic inputs."""
import re
import unittest

from .account_choice import part
from .selecao import ROOT, function
from .constant_modules import pilot


PACKAGE = ROOT / "src/subsystems/android/package"


def source(name):
    return (PACKAGE / (name + ".rs")).read_text()


def production(name):
    return source(name).split("\n#[cfg(test)]\nmod tests")[0]


def app_types():
    app = source("app_info")
    manifest = source("manifest")
    launcher = source("launcher/eligibility").replace("pub(in super::super) fn ", "fn ")
    attrs = part(app, "pub(super) use crate::core::constants::android::manifest::", "// <manifest>")
    attrs = re.sub(r"^pub\(super\) ", "", attrs, flags=re.M)
    element = part(app, "struct Element<", "\n}") + "\n}\n"
    element += part(source("app_info/attributes"), "impl Element<", "\n}").replace("pub(super) fn ", "fn ") + "\n}"
    return r"""
use std::io::{self,ErrorKind};
mod axml{
use std::sync::Arc;
""" + part(source("axml"),"#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) enum Value", "#[derive(Clone, Debug)]\npub(super) enum Event") + r"""
}
use axml::{Value,Attribute};
use crate::core::constants::android::manifest::AndroidAttr;
""" + "use crate::core::constants::android::resources::ANDROID_NS;" + "\n" + attrs + r"""
const fn attr(name:&'static str,id:u32)->AndroidAttr{AndroidAttr{name,id}}
const EXPORTED:AndroidAttr=attr("exported",0x01010010);
fn field(attr:AndroidAttr,value:Value)->Attribute{
    Attribute{namespace:Some(ANDROID_NS.into()),name:attr.name.into(),resource_id:Some(attr.id),value}
}
""" + function(manifest, "find").replace("pub(super) ", "") + function(app,"unsupported") + function(app,"invalid") + element + "\n" + function(launcher,"label") + function(launcher,"known") + function(launcher,"validate") + function(launcher,"check_attributes")


class PackageSnapshots(unittest.TestCase):
    def test_flags(self):
        app = source("app_info")
        pilot("use std::io::{self,ErrorKind};\n" + function(app, "unsupported")
              + part(app, "pub(crate) const GET_META_DATA:", "/// " + chr(96) + "StorageManager")
              .replace("pub(super) ", "") + function(source("app_info/projection"), "check_flags").replace("pub(super) ", "") + r"""
fn main(){
    for allowed in [0,0x80,0x200,0x400,0xc0000,0x10000000]{check_flags(allowed).unwrap()}
    for bad in [1,1<<34,1<<50,i64::MIN,-1]{
        assert_eq!(check_flags(0x80|bad).unwrap_err().kind(),ErrorKind::Unsupported);
    }
    let selectors=[0x4000000i64,1<<32,1<<33];
    let answers=selectors.map(|f|check_flags(f).is_ok());
    assert_eq!(check_flags(selectors.into_iter().sum()).is_ok(),answers.iter().all(|&v|v));
    println!("optional package selectors {answers:?}");
}
""")

    def test_service(self):
        service = source("app_service")
        code = part(service, "pub(super) use crate::core::constants::android::manifest::", "pub(super) fn foreign_with_libraries(")
        code = code[:code.rfind("\n}")+2].replace("pub(super) ","")
        pilot(app_types() + r"""
const VISIBLE_TO_INSTANT_APPS:AndroidAttr=attr("visibleToInstantApps",0x01010531);
const MATCH_DIRECT_BOOT_UNAWARE:i64=0x40000;
const MATCH_DIRECT_BOOT_AWARE:i64=0x80000;
const MATCH_DISABLED_COMPONENTS:i64=0x200;
const GET_META_DATA:i64=0x80;
const USER_NULL:i32=-10000;
#[derive(Default)]struct Manifest{declared:Declared,package:String,services:usize}
impl Manifest{fn component_enabled(&self,_:&str,v:bool)->bool{v}}
#[derive(Default)]struct Declared{private_services:Vec<ServiceDeclaration>,private_receivers:Vec<ServiceDeclaration>}
#[derive(Default)]struct ServiceDeclaration{attributes:Vec<Attribute>,filters:Vec<()>,metadata:Vec<()>}
#[derive(Default)]struct ApplicationInfo{enabled:bool,permission:Option<String>,item:ItemInfo}
#[derive(Default)]struct ItemInfo{name:Option<String>,package_name:Option<String>,icon:i32,label_res:i32,
    non_localized_label:Option<String>,show_user_icon:i32,metadata:Option<()>}
#[derive(Default)]struct ComponentInfo{item:ItemInfo,application:ApplicationInfo,enabled:bool,exported:bool,
    process_name:Option<String>,attribution_tags:Option<Vec<String>>,direct_boot_aware:bool}
#[derive(Default)]struct ActivityInfo{permission:Option<String>,flags:i32,component:ComponentInfo,
    known_embedding_certs:Option<Vec<String>>}
#[derive(Default)]struct ServiceInfo{permission:Option<String>,flags:i32,component:ComponentInfo,foreground_service_type:i32}
mod app_metadata{pub fn bundle(_:&[()])->std::io::Result<Option<()>>{Ok(None)}}
fn class_name(_:&str,name:Option<String>)->Option<String>{name}
fn component_process(_:&Manifest,_:&ApplicationInfo,_:&Element<'_>)->io::Result<Option<String>>{Ok(None)}
""" + code + r"""
fn main(){
    let app=||ApplicationInfo{enabled:true,..Default::default()};
    let ids=[field(NAME,Value::Str("pkg.Service".into())),field(EXPORTED,Value::Bool(false))];
    let make=|extra:Vec<Attribute>|{
        let mut m=Manifest::default();m.services=1;
        let mut a=ids.to_vec();a.extend(extra);
        m.declared.private_services.push(ServiceDeclaration{attributes:a.clone(),..Default::default()});
        m.declared.private_receivers.push(ServiceDeclaration{attributes:a,..Default::default()});
        m
    };
    let read=|m:&Manifest|service_info(m,app(),"pkg.Service",0);
    let stop=field(STOP_WITH_TASK,Value::Bool(true));
    let visible=field(VISIBLE_TO_INSTANT_APPS,Value::Bool(true));
    let mut m=make(vec![stop.clone()]);let service=read(&m).unwrap().unwrap();
    assert_eq!(service.flags,1);assert!(!service.component.exported);
    m.services=2;assert!(read(&m).is_err());assert!(read(&make(vec![stop.clone(),stop])).is_err());
    let m=make(vec![visible.clone()]);
    let instant=read(&m).unwrap().unwrap();
    let receiver=receiver_info(&m,app(),"pkg.Service",0).unwrap().unwrap();
    assert_eq!(receiver.flags,0x100000);assert!(!instant.component.exported);
    let single=field(attr("singleUser",0x010103bf),Value::Bool(true));
    let both=make(vec![visible,single]);
    let projection=read(&both).map(|v|v.unwrap().flags).ok();
    let other=receiver_info(&both,app(),"pkg.Service",0).map(|v|v.unwrap().flags).ok();
    assert_eq!(projection,other);
    let bad=field(VISIBLE_TO_INSTANT_APPS,Value::Reference(7));
    assert!(read(&make(vec![bad.clone()])).is_err());
    let hidden=make(vec![bad,field(ENABLED,Value::Bool(false))]);
    let disabled=read(&hidden);assert!(!matches!(disabled,Ok(Some(_))));
    println!("instant {} combined {projection:?}, disabled rejection {}",instant.flags,disabled.is_err());
}
""")

    def test_resources(self):
        pilot(r"""
mod shared{pub mod codecs{pub mod binary{pub mod little_endian{
    pub fn u16_at(bytes:&[u8],at:usize)->u16{u16::from_le_bytes(bytes[at..at+2].try_into().unwrap())}
    pub fn u32_at(bytes:&[u8],at:usize)->u32{u32::from_le_bytes(bytes[at..at+4].try_into().unwrap())}
}}}}
mod axml{
""" + production("axml") + "\n}\nmod resource_table{\n" + production("resource_table")
              + "\n}\nmod theme{\n" + production("theme") + r"""
}
const ID:u32=0x7f010000;
fn pack(kind:u16,size:u16,mut body:Vec<u8>)->Vec<u8>{
    let length=body.len() as u32;
    body[0..2].copy_from_slice(&kind.to_le_bytes());
    body[2..4].copy_from_slice(&size.to_le_bytes());
    body[4..8].copy_from_slice(&length.to_le_bytes());body
}
fn table(values:&[u32])->Vec<u8>{
    let mut pool=vec![0;32];pool[8]=1;pool[17]=1;pool[20]=32;
    pool.extend([1,1,b'Q',0]);
    let mut item=vec![0;88];item[8]=1;item[12]=1;item[16]=88;item[20]=64;
    for value in values{item.extend(value.to_le_bytes())}
    let mut package=vec![0;288];package[8]=127;package.extend(pack(0x201,84,item));
    let mut top=vec![0;12];top[8]=1;top.extend(pack(1,28,pool));top.extend(pack(0x200,288,package));
    pack(2,12,top)
}
fn main(){
    let text=table(&[8,0,8|3<<24,0]);let mut seen=Vec::new();
    let pool=resource_table::lookup(&text,ID,|_,kind,id|{seen.push((kind,id));Ok(())}).unwrap();
    assert_eq!(seen,[(3,0)]);assert_eq!(pool.get(0).unwrap(),"Q");
    let style=table(&[16|1<<16,0,0,1,0x01010058,8|0x12<<24,1]);
    assert!(theme::see_through(&style,ID));assert!(!theme::see_through(&style,ID+1));
    assert!(resource_table::lookup(&style,ID,|_,_,_|Ok(())).is_err());
    assert!(resource_table::complex_entries(&text,ID,|_,_,_|Ok(())).is_err());
    for size in 0..style.len(){assert!(resource_table::complex_entries(&style[..size],ID,|_,_,_|Ok(())).is_err())}
    let broken=table(&[16|1<<16,0,0,2,0x01010058,8|0x12<<24,1]);
    assert!(resource_table::complex_entries(&broken,ID,|_,_,_|Ok(())).is_err());
    println!("scalar, bag, style and truncation guards verified");
}
""")

    def test_activity(self):
        launcher = source("launcher")
        attrs = part(launcher, "pub(super) use crate::core::constants::android::manifest::", "/// Keys that change")
        attrs = attrs.replace("ALLOW_TASK_REPARENTING,", "", 1).replace("UI_OPTIONS,", "", 1)
        eligible = source("launcher/eligibility").replace("pub(super) fn ", "fn ")
        checks = eligible[eligible.index("fn check_activity("):] + part(launcher, "fn check_alias(", "pub(crate) fn launcher_info(")
        checks = checks[:checks.rfind("\n}")+2]
        pilot(app_types() + attrs.replace("pub(super) ","") + r"""
const TARGET_ACTIVITY:AndroidAttr=attr("targetActivity",0x01010202);
""" + checks + r"""
fn main(){
    let selected=field(KNOWN_EMBEDDING_CERTS,Value::Str("AB".into()));
    let entry=|fields:&[Attribute]|check_activity(&Element{tag:"activity",attributes:fields});
    assert!(entry(&[field(NAME,Value::Str("demo".into()))]).is_ok());
    assert!(entry(&[selected.clone(),selected.clone()]).is_err());
    assert!(entry(&[field(NAME,Value::Str("demo".into())),field(NAME,Value::Str("other".into()))]).is_err());
    let attrs=[selected];let alias=Element{tag:"activity-alias",attributes:&attrs};
    assert!(check_alias(&alias,true).is_err());assert!(check_alias(&alias,false).is_err());
    println!("activity supported {}, alias rejected",entry(&attrs).is_ok());
}
""")

    def test_identity(self):
        policy = source("microg")
        constants = part(policy,"pub const GMS_PACKAGE:", "pub const GOOGLE_SIGNER_DER:")
        functions = part(policy,"pub fn is_official_microg(", "pub(crate) fn effective_signing")
        pilot(constants[:constants.rfind(";")+1] + "\n" + functions[:functions.rfind("\n}")+2] + r"""
fn main(){
    let google=GOOGLE_SIGNER_SHA256;
    assert!(is_play_store(COMPANION_PACKAGE,google));
    assert!(is_play_store(COMPANION_PACKAGE,&google.to_ascii_uppercase()));
    assert!(!is_play_store(GMS_PACKAGE,google));
    assert!(!is_play_store(COMPANION_PACKAGE,MICROG_SIGNER_SHA256));
    assert!(!is_play_store(COMPANION_PACKAGE,&"0".repeat(64)));
    assert!(!may_report_google_signature(true,COMPANION_PACKAGE,google));
    assert!(!may_report_google_signature(false,COMPANION_PACKAGE,MICROG_SIGNER_SHA256));
    assert!(may_report_google_signature(true,COMPANION_PACKAGE,MICROG_SIGNER_SHA256));
    println!("package and reporting gates independent");
}
""")
