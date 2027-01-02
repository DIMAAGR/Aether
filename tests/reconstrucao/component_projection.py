"""R247-CPJ. Real component lookups over synthetic declarations."""
import unittest

from .account_choice import part
from .class_qualification import qualification
from .package_calls import source
from .allocations import FRESH_COUNTER
from .selecao import PACKAGE, ROOT, function
from .constant_modules import pilot


def region(text, start, stop):
    first = text.index(start)
    return text[first:text.index(stop, first)]


def elements():
    """The production Element, its readers and the names it qualifies."""
    manifest = source("manifest")
    app = source("app_info")
    attrs = source("app_info/attributes")
    reader = attrs[attrs.index("impl Element<'_> {"):attrs.index("\n/// `ParsingUtils.buildClassName`")]
    return FRESH_COUNTER + r"""
use std::io;
mod axml {
use std::sync::Arc;
""" + part(source("axml"), "#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) enum Value",
           "#[derive(Clone, Debug)]\npub(super) enum Event") + r"""
}
use axml::{Attribute,Value};
""" + "use crate::core::constants::android::resources::ANDROID_NS;" + r"""
use crate::core::constants::android::manifest::AndroidAttr;
const fn attr(name:&'static str,id:u32)->AndroidAttr{AndroidAttr{name,id}}
const NAME:AndroidAttr=attr("name",0x01010003);
fn invalid(msg:impl Into<String>)->io::Error{io::Error::new(io::ErrorKind::InvalidData,msg.into())}
fn unsupported(msg:impl Into<String>)->io::Error{io::Error::new(io::ErrorKind::Unsupported,msg.into())}
""" + (function(manifest, "find") + "\n" + part(app, "struct Element<", "\n}") + "\n}\n"
       + reader + qualification() + function(attrs, "class_name")).replace("pub(super) ", "") + r"""
fn field(attr:AndroidAttr,value:Value)->Attribute{
    Attribute{namespace:None,name:String::new(),resource_id:Some(attr.id),value}
}
fn text(attr:AndroidAttr,value:&str)->Attribute{field(attr,Value::Str(value.into()))}
"""


PROVIDERS = r"""
#[derive(Clone)]struct ProviderDeclaration{attributes:Vec<Attribute>}
#[derive(Default)]struct Declared{private_providers:Vec<ProviderDeclaration>}
#[derive(Default)]struct Manifest{package:String,providers:usize,declared:Declared}
type ApplicationInfo=();
type ProviderInfo=String;
static PROJECTED:AtomicUsize=AtomicUsize::new(0);
fn project(m:&Manifest,_:ApplicationInfo,d:&ProviderDeclaration,flags:i64)->io::Result<Option<String>>{
    PROJECTED.fetch_add(1,Relaxed);
    let provider=Element{tag:"provider",attributes:&d.attributes};
    if flags&1==0 && provider.bool(false,SYNCABLE)? {return Ok(None)}
    Ok(class_name(&m.package,provider.string(NAME)?))
}
fn make(names:&[(&str,&str)])->Manifest{
    Manifest{package:"org.app".into(),providers:names.len(),declared:Declared{private_providers:names.iter()
        .map(|(n,a)|ProviderDeclaration{attributes:vec![text(NAME,n),text(AUTHORITIES,a)]}).collect()}}
}
"""


def providers():
    code = source("app_provider")
    consts = "use crate::core::constants::android::manifest::{AUTHORITIES, SYNCABLE};"
    methods = part(code, "impl Manifest {", "\n}") + "\n}\n" if "\nimpl Manifest {" in code else ""
    return elements() + consts + PROVIDERS + methods + "\n".join(function(code, n) for n in (
        "provider_info", "provider_classes", "provider_class", "shares", "declarations", "declared_name"))


class ComponentProjection(unittest.TestCase):
    def test_package_name_segments(self):
        check = function(source("manifest"), "is_package_name").replace("pub(super) ", "")
        pilot(FRESH_COUNTER + check + r"""
fn main() {
    let parts = ["", "a", "Z19_", "_app", "9", "a-b", "é", "a0", "abc"];
    let mut allocations = 0;
    for a in parts {
        let names = std::iter::once(a.to_owned())
            .chain(parts.map(|b|format!("{a}.{b}")))
            .chain(parts.into_iter().flat_map(|b|parts.map(|c|format!("{a}.{b}.{c}"))));
        for name in names {
            let segments: Vec<_> = name.split('.').collect();
            let expected = segments.len() >= 2 && segments.iter().all(|s| {
                let mut chars = s.chars();
                chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            FRESH.store(0,Relaxed);
            let valid = is_package_name(&name);
            allocations += FRESH.load(Relaxed);
            assert_eq!(valid, expected, "{name:?}");
        }
    }
    assert_eq!(allocations,0);
}
""")

    def test_service_names(self):
        lookup = function(source("app_service"), "declared")
        pilot(elements() + r"""
struct Manifest { package:String }
struct ServiceDeclaration { attributes:Vec<Attribute> }
""" + lookup + r"""
fn main(){
    let m=Manifest{package:"org.app".into()};
    let mut rows:Vec<_>=(0..32).map(|i|ServiceDeclaration{
        attributes:vec![text(NAME,&format!(".A{i}"))],
    }).collect();
    for tag in ["service","receiver"] {
        for form in [".A31","A31","org.app.A31"] {
            rows[31].attributes=vec![text(NAME,form)];
            FRESH.store(0,Relaxed);
            let found = declared(&m,tag,&rows,"org.app.A31").unwrap().unwrap().0;
            let cost = FRESH.load(Relaxed);
            assert!(std::ptr::eq(found,&rows[31]));
            assert!(declared(&m,tag,&rows,"org.app.Absent").unwrap().is_none());
            assert_eq!(cost,0);
        }
        for (invalid,kind) in [
            (vec![],io::ErrorKind::InvalidData),
            (vec![text(NAME,"")],io::ErrorKind::InvalidData),
            (vec![field(NAME,Value::Reference(7))],io::ErrorKind::Unsupported),
            (vec![text(NAME,"A0")],io::ErrorKind::Unsupported),
        ] {
            rows[31].attributes=invalid;
            assert_eq!(declared(&m,tag,&rows,"org.app.A0").err().unwrap().kind(),kind);
        }
    }
}
""")

    def test_every_provider_in_one_pass(self):
        parts = (PACKAGE / "app_components.rs").read_text()
        body = region(parts, "if flags & GET_PROVIDERS", "\n    Ok(())")
        pilot(providers() + r"""
const GET_PROVIDERS:i64=8;
#[derive(Default)]struct Info{providers:Option<Vec<String>>}
fn some<T>(v:Vec<T>)->Option<Vec<T>>{(!v.is_empty()).then_some(v)}
fn all(manifest:&Manifest,flags:i64)->io::Result<Option<Vec<String>>>{
    let (app,shared)=(&(),flags&!GET_PROVIDERS);
    let mut info=Info::default();
""" + body + r"""
    Ok(info.providers)
}
fn main(){
    let names:Vec<_>=(0..32).map(|i|(format!(".P{i:02}"),format!("org.app.a{i:02}"))).collect();
    let names:Vec<_>=names.iter().map(|(a,b)|(a.as_str(),b.as_str())).collect();
    let mut m=make(&names);
    FRESH.store(0,Relaxed);PROJECTED.store(0,Relaxed);
    let found=all(&m,8).unwrap().unwrap();
    let (used,projected)=(FRESH.load(Relaxed),PROJECTED.load(Relaxed));
    assert_eq!(found,(0..32).map(|i|format!("org.app.P{i:02}")).collect::<Vec<_>>());
    m.declared.private_providers[3].attributes.push(field(SYNCABLE,Value::Bool(true)));
    assert_eq!(all(&m,8).unwrap().unwrap().len(),31);
    assert_eq!(all(&m,9).unwrap().unwrap().len(),32);
    // An unreadable name is refused before any projection, a repeated class
    // when its turn comes, and an unmodelled value by its own projection.
    PROJECTED.store(0,Relaxed);
    m.declared.private_providers[31].attributes[0]=field(NAME,Value::Reference(7));
    assert_eq!(all(&m,8).unwrap_err().to_string(),"provider name");
    assert_eq!(PROJECTED.load(Relaxed),0);
    m.declared.private_providers[31].attributes[0]=text(NAME,"org.app.P02");
    assert_eq!(all(&m,8).unwrap_err().to_string(),"provider absent or declared twice");
    assert_eq!(PROJECTED.load(Relaxed),2);
    m.declared.private_providers.pop();
    assert_eq!(all(&m,8).unwrap_err().kind(),io::ErrorKind::Unsupported);
    assert!(all(&make(&[]),8).unwrap().is_none());
    assert!(all(&make(&[]),0).unwrap().is_none());
    println!("32 providers: {projected} projections, {used} allocations");
    assert_eq!(projected,32);
    // Three lists, two blocks per name read twice by class and projection.
    assert_eq!(used,2+4*32);
}
""")

    def test_authority_without_copies(self):
        pilot(providers() + r"""
fn main(){
    let names:Vec<_>=(0..32).map(|i|(format!(".P{i:02}"),format!("org.app.a{i:02};x{i:02}"))).collect();
    let names:Vec<_>=names.iter().map(|(a,b)|(a.as_str(),b.as_str())).collect();
    let mut m=make(&names);
    FRESH.store(0,Relaxed);
    assert_eq!(provider_class(&m,"absent").unwrap(),None);
    let absent=FRESH.swap(0,Relaxed);
    assert_eq!(provider_class(&m,"x31").unwrap().as_deref(),Some("org.app.P31"));
    let last=FRESH.swap(0,Relaxed);
    assert_eq!(provider_info(&m,(),"org.app.P31",0).unwrap().as_deref(),Some("org.app.P31"));
    let info=FRESH.swap(0,Relaxed);
    assert!(provider_info(&m,(),"org.app.P99",0).is_err());
    m.declared.private_providers[9].attributes[1]=field(AUTHORITIES,Value::Reference(3));
    assert_eq!(provider_class(&m,"x31").unwrap_err().kind(),io::ErrorKind::Unsupported);
    assert_eq!(provider_class(&m,"x08").unwrap().as_deref(),Some("org.app.P08"));
    m.declared.private_providers[2].attributes[0]=field(NAME,Value::Reference(3));
    assert_eq!(provider_class(&m,"x02").unwrap(),None);
    assert_eq!(provider_info(&m,(),"org.app.P03",0).unwrap().as_deref(),Some("org.app.P03"));
    println!("absent {absent}, last {last}, info {info}");
    assert_eq!([absent,last,info],[0,2,2]);
}
""")

    def test_qualified_comparison(self):
        pilot(elements() + r"""
fn main(){
    let names=["",".","..",".A","A","a.A","org.app","org.app.A",".A.B","A.","$A","A$B",".é"];
    let classes=["","org.app","org.app.","org.app..","org.app.A","A","a.A",".A","org.app.A.B","A.","org.app.$A",
        "org.app.A$B","org.app.é","org.appA","org.app.org.app"];
    for name in names{
        let attributes=[text(NAME,name)];
        let element=Element{tag:"x",attributes:&attributes};
        for class in classes{
            let expected=class_name("org.app",Some(name.into())).as_deref()==Some(class);
            FRESH.store(0,Relaxed);
            assert_eq!(element.is_class("org.app",class).unwrap(),expected,"{name:?} {class:?}");
            assert_eq!(FRESH.load(Relaxed),0);
        }
    }
    let none=Element{tag:"x",attributes:&[]};
    assert!(!none.is_class("org.app","org.app.A").unwrap());
    let wrong=[field(NAME,Value::Int(1))];
    assert!(Element{tag:"x",attributes:&wrong}.is_class("p","p.A").is_err());
}
""")

    def test_repeated_filters_of_one_activity(self):
        code = (PACKAGE / "authority/components.rs").read_text()
        projection = (PACKAGE / "authority/projection.rs").read_text()
        methods = part(code, "    pub(crate) fn matching_activity(", "\n    }") + "\n    }\n"
        methods += part(projection, "    pub(super) fn own(", "\n    }") + "\n    }\n"
        for name in ("direct_activity", "bound"):
            if f"pub(super) fn {name}(" in projection:
                methods += part(projection, f"    pub(super) fn {name}(", "\n    }") + "\n    }\n"
        pilot(FRESH_COUNTER + r"""
use std::io;
static READS:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Default)]struct Component{enabled:bool,exported:bool,process_name:Option<String>}
#[derive(Clone,Default)]struct Item{package_name:Option<String>}
struct Declaration{name:String,enabled:bool,is_alias:bool}
#[derive(Clone)]struct Filter{activity:usize,narrowed:bool,action:&'static str}
struct Wanted<'a>(&'a str);
impl Filter{fn accepts(&self,wanted:&Wanted<'_>)->bool{self.action==wanted.0}}
struct Declared{activity_filters:Vec<Filter>}
struct Manifest{package:String,activity_declarations:Vec<Declaration>,declared:Declared}
impl Manifest{fn component_enabled(&self,_:&str,declared:bool)->bool{declared}}
struct State{app_id:i32}
struct Installed{manifest:Manifest,state:State}
struct PackageAuthority{packages:Vec<Installed>,low_ram:bool}
mod parcel_info{
    pub struct ApplicationInfo{pub uid:i32,pub item:super::Item,pub target_sdk_version:i32}
    pub struct ActivityInfo{pub component:super::Component,pub launch_mode:i32,pub document_launch_mode:i32}
}
mod app_info{
    use super::*;
    pub fn activity_info(_:&Manifest,_:&parcel_info::ApplicationInfo,_:bool,class:&str,_:i64)->io::Result<Option<parcel_info::ActivityInfo>>{
        READS.fetch_add(1,Relaxed);
        Ok(Some(parcel_info::ActivityInfo{launch_mode:0,document_launch_mode:0,
            component:Component{enabled:true,exported:class!="p.Private",process_name:Some("p".into())}}))
    }
}
#[derive(Debug)]struct Refusal;
fn unanswered(_:impl Into<String>)->Refusal{Refusal}
impl PackageAuthority{
""" + methods.replace("pub(super) ", "") + r"""
}
fn main(){
    let filter=|activity,action|Filter{activity,narrowed:false,action};
    let names=["p.Main","p.Private","p.Other","p.Alias"];
    let mut own=PackageAuthority{low_ram:false,packages:vec![Installed{state:State{app_id:10001},manifest:Manifest{
        package:"p".into(),
        activity_declarations:names.iter().map(|n|Declaration{name:(*n).into(),enabled:true,is_alias:*n=="p.Alias"}).collect(),
        declared:Declared{activity_filters:[vec![filter(0,"view");6],vec![filter(1,"view"),filter(2,"send"),filter(0,"two"),filter(2,"two"),filter(3,"alias")]].concat()},
    }}]};
    let mut app=parcel_info::ApplicationInfo{uid:10001,target_sdk_version:35,item:Item{package_name:Some("p".into())}};
    let find=|own:&PackageAuthority,app:&_,action:&str|{
        READS.store(0,Relaxed);
        let found=own.matching_activity(app,"p",&Wanted(action));
        (found.map_err(|e|e.kind()),READS.load(Relaxed))
    };
    let (view,reads)=find(&own,&app,"view");
    assert_eq!(view,Ok(Some("p.Main".into())));
    assert_eq!(find(&own,&app,"send").0,Ok(Some("p.Other".into())));
    for ambiguous in ["two","alias"]{assert_eq!(find(&own,&app,ambiguous).0,Ok(None));}
    // The app before 34 also reaches its own private activity: two answers.
    app.target_sdk_version=33;assert_eq!(find(&own,&app,"view").0,Ok(None));app.target_sdk_version=35;
    // A late filter outside the profile still makes the answer uncertain.
    own.packages[0].manifest.declared.activity_filters[5].narrowed=true;
    assert_eq!(find(&own,&app,"view").0,Ok(None));
    for uid in [-1,10002]{app.uid=uid;assert_eq!(find(&own,&app,"view").0,Err(io::ErrorKind::PermissionDenied));}
    app.uid=10001;app.item.package_name=None;
    assert_eq!(find(&own,&app,"view").0,Err(io::ErrorKind::PermissionDenied));
    println!("six filters of one activity: {reads} projections");
    assert_eq!(reads,2);
}
""")
