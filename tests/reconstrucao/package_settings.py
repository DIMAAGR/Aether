"""AET-247. Package projections over synthetic APK entries and immutable ABX."""
import unittest

from .account_choice import counter, part
from .properties_area import METER
from .selecao import PACKAGE, function, pilot


def settings(name="mod"):
    return (PACKAGE / "settings" / name).with_suffix(".rs").read_text()


def native(main):
    src = settings("initial/libraries")
    adapters = settings("initial/mod")
    # Both frozen adapters still exercise the production selectors.
    abi = part(src, "// An admitted app", "/// NativeLibrariesIterator")
    abi += part(adapters, "#[cfg(test)]\nfn app_abi", "#[test]")
    selection = part(src, "/// NativeLibrariesIterator", "impl<'a> Application")
    selection += part(adapters, "#[cfg(test)]\nfn copied_libraries", "#[test]")
    methods = part(src, "    /// The ABI of the whole app", "    pub(crate) fn inventory(")
    methods += part(src, "    /// Libraries that NativeLibraryHelper", "    pub(crate) fn code_path(")
    abi = abi.replace("#[cfg(test)]", "")
    selection = selection.replace("#[cfg(test)]", "")
    pilot(METER + r"""
static ENUM:AtomicUsize=AtomicUsize::new(0);
mod android {pub mod package {
use std::io;
struct NativeLibrary{abi:String,path:String,stored:bool,data_offset:u64}
impl NativeLibrary {fn page_aligned(&self)->bool{self.data_offset%16384==0}}
struct Inventory{manifest:i32,native:Vec<NativeLibrary>}
impl Inventory {
    pub fn abis(&self)->Vec<&str>{
        crate::ENUM.fetch_add(1,crate::Relaxed);
        let mut names:Vec<_>=self.native.iter().map(|n|n.abi.as_str()).collect();
        names.sort_unstable();names.dedup();names
    }
}
mod app_info{
    pub const FLAG_EXTRACT_NATIVE_LIBS:i32=1;
    pub struct Info{pub flags:i32}
    pub fn scan_info_with_libraries(m:&i32,_:Option<&()>)->std::io::Result<Info>{
        if *m<0{return Err(std::io::ErrorKind::InvalidData.into())}
        Ok(Info{flags:*m})
    }
}
struct Split<'a>{native:&'a[NativeLibrary],bytes:&'a[u8]}
struct Application<'a>{inventory:&'a Inventory,apk:&'a[u8],libraries:Option<()>,splits:&'a[Split<'a>]}
""" + abi + selection + "impl<'a> Application<'a>{\n" + methods + r"""}
fn lib(abi:&str,path:&str,stored:bool,data_offset:u64)->NativeLibrary{
    NativeLibrary{abi:abi.into(),path:path.into(),stored,data_offset}
}
pub fn run(){
    use crate::{measured,ENUM,Relaxed};
    use std::io::ErrorKind::{Unsupported,InvalidData};
    let arm="arm64-v8a";
""" + main + "\n}}}\nfn main(){android::package::run()}")


def java_hash():
    return function((PACKAGE.parent / "binder/bundle/validation.rs").read_text(), "java_hash")


class PackageSettings(unittest.TestCase):
    def test_abi(self):
        native(r"""
    let mut base=Inventory{manifest:-1,native:vec![]};
    let parts=[Split{native:&[],bytes:b"empty"}];
    let app=Application{inventory:&base,apk:b"base",libraries:None,splits:&parts};
    assert!(app.abi().unwrap().is_none());
    assert!(app.extracted_libraries().unwrap().is_none());
    base.native.push(lib("x86","bin",false,1));
    let bad=Application{inventory:&base,apk:b"base",libraries:None,splits:&parts};
    assert_eq!(bad.abi().unwrap_err().kind(),Unsupported);
    let extra=[lib(arm,"lib/x.so",true,0),lib(arm,"lib/y.so",true,0)];
    let parts=[Split{native:&[],bytes:b"empty"},Split{native:&extra,bytes:b"split"}];
    let mixed=Application{inventory:&base,apk:b"base",libraries:None,splits:&parts};
    ENUM.store(0,Relaxed);
    let (got,cost)=measured(||mixed.abi());
    assert_eq!(got.unwrap().as_deref(),Some(arm));
    assert_eq!(mixed.extracted_libraries().err().unwrap().kind(),InvalidData);
    println!("abi cost {cost:?}, inventory.abis {}",ENUM.load(Relaxed));
    assert_eq!(ENUM.load(Relaxed),0);
    assert_eq!(cost,(0,0));
""")

    def test_libraries(self):
        native(r"""
    let mut base=Inventory{manifest:1,native:vec![lib(arm,"lib/libA.so",false,1),
        lib("x86","lib/libwrong.so",false,2),lib(arm,"lib/not.so",true,0)]};
    let one=[lib(arm,"lib/libB.so",true,4096)];
    let two=[lib(arm,"lib/libC.so",true,16384)];
    let parts=[Split{native:&one,bytes:b"first"},Split{native:&two,bytes:b"last"}];
    let app=Application{inventory:&base,apk:b"base",libraries:None,splits:&parts};
    let (result,cost)=measured(||app.extracted_libraries());
    let got=result.unwrap().unwrap();
    assert_eq!(got.iter().map(|(b,l)|(*b,l.path.as_str())).collect::<Vec<_>>(),
        [(b"base".as_slice(),"lib/libA.so"),(b"first","lib/libB.so"),(b"last","lib/libC.so")]);
    base.manifest=0;
    let read=|v:&Inventory,parts:&[Split<'_>]|{
        let app=Application{inventory:v,apk:b"base",libraries:None,splits:parts};
        app.extracted_libraries().map(|v|v.unwrap().iter().map(|(b,_)|b.to_vec()).collect::<Vec<_>>())
    };
    assert_eq!(read(&base,&parts).unwrap_err().kind(),Unsupported);
    base.native.remove(0);
    assert_eq!(read(&base,&parts).unwrap(),[b"first"]);
    assert!(read(&base,&parts[1..]).unwrap().is_empty());
    for (stored,offset) in [(true,1),(false,4096)]{
        let late=[lib(arm,"lib/libD.so",stored,offset)];
        let split=[Split{native:&one,bytes:b"a"},Split{native:&late,bytes:b"b"}];
        assert_eq!(read(&base,&split).unwrap_err().kind(),Unsupported);
    }
    println!("three APKs cost {cost:?}");
    assert_eq!(cost.0,1);
""")

    def test_roster(self):
        src = settings("listing")
        pilot(METER + r"""
mod app_info {
    pub const PRIVATE_FLAG_PRIVILEGED:i32=1;
    pub const PRIVATE_FLAG_PRODUCT:i32=2;
    pub const PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY:i32=4;
    pub const PRIVATE_FLAG_PROFILEABLE_BY_SHELL:i32=8;
    pub const PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE:i32=16;
    pub const FLAG_SYSTEM:i32=1;
    pub const FLAG_DEBUGGABLE:i32=2;
}
mod settings {
use std::{io,collections::BTreeMap};
type Attributes<'a>=BTreeMap<&'a[u8],(u8,&'a[u8])>;
""" + src[src.index("fn system_se_info"):] + r"""
pub fn run(){
    let flags=3u32.to_be_bytes();
    let version=7i64.to_be_bytes();
    let sdk=35u32.to_be_bytes();
    let uid=1000u32.to_be_bytes();
    let mut roster=String::with_capacity(1024);
    let mut total=0;
    for (name,private,id,identity,data,se) in [
        ("android",5,"sharedUserId","- 1000","/data/system","platform:privapp"),
        ("dev.test",26,"userId","1000 -","/data/user_de/0/dev.test","default"),
        ("dev.sandbox",0,"userId","1000 -","/data/user/0/dev.sandbox","sdk_sandbox"),
    ] {
        let private_bytes=u32::to_be_bytes(private);
        let mut fields:Attributes=BTreeMap::from([
            (b"publicFlags".as_slice(),(6,flags.as_slice())),
            (b"privateFlags",(6,&private_bytes)),
            (b"version",(8,&version)),
            (b"targetSdkVersion",(6,&sdk)),
            (b"codePath",(2,b"/system/app/foo")),
            (id.as_bytes(),(6,&uid))
        ]);
        roster.clear();
        let (row,cost)=crate::measured(||system_row(name,&fields,"dev.app","dev.sandbox",&mut roster));
        total+=cost.0;
        let partition=if private&2!=0{"product"}else{"system"};
        let shell=u8::from(private&8!=0);
        assert_eq!(row.unwrap().unwrap(),format!(
            "{name} 1000 1 {data} {se}:targetSdkVersion=35:partition={partition} none {shell} 7 1 @system\n"));
        assert_eq!(roster,format!("{name} {identity} 7 35 3 {private} /system/app/foo\n"));
        fields.insert(if id=="userId"{b"sharedUserId"}else{b"userId"},(6,&uid));
        let saved=roster.clone();
        assert_eq!(system_row(name,&fields,"dev.app","dev.sandbox",&mut roster)
            .unwrap_err().kind(),crate::InvalidData);
        assert_eq!(saved,roster);
        assert!(system_row("bad name",&fields,"dev.app","dev.sandbox",&mut roster).is_err());
    }
    println!("three system rows allocations {total}");
    assert!(total<=6);
}
}
fn main(){settings::run()}
""")

    def test_domains(self):
        src = settings("domains").split("#[cfg(test)]")[0]
        count = counter(java_hash(), "fn java_hash(key: &str) -> i32 {", "HASH")
        label = function((PACKAGE.parent / "uuid.rs").read_text(), "label")
        pilot(METER + r"""
static HASH:AtomicUsize=AtomicUsize::new(0);
mod android {
pub mod binder{pub mod bundle{
""" + count + "\n}}\npub mod uuid{\n" + label.replace("pub(super)", "pub(crate)") + r"""
}}
mod manifest{pub fn is_package_name(name:&str)->bool{name.contains('.')}}
mod settings{
mod entry{
    #[derive(Default)]
    pub struct Document(pub Vec<(u8,&'static[u8],Vec<u8>)>);
    impl Document{
        pub fn emit(&mut self,tag:u8,key:&'static[u8],v:&[u8])->std::io::Result<()>{
            self.0.push((tag,key,v.to_vec()));Ok(())
        }
    }
}
mod domains{
""" + src + r"""
pub fn run(){
    use crate::{HASH,Relaxed};
    let mut set=Domains::default();
    let names=["dev.BB","android","dev.Aa","dev.apex","dev.zz","dev.a"];
    let mut ids=vec![];
    for (i,name) in names.iter().enumerate(){
        let id=(i as u128+1).to_be_bytes();
        ids.push(set.add(name,id,i==3,i==4).unwrap().to_vec());
    }
    let mut doc=Document::default();set.write(&mut doc).unwrap();
    let calls=HASH.load(Relaxed);
    let mut active=vec![];let mut legacy=vec![];
    let mut first=true;
    for (_,k,v) in &doc.0{
        if *k==b"domain-verifications-legacy"{first=false;}
        if *k==b"packageName"{
            let name=std::str::from_utf8(v).unwrap();
            if first{active.push(name)}else{legacy.push(name)}
        }
    }
    let mut sorted:Vec<_>=names.iter().copied().filter(|n|*n!="dev.apex").collect();
    sorted.sort_by_key(|n|(java_hash(n),*n));
    assert_eq!(legacy,sorted);
    let mut order:Vec<_>=(0..names.len()).collect();
    order.sort_by_key(|&i|state_hash(java_hash(names[i]),(i as u128+1).to_be_bytes(),i==4));
    assert_eq!(active,order.iter().map(|&i|names[i]).collect::<Vec<_>>());
    assert_eq!(doc.0.iter().filter(|(_,k,_)|*k==b"id").map(|(_,_,v)|v).collect::<Vec<_>>(),
        order.iter().map(|&i|&ids[i]).collect::<Vec<_>>());
    let mut dup=Domains::default();
    dup.add("dev.Aa",[0;16],false,false).unwrap();
    assert!(dup.add("dev.BB",[1;16],false,false).is_err()); // same hash, same UUID xor
    assert!(dup.add("dev.Aa",[2;16],true,true).is_err());
    assert!(dup.add("dev.other",[0;16],true,true).is_err());
    assert!(dup.add("bad",[3;16],true,true).is_err());
    assert_eq!(dup.active.len(),1);
    println!("domains hash calls {calls}");
    assert_eq!(calls,names.len());
}}
pub fn run(){domains::run()}
}
fn main(){settings::run()}
""".replace("state_hash(java_hash(names[i]),", "state_hash(names[i]," if "fn state_hash(name: &str" in src else "state_hash(java_hash(names[i]),"))

    def test_records(self):
        xml = (PACKAGE.parent / "binary_xml.rs").read_text().split("#[cfg(test)]")[0]
        xml = xml.replace('#[cfg(feature = "keystore")]', '')
        xml = xml.replace('#[cfg(any(test, feature = "keystore"))]', '')
        xml = counter(xml, part(xml, "pub(super) fn named_records<'a>(", "\n    read_records"), "PASSES")
        projections = part(settings(), "use super::super::binary_xml", "\n#[cfg(test)]\npub(crate) use tests")
        for unit in ("identity", "listing", "restrictions"):
            projections += "\n" + settings(unit).split("use super::*;", 1)[1]
        projections = projections.replace("#[cfg(test)]", "")
        writer = part(settings("entry"), "#[derive(Default)]", "pub(super) fn start_package")
        tail = part(settings("initial/publication"), "// Reopen through", "\n    }\n}")
        pilot(METER + r"""
static PASSES:AtomicUsize=AtomicUsize::new(0);
static CHANGE:AtomicUsize=AtomicUsize::new(0);
mod shared{pub mod algorithms{pub mod digest{
    pub fn sha256_hex(b:&[u8])->String{
        assert!(b.is_empty());
        "db6190e907b04196b7dde7016675b61fe00db55c462442577a22c383731eac05".into()
    }
}}}
mod android{
mod binder{pub mod bundle{
""" + java_hash() + "\n}}\nmod binary_xml{\n" + xml + r"""
}
pub mod package{
mod authority{
    pub struct SystemPackages{pub sdk_sandbox:&'static str}
    pub const SYSTEM_PACKAGE_NAMES:&[&str]=&[];
}
mod system_config{
    pub struct Collector;
    impl Collector{pub fn package_list_gids(&self)->std::io::Result<Vec<u8>>{Ok(vec![])}}
}
mod parcel_info{
    pub struct Item{pub package_name:Option<String>}
    pub struct ApplicationInfo{pub item:Item,pub uid:i32,pub scan_source_dir:Option<String>,
        pub long_version_code:i64,pub target_sdk_version:i32}
    impl ApplicationInfo{
        pub fn package_list_row(&self,_:&[u32],_:Option<&str>)->std::io::Result<String>{Ok("app\n".into())}
    }
}
mod app_info{
    use super::parcel_info::*;
    pub const APPLICATION_UIDS:std::ops::Range<u32>=10000..20000;
    pub const FLAG_SYSTEM:i32=1;pub const FLAG_DEBUGGABLE:i32=2;
    pub const PRIVATE_FLAG_DEFAULT_TO_DE_STORAGE:i32=4;pub const PRIVATE_FLAG_PROFILEABLE_BY_SHELL:i32=8;
    pub const PRIVATE_FLAG_PRIVILEGED:i32=16;pub const PRIVATE_FLAG_PRODUCT:i32=32;
    pub const PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY:i32=64;
    #[derive(Clone,Debug,PartialEq)]
    pub struct PackageState{pub app_id:i32,pub code_path:String,pub first_install_time:i64,
        pub stopped:bool,pub last_update_time:i64,pub primary_cpu_abi:Option<String>,pub se_info:String,pub splits:Vec<()>}
    pub fn default_se_info(_:i32)->String{"default".into()}
    pub fn application_info_with_libraries(_:(),state:&PackageState,_:u32,_:u32,_:Option<&()>)->std::io::Result<ApplicationInfo>{
        let mut info=ApplicationInfo{item:Item{package_name:Some("dev.app".into())},uid:state.app_id,
            scan_source_dir:Some(state.code_path.clone()),long_version_code:7,target_sdk_version:35};
        match crate::CHANGE.load(crate::Relaxed){
            1=>info.long_version_code+=1,2=>info.target_sdk_version+=1,3=>info.uid+=1,
            4=>info.scan_source_dir=None,5=>info.item.package_name=Some("dev.other".into()),_=>()}
        Ok(info)
    }
}
pub mod settings{
""" + projections + r"""
pub mod initial{
use std::{io,collections::BTreeMap};
use crate::android::binary_xml::intern;
use super::super::{authority::SystemPackages,app_info,system_config::Collector};
""" + writer + r"""
struct Product{profile:SystemPackages,rules:Collector}
struct PackageFiles{packages:Vec<u8>,restrictions:Vec<u8>,list:String}
struct Ids{app:u32}
struct Scan{ids:Ids}
struct App{libraries:Option<()>}
struct Installed{data:Option<[u64;2]>}
impl Product{
fn files(self,packages:Vec<u8>,restrictions:Vec<u8>)->io::Result<PackageFiles>{
    let bad=io::ErrorKind::InvalidData;
    let manifest=();let installed_ms=31;let name="dev.app";let version=7;let target=35;
    let app=App{libraries:None};let scan=Scan{ids:Ids{app:10001}};
    let installed_app=Installed{data:Some([9,10])};
""" + tail + r"""
}}
fn document(is_app:bool)->io::Result<Vec<u8>>{
    let (outer,inner)=if is_app{(b"packages".as_slice(),b"package".as_slice())}
        else{(b"package-restrictions".as_slice(),b"pkg".as_slice())};
    let mut d=Document::default();d.bytes.extend(b"ABX\0\x10");
    d.emit(0x32,outer,&[])?;d.emit(0x32,inner,&[])?;d.emit(0x2f,b"name",b"dev.app")?;
    if is_app{
        d.emit(0x6f,b"userId",&10001u32.to_be_bytes())?;
        d.emit(0x6f,b"publicFlags",&0u32.to_be_bytes())?;
        d.emit(0x8f,b"version",&7i64.to_be_bytes())?;
        d.emit(0x6f,b"targetSdkVersion",&35u32.to_be_bytes())?;
        d.emit(0x2f,b"codePath",b"/data/app/~~AAAAAAAAAAAAAAAAAAAAAA==/dev.app-BBBBBBBBBBBBBBBBBBBBBB==")?;
        d.emit(0x9f,b"ut",&31i64.to_be_bytes())?;
    }else{
        d.emit(0x9f,b"first-install-time",&31i64.to_be_bytes())?;
        d.emit(0x8f,b"ceDataInode",&9i64.to_be_bytes())?;d.emit(0x8f,b"deDataInode",&10i64.to_be_bytes())?;
        d.emit(0xcf,b"stopped",&[])?;d.emit(0xcf,b"nl",&[])?;
    }
    d.emit(0x33,inner,&[])?;d.emit(0x33,outer,&[])?;d.bytes.push(0x11);
    Ok(d.bytes)
}
pub fn run(){
    let p=document(true).unwrap();let r=document(false).unwrap();
    let fresh=||Product{profile:SystemPackages{sdk_sandbox:"dev.box"},rules:Collector};
    let got=fresh().files(p.clone(),r.clone()).unwrap();
    let count=crate::PASSES.load(crate::Relaxed);
    assert_eq!(got.packages,p);assert_eq!(got.restrictions,r);assert_eq!(got.list,"app\n");
    let state=super::package_state(&p,&r,"dev.app",7,35).unwrap();
    assert!(state.package.stopped);
    for (i,expected) in [io::ErrorKind::InvalidData,io::ErrorKind::InvalidData,io::ErrorKind::Unsupported,
        io::ErrorKind::Unsupported,io::ErrorKind::NotFound].into_iter().enumerate(){
        crate::CHANGE.store(i+1,crate::Relaxed);
        assert_eq!(fresh().files(p.clone(),r.clone()).err().unwrap().kind(),expected);
    }
    assert!(super::package_state(&p[..p.len()-3],&r,"dev.app",7,35).is_err());
    println!("named_records {count}");assert_eq!(count,2);
}
}}}}
fn main(){android::package::settings::initial::run()}
""")

    def test_stamps(self):
        src = settings("initial/mod")
        dates = part(src, "#[derive(Clone, Copy)]\nstruct Stamp {" if "#[derive(Clone, Copy)]\nstruct Stamp {" in src else "struct Stamp {", "pub(crate) struct Application")
        dates = dates.replace("#[cfg(test)]", "")
        src = settings("initial/publication")
        fresh = part(src, "        let packages =", "        use crate::android::installd::DataRequest;")
        update = part(src, "        let domains = crate::android::binary_xml::domain_ids(before)?;", "\n    }\n}")
        writer = part(src, "impl Scan<'_> {", "            if let Some(i) = index {")
        pilot(METER + r"""
use std::{io,collections::BTreeMap};
static NAMES:AtomicUsize=AtomicUsize::new(0);
static DOMAINS:AtomicUsize=AtomicUsize::new(0);
mod android{pub mod binary_xml{
    pub fn domain_ids(_:&[u8])->std::io::Result<std::collections::BTreeMap<Vec<u8>,[u8;16]>>{
        Ok(["android","dev.z","dev.a","dev.app","dev.apex"].into_iter().enumerate()
            .map(|(i,s)|(s.as_bytes().to_vec(),[i as u8;16])).collect())
    }
}}
type Records<'a>=BTreeMap<&'a[u8],i64>;
fn time(old:&i64,key:&[u8])->io::Result<i64>{assert_eq!(key,b"ut");Ok(*old)}
mod fixture{
use super::*;
""" + java_hash() + dates + r"""
struct ImageApk{package:&'static str,modified_ms:i64}
impl ImageApk{fn name(&self)->&str{NAMES.fetch_add(1,Relaxed);self.package}}
struct Declared{auto_verify:bool}
struct Manifest{package:String,declared:Declared}
struct Inventory{manifest:Manifest}
struct Application<'a>{inventory:&'a Inventory,signing:()}
impl Application<'_>{fn abi(&self)->io::Result<()>{Ok(())}}
type Document=Vec<u8>;
struct Scan<'a>{entries:&'a [Application<'a>],registry:()}
mod entry{pub fn permissions(_:&mut Vec<u8>,_:&())->std::io::Result<()>{Ok(())}}
mod signing{
    #[derive(Default)]pub struct Tables;
    impl Tables{pub fn install(&mut self,_:&())->std::io::Result<()>{Ok(())}}
}
mod version{
    pub fn start(_:impl FnMut(&str)->std::io::Result<Option<String>>)->std::io::Result<Vec<u8>>{
        Ok(vec![])
    }
}
mod uuid{pub fn random_bytes()->std::io::Result<[u8;16]>{Ok([99;16])}}
#[derive(Default)]struct Domains;
impl Domains{fn add(&mut self,_:&str,id:[u8;16],_:bool,_:bool)->io::Result<u8>{
    DOMAINS.fetch_add(1,Relaxed);Ok(id[0])
}}
""" + writer + r"""
            let _=abi;
            doc.extend([domain,modified_ms as u8,updated_ms as u8]);
        }
        Ok(doc)
    }
}
struct Product<'a>{system:&'a [ImageApk]}
impl Product<'_>{
    fn fresh(&self,scan:&Scan<'_>,app:&Application<'_>)->io::Result<Vec<u8>>{
        let read=|_:&str|Ok(None);let modules=["dev.apex"].into_iter();
        let name=app.inventory.manifest.package.as_str();
        let bad=io::ErrorKind::InvalidData;let modified_ms=39;let installed_ms=40;let _=(name,bad);
""" + fresh + r"""
        Ok(packages)
    }
    fn update(&self,scan:&Scan<'_>,app:&Application<'_>,old:Records<'_>)->io::Result<Vec<u8>>{
        let read=|_:&str|Ok(None);let modules=["dev.apex"].into_iter();
        let manifest=&app.inventory.manifest;let before=&[];
        let bad=io::ErrorKind::InvalidData;let modified_ms=59;let updated_ms=60;let _=manifest;
""" + update + r"""
    }
}
pub fn run(){
    let inventory=Inventory{manifest:Manifest{package:"dev.app".into(),declared:Declared{auto_verify:false}}};
    let app=||Application{inventory:&inventory,signing:()};
    let entries=[app(),app(),app()];
    let scan=Scan{entries:&entries,registry:()};
    let image=|package,modified_ms|ImageApk{package,modified_ms};
    let system=[image("android",11),image("dev.z",12),image("dev.a",13)];
    let old=Records::from([(b"android".as_slice(),21),(b"dev.z",22),(b"dev.a",23)]);
    let product=Product{system:&system};
    let capture=|_:&str|Ok(Stamp{modified_ms:71,updated_ms:72});
    let reference=scan.fresh_document(|_|Ok(None),&system,&app(),std::iter::empty(),capture).unwrap();
    assert_eq!(reference,[99,71,72].repeat(4));
    NAMES.store(0,Relaxed);
    let fresh=product.fresh(&scan,&app()).unwrap();
    let n1=NAMES.swap(0,Relaxed);
    let update=product.update(&scan,&app(),old.clone()).unwrap();
    let n2=NAMES.swap(0,Relaxed);
    let mut order=[("android",0,11,21),("dev.z",1,12,22),("dev.a",2,13,23),("dev.app",3,39,60)];
    order.sort_by_key(|e|java_hash(e.0));
    assert_eq!(fresh,order.iter().flat_map(|e|[99,e.2,40]).collect::<Vec<u8>>());
    assert_eq!(update,order.iter().flat_map(|e|[e.1,if e.1==3{59}else{e.2},e.3]).collect::<Vec<u8>>());
    let mut missing=old;missing.remove(b"dev.z".as_slice());DOMAINS.store(0,Relaxed);
    assert_eq!(product.update(&scan,&app(),missing).unwrap_err().kind(),InvalidData);
    assert_eq!(DOMAINS.load(Relaxed),2+order.iter().position(|e|e.0=="dev.z").unwrap());
    let collision=[image("android",11),image("dev.Aa",12),image("dev.BB",13)];
    DOMAINS.store(0,Relaxed);
    assert_eq!(Product{system:&collision}.fresh(&scan,&app()).unwrap_err().kind(),InvalidData);
    assert_eq!(DOMAINS.load(Relaxed),0);
    println!("image names fresh {n1}, update {n2}");
    assert_eq!((n1,n2),(6,6));
}}
fn main(){fixture::run()}
""")
