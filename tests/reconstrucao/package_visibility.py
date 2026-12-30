"""Package visibility, projection and metadata ownership, using synthetic records."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot

PACKAGE = ROOT / "src/subsystems/android/package"
AUTH = "\n".join((PACKAGE / "authority" / f"{name}.rs").read_text()
                 for name in ("mod", "projection", "state"))
AUTH = AUTH.replace("pub(super) fn reported_signing(", "fn reported_signing(")
PARTS = (PACKAGE / "app_components.rs").read_text()


def region(text, start, stop):
    first = text.index(start)
    return text[first:text.index(stop, first)]


def projection():
    if "fn reported_signing(" not in AUTH:
        return ""
    body = region(AUTH, "    fn reported_signing(", "\n    }") + "\n    }"
    return "impl Installed {\n" + body.replace("super::microg::", "microg::") + "\n}"


class PackageVisibility(unittest.TestCase):
    def test_repeated_query_field(self):
        source = (PACKAGE / "visibility.rs").read_text()
        pilot(FRESH_COUNTER + function(source, "once") + r"""
fn main() {
    for text in ["android.intent.action.SEND", "image/*", "content"] {
        let mut field = None;
        FRESH.store(0, Relaxed);
        for _ in 0..32 { once(&mut field, text).unwrap(); }
        let cost = FRESH.load(Relaxed);
        assert!(once(&mut field, "different").is_err());
        assert_eq!(field.as_deref(), Some(text));
        assert_eq!(cost, 1);
    }
}
""")

    def test_providers(self):
        src = (PACKAGE/"app_provider.rs").read_text()
        pilot(FRESH_COUNTER + function(src,"shares") + r'''
struct Item{name:Option<String>}
struct Component{item:Item,process_name:Option<String>}
struct ProviderInfo{authority:Option<String>,component:Component,init_order:i32}
fn provider(class:&str,authority:&str,process:&str,init_order:i32)->ProviderInfo{
    ProviderInfo{authority:Some(authority.into()),component:Component{
        item:Item{name:Some(class.into())},process_name:Some(process.into())},init_order}
}
struct Manifest{package:String}
fn java_hash(text:&str)->i32{text.bytes().fold(0,|n,x|n*31+i32::from(x))}
fn unsupported(reason:&str)->&str{reason}
fn project(mut providers:Vec<ProviderInfo>)->Result<Vec<ProviderInfo>,&'static str>{
    let process=Some("own");
    let manifest=Manifest{package:String::new()};
''' + region(src,"for (i, provider) in providers.iter()", "/// The provider of") + r'''
fn main(){
    for (class,alias) in [("A","distinct"),("Z","x;b")] {
        let result=project(vec![provider("A","a;b","own",1),provider(class,alias,"other",2)]);
        assert_eq!(result.err(),Some("repeated provider class or authority"));
    }
    let records=vec![provider("A","a;b","own",0),provider("B","bb","own",1),
        provider("Z","cc","other",5),provider("C","dd","own",1)];
    FRESH.store(0,Relaxed);
    let list=project(records).unwrap();
    let cost=FRESH.load(Relaxed);
    assert_eq!(list.iter().map(|p|p.component.item.name.as_deref().unwrap()).collect::<Vec<_>>(),["C","B","A"]);
    assert_eq!(cost,0);
}
''')

    def test_visibility(self):
        src=(PACKAGE/"visibility.rs").read_text()
        pilot(FRESH_COUNTER + r'''
use std::io;
const FILTERED_SINCE:i32=30;
const QUERY_ALL_PACKAGES:&str="all";
mod app_info {pub fn target_sdk(_:&super::Manifest)->std::io::Result<i32>{Ok(34)}}
struct Intent(Option<bool>);
impl Intent{fn matches(&self,_:&Manifest)->Option<bool>{self.0}}
#[derive(Default)]struct Queries{packages:Vec<String>,authorities:Vec<String>,intents:Vec<Intent>,unread:bool}
#[derive(Default)]struct Declared{queries:Queries,provided_java_libraries:Vec<String>}
#[derive(Default)]struct Manifest{declared:Declared,permissions:Vec<String>,package:String}
struct Library{name:String}
impl Manifest{
    fn provided_java_library_names(&self)->io::Result<&[String]>{Ok(&self.declared.provided_java_libraries)}
    fn requested_java_libraries(&self)->io::Result<Vec<Library>>{Ok(vec![Library{name:"lib".into()}])}
}
static OFFERS:AtomicUsize=AtomicUsize::new(0);
fn offers(_:&Manifest,names:&[String])->Option<bool>{
    OFFERS.fetch_add(1,Relaxed);
    match names[0].as_str(){"yes"=>Some(true),"no"=>Some(false),_=>None}
}
''' + function(src,"sees") + r'''
fn main(){
    let mut excess=0;
    for answer in [Some(true),Some(false),None]{
        for authority in ["yes","no","?",""]{
            for library in [true,false]{
                let mut caller=Manifest::default();
                let mut target=Manifest{package:"other".into(),..Default::default()};
                caller.declared.queries.intents.push(Intent(answer));
                if !authority.is_empty(){caller.declared.queries.authorities.push(authority.into())}
                if library{target.declared.provided_java_libraries.push("lib".into())}
                OFFERS.store(0,Relaxed);
                let result=sees(&caller,&target);
                let calls=OFFERS.load(Relaxed);
                if answer==Some(true)||authority=="yes"||library{assert!(result.unwrap())}
                else if answer.is_none()||authority=="?"{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::Unsupported)}
                else{assert!(!result.unwrap())}
                if calls!=usize::from(answer!=Some(true)&&!authority.is_empty()){excess+=1;}
            }
        }
    }
    assert_eq!(excess,0);
}
''')

    def test_trees(self):
        src=(PACKAGE/"permission_decl.rs").read_text()
        pilot(FRESH_COUNTER + r'''
use std::io::{self,ErrorKind};
const DEVICE_SDK:i32=35;
use crate::core::constants::android::manifest::AndroidAttr;
use crate::core::constants::android::identity::PLATFORM_PACKAGE;
enum Value{Str(String),Reference(u32),Int(i64)}
struct Attribute{name:String,value:Value,namespace:Option<String>}
fn attr(name:&str,value:Value)->Attribute{Attribute{name:name.into(),value,namespace:None}}
fn find(attrs:&[Attribute],key:AndroidAttr)->Option<&Value>{attrs.iter().find(|a|a.name==key.name).map(|a|&a.value)}
fn unknown_feature_flag(attrs:&[Attribute])->bool{attrs.iter().any(|a|a.name=="featureFlag")}
#[derive(Default)]struct Declared{permission_trees:Vec<Vec<Attribute>>,permissions:Vec<Vec<Attribute>>}
#[derive(Default)]struct Manifest{package:String,declared:Declared}
''' + region(src,"use crate::core::constants::android::manifest::", "pub(crate) struct Requested").rsplit("#[derive(",1)[0] + r'''
fn main(){
    let mut m=Manifest{package:"app".into(),..Default::default()};
    m.declared.permission_trees=vec![vec![attr("featureFlag",Value::Int(1))],
        vec![attr("name",Value::Str("a.b.c".into()))],vec![attr("name",Value::Str("树.名".into()))]];
    let trees=permission_trees(&m).unwrap();
    assert_eq!(trees.len(),2);
    assert_eq!(trees[0].name,"a.b.c");assert_eq!(trees[1].package,"app");
    FRESH.store(0,Relaxed);
    assert!(definitions(&m).unwrap().is_empty());
    let cost=FRESH.load(Relaxed);
    m.declared.permissions.push(vec![]);
    m.declared.permission_trees.push(vec![attr("name",Value::Reference(1))]);
    assert_eq!(definitions(&m).unwrap_err().kind(),ErrorKind::Unsupported);
    m.declared.permission_trees.push(vec![]);
    m.declared.permission_trees.remove(3);
    assert_eq!(definitions(&m).unwrap_err().to_string(),"<permission-tree> without a name");
    m.declared.permission_trees.pop();
    assert_eq!(definitions(&m).unwrap_err().to_string(),"<permission> without a name");
    assert_eq!(cost,0);
}
''')

    def test_utf8(self):
        src=(PACKAGE/"axml.rs").read_text()
        pilot(FRESH_COUNTER + function(src,"utf8_length") + function(src,"utf8_string") + r'''
fn main(){
    assert_eq!(utf8_string(&[0,0]).as_deref(),Some(""));
    assert_eq!(utf8_string(&[3,5,0xf0,0x9f,0x8c,0x8a,0]).as_deref(),Some("🌊\0"));
    let mut long=vec![0x81,0,0x81,0];long.extend([97;256]);
    assert_eq!(utf8_string(&long).unwrap(),"a".repeat(256));
    FRESH.store(0,Relaxed);
    for bad in [&[0x80][..],&[1,2,0],&[1,1,0xff],&[1,2,0xc0,0x80]]{assert!(utf8_string(bad).is_none());}
    assert_eq!(FRESH.load(Relaxed),0);
}
''')

    def test_dispatch(self):
        wire=(PACKAGE.parent/"binder/wire.rs").read_text().split("#[cfg(test)]")[0]
        prefix=region(AUTH,"fn dispatch(&mut self","RESOLVE_CONTENT_PROVIDER =>")
        pilot(FRESH_COUNTER+"const TYPE_FD:u32=0;mod wire {\n"+wire+"\n}\nuse wire::{Reader,Writer};\n"
              +region(AUTH,"pub(crate) use crate::core::constants::android::interfaces::PACKAGE_MANAGER as DESCRIPTOR;", "const ANSWERED:").replace("pub(super) ","") + r'''
const EX_SECURITY:i32=-1;
#[derive(Debug)]enum Refusal{Exception(i32,String)}
fn unanswered(text:&str)->Refusal{Refusal::Exception(-7,text.into())}
struct Call<'a>{code:u32,parcel:&'a[u8],objects:&'a[u64]}
struct Authority;
impl Authority {
    fn info(&self,_:&Call<'_>,_:&mut Reader<'_>)->Result<Vec<u8>,Refusal>{Ok(Vec::new())}
    fn named(&self,_:&Call<'_>,_:&mut Reader<'_>)->Result<Vec<u8>,Refusal>{Ok(Vec::new())}
''' +prefix+ r'''
    _=>{}
    }
    Ok(reply.bytes)
  }
}
fn main(){
    let mut w=Writer::default();w.interface(DESCRIPTOR);
    let mut call=Call{code:GET_PACKAGE_UID,parcel:&w.bytes,objects:&[0]};
    assert!(matches!(Authority.dispatch(&call),Err(Refusal::Exception(-7,_))));
    call.parcel=&[];
    assert!(matches!(Authority.dispatch(&call),Err(Refusal::Exception(-1,_))));
    call.parcel=&w.bytes;call.objects=&[];
    call.code=QUERY_INTENT_ACTIVITIES;
    assert_eq!(Authority.dispatch(&call).unwrap(),[0;4]);
    FRESH.store(0,Relaxed);
    for code in NAMED.into_iter().chain([GET_PACKAGE_INFO,GET_APPLICATION_INFO,GET_ACTIVITY_INFO,
        GET_RECEIVER_INFO,GET_SERVICE_INFO,GET_PROVIDER_INFO]){
        call.code=code;
        assert!(Authority.dispatch(&call).unwrap().is_empty());
    }
    assert_eq!(FRESH.load(Relaxed),0);
}
''')

    def test_signing(self):
        # Capture the entire projection branch, including a factory-only refusal.
        start=AUTH.index("let mut info =",AUTH.index("if call.code == GET_PACKAGE_INFO {",AUTH.index("let now =",AUTH.index("fn info(")+1)))
        first=AUTH.index("(package.package_info(",start)
        branch=region(AUTH[first:],"map_err(refused)?;", "app_info::complete(").split(";",1)[1]
        flags=region(PARTS,"const GET_ACTIVITIES:","const MATCH_DISABLED:")
        helper=region(PARTS,"impl PackageInfo {","\n}")+"\n}" if "impl PackageInfo {" in PARTS else ""
        complete=region(PARTS,"if flags & (GET_SIGNATURES", "if flags & GET_CONFIGURATIONS") if not helper else region(PARTS,"if PackageInfo::requests_signing", "if flags & GET_CONFIGURATIONS")
        pilot(FRESH_COUNTER + flags + r'''
use std::io;
static REPORTS:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,PartialEq,Debug)]
struct SigningInfo(u8);
impl SigningInfo{fn oldest(&self)->&[u8]{std::slice::from_ref(&self.0)}}
struct App{flags:i32}
pub struct PackageInfo{application_info:Option<App>,signature:Option<Vec<u8>>,signing:Option<SigningInfo>}
struct Manifest{package:String}
struct Installed{manifest:Manifest,signing:Option<SigningInfo>}
struct Authority{microg_compat_enabled:bool}
mod app_info{pub const FLAG_SYSTEM:i32=1;}
mod microg{
    use super::*;
    pub fn effective_signing<'a>(enabled:bool,name:&str,s:&'a SigningInfo)->std::borrow::Cow<'a,SigningInfo>{
        assert_eq!(name,"pkg");REPORTS.fetch_add(1,Relaxed);std::borrow::Cow::Owned(SigningInfo(s.0+u8::from(enabled)))
    }
}
fn unsupported(s:&str)->io::Error{io::Error::new(io::ErrorKind::Unsupported,s.to_owned())}
mod parcel_info{pub type SigningInfo=super::SigningInfo;pub use super::PackageInfo;pub fn package_reply(_:Option<&PackageInfo>)->Option<PackageInfo>{None}}
'''
              + projection() + helper.replace("pub(in crate::subsystems::android::package) ","") + r'''
impl Authority{
fn project(&self,package:&Installed,flags:i64,factory:bool,system:bool)->io::Result<Option<PackageInfo>>{
    let mut info=PackageInfo{application_info:Some(App{flags:i32::from(system)}),signature:None,signing:None};
''' + branch.replace("super::microg::","microg::") + "\nlet signing=effective.as_deref();\n" +complete + r'''
    Ok(Some(info))
}}
fn main(){
    let mut excess=0;
    for enabled in [true,false]{
        for flags in [0,1,0x40,0x08000000,0x08000040]{
            for factory in [false,true]{
                for system in [false,true]{
                    for signing in [None,Some(SigningInfo(9))] {
                        let has=signing.is_some();
                        let package=Installed{manifest:Manifest{package:"pkg".into()},signing};
                        REPORTS.store(0,Relaxed);
                        let result=Authority{microg_compat_enabled:enabled}.project(&package,flags,factory,system);
                        let asks=flags&0x08000040!=0;
                        if factory&&!system{assert!(result.unwrap().is_none());}
                        else if asks&&!has {assert_eq!(result.err().unwrap().kind(),io::ErrorKind::Unsupported);}
                        else{
                            let info=result.unwrap().unwrap();let value=9+u8::from(enabled);
                            assert_eq!(info.signature,(flags&64!=0).then(||vec![value]));
                            assert_eq!(info.signing,(flags&0x08000000!=0).then_some(SigningInfo(value)));
                        }
                        if REPORTS.load(Relaxed)!=usize::from(has&&asks&&(!factory||system)){excess+=1;}
                    }
                }
            }
        }
    }
    assert_eq!(excess,0);
}
''')

    def test_parts(self):
        prefix=region(PARTS,"let app = ","if flags & GET_PERMISSIONS")
        body=region(PARTS,"if flags & GET_ACTIVITIES", "\n    Ok(())")
        pilot(FRESH_COUNTER + r'''
use std::io;
const GET_ACTIVITIES:i64=1;
const GET_RECEIVERS:i64=2;
const GET_SERVICES:i64=4;
const GET_PROVIDERS:i64=8;
const MATCH_DISABLED:i64=16;
const PARTS:i64=15;
type App=String;
struct Activity{name:String,enabled:bool}
#[derive(Default)]struct Declared{private_receivers:Vec<String>,private_services:Vec<String>}
#[derive(Default)]struct Manifest{declared:Declared,activity_declarations:Vec<Activity>,receivers:usize}
impl Manifest{fn component_enabled(&self,_:&str,enabled:bool)->bool{enabled}}
#[derive(Default)]struct Info{application_info:Option<App>,activities:Option<Vec<App>>,
    receivers:Option<Vec<App>>,services:Option<Vec<App>>,providers:Option<Vec<App>>}
fn classes(_:&Manifest,_:&str,list:&[String])->io::Result<Vec<String>>{Ok(list.to_vec())}
fn provider_classes(_:&Manifest)->io::Result<Vec<String>>{Ok(vec!["p".into()])}
impl Manifest{fn provider_infos(&self,names:&[String],a:&App,_:i64)->io::Result<Vec<App>>{Ok(names.iter().map(|_|a.clone()).collect())}}
fn activity_info(_:&Manifest,a:&App,_:bool,_:&str,_:i64)->io::Result<Option<App>>{Ok(Some(a.clone()))}
fn receiver_info(_:&Manifest,a:App,_:&str,_:i64)->io::Result<Option<App>>{Ok(Some(a))}
use receiver_info as service_info;
use receiver_info as provider_info;
fn unsupported(s:&str)->io::Error{io::Error::new(io::ErrorKind::Unsupported,s.to_owned())}
fn invalid(s:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,s.to_owned())}
fn some<T>(v:Vec<T>)->Option<Vec<T>>{(!v.is_empty()).then_some(v)}
fn complete(info:&mut Info,manifest:&Manifest,flags:i64)->io::Result<()>{
    let low_ram=false;
''' +prefix+body+r'''
    Ok(())
}
fn main(){
    let mut m=Manifest::default();let mut info=Info::default();
    assert_eq!(complete(&mut info,&m,15).unwrap_err().kind(),io::ErrorKind::InvalidData);
    info.application_info=Some("original".into());
    FRESH.store(0,Relaxed);
    complete(&mut info,&m,0).unwrap();
    let allocated=FRESH.load(Relaxed);
    m.declared.private_receivers.push("r".into());
    assert_eq!(complete(&mut info,&m,2).unwrap_err().kind(),io::ErrorKind::Unsupported);
    m.receivers=1;m.declared.private_services.push("s".into());
    m.activity_declarations.push(Activity{name:"a".into(),enabled:true});
    complete(&mut info,&m,15).unwrap();
    info.application_info.as_mut().unwrap().clear();
    for items in [info.activities,info.receivers,info.services,info.providers]{assert_eq!(items.unwrap(),["original"]);}
    assert_eq!(allocated,0);
}
''')
