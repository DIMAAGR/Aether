"""R247-CATX. Isolated catalog operations with synthetic entries only."""
import json
import unittest

from .allocations import FRESH_COUNTER
from .constant_modules import CORE
from .selecao import PACKAGE, ROOT, function, pilot


def replace_once(body, marker, value):
    assert body.count(marker) == 1, marker
    return body.replace(marker, value)


def config(main):
    folder = PACKAGE / "system_config"
    source = (folder / "mod.rs").read_text()
    for name in ("libraries", "xml"):
        child = (folder / f"{name}.rs").read_text()
        source = replace_once(source, f"mod {name};", f"mod {name} {{\n{child}\n}}")
    source = source[source.index("use std::{"):].split("\n#[cfg(test)]\nmod tests")[0]
    compat = (PACKAGE / "compat_changes.rs").read_text().split("\n#[cfg(test)]\nmod tests")[0]
    source = replace_once(source, '#[path = "../compat_changes.rs"]\nmod compat_changes;',
                          "mod compat_changes {\n" + compat + "\n}")
    source = source.replace('#[cfg(any(test, feature = "keystore"))]', "")
    source = replace_once(source, "libraries: BTreeMap<String, String>", "libraries: super::Libraries")
    source = replace_once(source, 'let get = |key: &str| {',
                          'let get = |key: &str| { if key=="name"{super::NAMES.fetch_add(1,super::Relaxed);}')
    source = replace_once(source, "(String, String)| k == key)", "(String, String)| {crate::COMPS.fetch_add(1,crate::Relaxed); k == key})")
    pilot(CORE + r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static MAP:AtomicUsize=AtomicUsize::new(0);
static NAMES:AtomicUsize=AtomicUsize::new(0);
static COMPS:AtomicUsize=AtomicUsize::new(0);
mod android {pub mod package{pub const DEVICE_SDK:i32=35;}}
#[derive(Clone,Default)]
struct Libraries(std::collections::BTreeMap<String,String>);
impl Libraries {
    fn insert(&mut self,k:String,v:String){self.0.insert(k,v);}
    fn get(&self,k:&String)->Option<&String>{MAP.fetch_add(1,Relaxed);self.0.get(k)}
    fn contains_key(&self,k:&String)->bool{MAP.fetch_add(1,Relaxed);self.0.contains_key(k)}
}
mod manifest {
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub struct UsesJavaLibrary{pub name:String,pub required:bool}
}
struct Manifest(Vec<manifest::UsesJavaLibrary>);
impl Manifest{
    fn requested_java_libraries(&self)->std::io::Result<Vec<manifest::UsesJavaLibrary>>{
        Ok(self.0.clone())
    }
}
mod config {
""" + source + "\n}\nuse config::*;\n" + main)


def gapps(main):
    root = PACKAGE / "gapps"
    inventory = (root / "inventory.rs").read_text().replace("use sha2::", "use crate::sha2::")
    for name, marker in [
            ("PUSH", "fn push(&mut self, bytes: &[u8]) {"),
            ("GROUP", "pub fn group(self) -> Group {"),
            ("REASON", "pub fn reason(self) -> &'static str {")]:
        inventory = replace_once(inventory, marker, marker + "crate::" + name + ".fetch_add(1,crate::Relaxed);")
    render = (root / "render.rs").read_text()
    codec = (ROOT / "src/shared/codecs/json.rs").read_text()
    writer = "\n".join(function(codec.replace("pub fn quoted(", "pub(crate) fn quoted("), name)
                       for name in ("write_array", "write_quoted", "quoted"))
    pilot(FRESH_COUNTER + CORE + r"""
static PUSH:AtomicUsize=AtomicUsize::new(0);
static GROUP:AtomicUsize=AtomicUsize::new(0);
static REASON:AtomicUsize=AtomicUsize::new(0);
mod shared {
    pub mod algorithms {pub mod digest {
        pub fn digest_hex(n:&usize)->String{n.to_string()}
    }}
    pub mod codecs {
        pub mod zip {pub fn directory_offset(_: &[u8])->Option<u64>{Some(16)}}
        pub mod json {""" + writer + r"""
        }
    }
}
mod sha2{
    pub trait Digest{}
    pub struct Sha256(usize);
    impl Sha256{
        pub fn new()->Self{Self(0)}
        pub fn update(&mut self,b:&[u8]){self.0+=b.len()}
        pub fn finalize(self)->usize{self.0}
    }
}
#[derive(Debug,PartialEq,Eq)]
enum ErrorKind {Conflict}
#[derive(Debug)]
struct GappsError{kind:ErrorKind,message:String}
impl GappsError{
    fn new(kind:ErrorKind,message:String)->Self{Self{kind,message}}
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Component{name:String,group:String,compressed:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Properties{arch:String,sdk:u32,platform:String,variant:String,version:String}
mod inventory {
""" + inventory + "\n}\nuse inventory::*;\nmod render {\n" + render + r"""
}
fn item(c:&str,path:&str,sha:&str,kind:Kind)->Item{
    Item{component:c.into(),path:path.into(),size:1000,sha256:sha.into(),kind}
}
fn catalog(items:Vec<Item>)->Inventory{
    Inventory{
        properties:Properties{arch:"arm64".into(),sdk:35,platform:"15".into(),variant:"X".into(),version:"V".into()},
        sha256:"H".into(),size:7,items,components:vec![Component{name:"C".into(),group:"G".into(),compressed:2}],
        outside:vec!["a\"b".into(),"x\\y".into(),"é".into()]
    }
}
""" + main)


class CatalogCalls(unittest.TestCase):
    def test_libraries(self):
        config(r"""
fn main(){
    let mut c=Collector::new(false);
    c.read("<config><library name='staged' file='a'/><apex-library name='system' file='b'/></config>",Partition::Device).unwrap();
    let ask=|name:&str,required|manifest::UsesJavaLibrary{name:name.into(),required};
    let m=Manifest(vec![ask("staged",true),ask("absent",false),ask("android.ext.adservices",false)]);
    MAP.store(0,Relaxed);
    let proof=c.resolve_java_libraries(&m,&["android.ext.adservices".into()],&["a"]).unwrap();
    let calls=MAP.load(Relaxed);
    proof.check(&m).unwrap();
    assert_eq!(proof.resolved().len(),1);assert_eq!(proof.resolved()[0].path,"a");
    assert_eq!(proof.check(&Manifest(vec![])).unwrap_err().kind(),std::io::ErrorKind::PermissionDenied);
    for (name,required,expected) in [("absent",true,"obrigatória"),("system",false,"opcional"),
        ("android.ext.adservices",true,"obrigatória"),("image",false,"opcional")]{
        let one=Manifest(vec![ask(name,required)]);
        let err=c.resolve_absent_optional_libraries(&one,&["image".into()]).err().unwrap();
        assert_eq!(err.kind(),std::io::ErrorKind::Unsupported);assert!(err.to_string().contains(expected));
    }
    c.read("<config><library name='bad'/></config>",Partition::Platform).unwrap();
    assert!(c.resolve_java_libraries(&m,&[],&["a"]).err().unwrap().to_string().contains("incompleto"));
    println!("library map lookups {calls}");assert_eq!(calls,3);
}
""")

    def test_attributes(self):
        config(r"""
fn main(){
    let mut c=Collector::new(false);
    let attrs=(0..256).map(|i|format!(" a{i}='x'")).collect::<String>();
    let mut xml=format!("<config><ignored{attrs}/><ignored name='x'/></config>");
    COMPS.store(0,Relaxed);NAMES.store(0,Relaxed);
    c.read(&xml,Partition::Platform).unwrap();
    let comps=COMPS.load(Relaxed);let names=NAMES.load(Relaxed);
    for index in [0,7,8,15,16,254,255]{
        xml=format!("<config><ignored{attrs} a{index}='&unknown;'/></config>");
        assert_eq!(c.read(&xml,Partition::Device).unwrap_err().to_string(),"duplicate attribute");
    }
    assert_eq!(c.read("<config><x a='1' a='<'/></config>",Partition::Device).unwrap_err().to_string(),"'<' in attribute");
    c.read("<config><feature version='6' name='a&amp;b'/><feature name='a&amp;b' version='5'/><group/></config>",Partition::Device).unwrap();
    assert!(c.package_list_gids().unwrap().is_empty());
    c.read("<config><permission><group/></permission><split-permission name='p'><new-permission name='q'/></split-permission></config>",Partition::Platform).unwrap();
    assert!(c.package_list_gids().is_err());assert_eq!(c.take_splits()[0].new,["q"]);
    let f=c.finish(&DeviceState::default()).features;assert!(f.has("a&b",6));
    let compat=CompatChanges::for_target(35,["<config><compat-change id='3' disabled='true'/></config>"]).unwrap();
    assert_eq!(compat.disabled,[3]);
    println!("linear comparisons {comps} ignored name lookups {names}");
    assert!(comps<=16*256 && names==0);
}
""")

    def test_scan(self):
        gapps(r"""
fn main(){
    use std::io::{self,Read};
    struct Reader(usize,bool);
    impl Read for Reader{
        fn read(&mut self,b:&mut[u8])->io::Result<usize>{
            let n=self.0; self.0+=1;
            if n==0{return Err(io::ErrorKind::Interrupted.into())}
            if n>2{return if self.1{Err(io::ErrorKind::BrokenPipe.into())}else{Ok(0)}}
            let start=(n-1)*8;b[..8].copy_from_slice(&b"APK Sig Block 42"[start..start+8]);Ok(8)
        }
    }
    let mut calls=vec![];
    let mut buffer=Vec::new();
    for (p,k) in [("a/overlay/a.apk",Kind::Overlay),("a/app/a.apk",Kind::App{signed:true}),
                  ("lib64/x.so",Kind::NativeLibrary),("framework/a.jar",Kind::JavaLibrary),
                  ("etc/b.xml",Kind::Configuration),("srec/s",Kind::Speech),("other.APK",Kind::Other)]{
        PUSH.store(0,Relaxed);
        let result=Item::read("c",p,16,&mut Reader(0,false),&mut buffer).unwrap();
        calls.push(PUSH.load(Relaxed));
        assert_eq!(result.kind,k);assert_eq!(result.sha256,"16");
        assert_eq!(Item::read("c",p,16,&mut Reader(0,true),&mut buffer).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
    }
    let unsigned=Item::read("c","a.apk",2,&mut &b"ab"[..],&mut buffer).unwrap();
    assert_eq!(unsigned.kind,Kind::App{signed:false});
    println!("scan pushes {calls:?}");assert_eq!(calls,[0,2,0,0,0,0,0]);
}
""")

    def test_component_buffer(self):
        gapps(r"""
fn main() {
    let mut buffer = Vec::new();
    FRESH.store(0, Relaxed);
    for size in 0..32 {
        let bytes = [1u8;32];
        let item = Item::read("c","x",size as u64,&mut &bytes[..size],&mut buffer).unwrap();
        assert_eq!(item.sha256.parse::<usize>().unwrap(),size);
        assert_eq!(item.kind,Kind::Other);
    }
    let count = FRESH.load(Relaxed);
    println!("32 inventory entries: {count} fresh allocations");
    // Three owned strings per entry, one shared read buffer.
    assert!(count <= 3 * 32 + 1);
}
""")

    def test_merge(self):
        gapps(r"""
fn main(){
    let first=item("c","a","1",Kind::Other);
    let second=item("d","a","1",Kind::Speech);
    let mut same=first.clone();same.size=99;
    assert_eq!(inventory::merge(vec![first.clone(),second.clone(),same]).unwrap(),[first.clone(),second.clone()]);
    let conflict=inventory::merge(vec![first,second,item("d","a","2",Kind::Other),item("c","a","2",Kind::Other)]).unwrap_err();
    assert_eq!(conflict.kind,ErrorKind::Conflict);assert_eq!(conflict.message,"'d/a' aparece duas vezes, com conteúdos diferentes".replace("'", &char::from(96).to_string()));
    let inputs=(0..256).map(|i|item("c",&i.to_string(),"hash",Kind::Other)).collect();
    FRESH.store(0,Relaxed);let out=inventory::merge(inputs).unwrap();let allocated=FRESH.load(Relaxed);
    assert_eq!(out.len(),256);assert_eq!(out[255].path,"255");
    assert!(inventory::merge(vec![]).unwrap().is_empty());
    println!("fresh allocations during merge {allocated}");assert!(allocated<=3);
}
""")

    def test_json(self):
        data = dict(format=1, distribution=dict(name="Open GApps",arch="arm64",sdk=35,
                    platform="15",variant="X",version="V"),sha256="H",size=7,opened=2000,
                    components=[dict(name="C",group="G",compressed=2)],
                    items=[dict(component="c",path="x/p",size=1000,sha256="a",kind="app",signingBlock=True,
                                group="candidate",reason="tem o bloco de assinatura v2/v3, que ainda precisa ser verificado"),
                           dict(component="d",path="y/p",size=1000,sha256="b",kind="other",
                                group="unsupported",reason="tipo de arquivo não reconhecido")],
                    alternatives=[dict(place="p",items=["c/x/p","d/y/p"])],outside=['a"b',"x\\y","é"])
        expected = json.dumps(data,ensure_ascii=False,separators=(",",":"))
        gapps(r"""
fn main(){
    let inventory=catalog(vec![item("c","x/p","a",Kind::App{signed:true}),item("d","y/p","b",Kind::Other)]);
    assert_eq!(inventory.to_json(),r###"EXPECTED"###);
    let mut no_items=catalog(vec![]);no_items.outside.clear();no_items.components.clear();
    assert!(no_items.to_json().ends_with("\"components\":[],\"items\":[],\"alternatives\":[],\"outside\":[]}"));
    no_items.outside=vec!["x".to_owned();256];
    FRESH.store(0,Relaxed);let output=no_items.to_json();let count=FRESH.load(Relaxed);
    assert_eq!(output.matches("\"x\"").count(),256);
    println!("fresh allocations outside list {count}");
    assert!(count<=264);
}
""".replace("EXPECTED",expected))

    def test_text(self):
        gapps(r"""
fn main(){
    let rows=vec![item("c","x/p","a",Kind::Other),item("c","z/q","a",Kind::Other),
        item("d","y/p","b",Kind::App{signed:true}),item("b","q/s","y",Kind::Overlay),
        item("e","z/u","z",Kind::App{signed:false})];
    let inventory=catalog(rows);
    let expected="Open GApps X · Android 15 (API 35) · arm64 · V\nSHA-256 H\n1 componentes, 5 arquivos, 7 B no ZIP e 5,0 kB abertos\n\
\nInstalável, se a assinatura for válida: 1\n  tem o bloco de assinatura v2/v3, que ainda precisa ser verificado\n    d/y/p (1,0 kB)\n\
\nPrecisa do APK original: 1\n  não tem assinatura v2/v3; só o APK original pode ser instalado\n    e/z/u (1,0 kB)\n\
\nConfiguração de sistema, ignorada: 1\n  troca recursos do sistema Android; não é usado\n    b/q/s (1,0 kB)\n\
\nSem suporte: 2\n  tipo de arquivo não reconhecido\n    c/x/p (1,0 kB)\n    c/z/q (1,0 kB)\n\
\nCom mais de uma versão no pacote: 1. Só uma de cada pode ser usada.\n    p: 2\n\
\nFora dos componentes, nunca executados: 3\n";
    GROUP.store(0,Relaxed);REASON.store(0,Relaxed);
    assert_eq!(inventory.to_text(),expected);
    let groups=GROUP.load(Relaxed);let reasons=REASON.load(Relaxed);
    assert!(!catalog(vec![]).to_text().contains("Sem suporte"));
    let others=catalog(vec![item("c","j","a",Kind::Other),item("c","k","a",Kind::NativeLibrary)]);
    let output=others.to_text();
    assert!(output.find("c/k").unwrap()<output.find("c/j").unwrap());
    println!("groups {groups} reasons {reasons}");assert_eq!(groups,5);
}
""")
