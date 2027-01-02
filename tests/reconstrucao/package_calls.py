"""R247-PCX. Exact operations against synthetic package declarations."""
import struct
import unittest
import zlib

from .account_choice import part
from .class_qualification import qualification
from .allocations import FRESH_COUNTER
from .selecao import PACKAGE, ROOT, function
from .constant_modules import pilot


def source(name):
    return (PACKAGE / (name + ".rs")).read_text().split("\n#[cfg(test)]\nmod tests")[0]


def inject(code, marker, edit):
    assert code.count(marker) == 1, marker
    return code.replace(marker, edit)


def attributes():
    manifest = source("manifest")
    lookup = function(manifest,"find").replace("pub(super) ", "")
    return FRESH_COUNTER + r"""
use std::io;
static READS:AtomicUsize=AtomicUsize::new(0);
mod axml {
use std::sync::Arc;
""" + part(source("axml"),"#[derive(Clone, Debug, PartialEq, Eq)]\npub(super) enum Value",
           "#[derive(Clone, Debug)]\npub(super) enum Event") + r"""
}
use axml::{Attribute,Value};
""" + "use crate::core::constants::android::resources::ANDROID_NS;" + r"""
use crate::core::constants::android::manifest::AndroidAttr;
const fn attr(name:&'static str,id:u32)->AndroidAttr{AndroidAttr{name,id}}
const NAME:AndroidAttr=attr("name",0x01010003);
fn input(id:u32,value:Value)->Attribute{
    Attribute{namespace:None,name:String::new(),resource_id:Some(id),value}
}
""" + inject(lookup,"    attributes\n","    READS.fetch_add(1,Relaxed);\n    attributes\n") + r"""
fn invalid(msg:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,msg)}
fn unsupported(msg:impl Into<String>)->io::Error{io::Error::new(io::ErrorKind::Unsupported,msg.into())}
struct Element<'a>{tag:&'static str,attributes:&'a [Attribute]}
impl Element<'_>{
    fn value(&self,attr:AndroidAttr)->Option<&Value>{find(self.attributes,attr)}
    fn string(&self,attr:AndroidAttr)->io::Result<Option<String>>{
        match self.value(attr){
            Some(Value::Str(text))=>Ok(Some(text.clone())),None=>Ok(None),_=>Err(unsupported("invalid type"))
        }
    }
}
"""


def component_names():
    """The production comparison of a component name, over the local Element."""
    attrs = source("app_info/attributes")
    if "fn is_class(" not in attrs:
        return ""
    body = "".join(part(attrs, f"    pub(super) fn {n}(", "\n    }") + "\n    }\n" for n in ("text", "class_match", "is_class"))
    reference = part(attrs, "    pub(super) fn reference(", "\n    }") + "\n    }\n"
    return "\nimpl Element<'_>{\n" + (reference + body).replace("pub(super) ", "") + "}\n"


class PackageCalls(unittest.TestCase):
    def test_properties(self):
        props = source("authority/properties")
        pilot(attributes() + r"""
#[derive(Default)]struct Manifest{declared:Declared,package:String}
#[derive(Default)]struct Declared{application_properties:Vec<Vec<Attribute>>,component_properties:bool}
struct State{app_id:i32}
struct Package{state:State,manifest:Manifest}
struct Image{properties:Vec<&'static str>}
struct PackageAuthority{packages:Vec<Package>,system:fn()->Option<Image>}
struct Call<'a>{uid:u32,_tag:&'a str}
impl PackageAuthority{
 fn absent(&self,_:u32,p:&str)->bool{p=="hidden"}
 fn seen(&self,_:u32,p:&str)->Result<&Package,Refusal>{
    self.packages.iter().find(|e|e.manifest.package==p).ok_or(Refusal::Bad)
 }
}
struct Reader<'a>{words:std::vec::IntoIter<Option<&'a str>>,number:i32}
impl Reader<'_>{
 fn nullable_string(&mut self)->Result<Option<String>,()>{self.words.next().map(|s|s.map(str::to_owned)).ok_or(())}
 fn i32(&mut self)->Result<i32,()>{Ok(self.number)}
}
fn finish(r:&mut Reader)->Result<(),Refusal>{if r.words.len()==0{Ok(())}else{Err(Refusal::Bad)}}
#[derive(Debug)]enum Refusal{Bad,Exception(i32,String)}
const EX_NULL_POINTER:i32=-4;
fn malformed(_:())->Refusal{Refusal::Bad}
fn unanswered(_:impl Into<String>)->Refusal{Refusal::Bad}
#[derive(Default)]struct Writer(Vec<String>);
impl Writer{
 fn i32(&mut self,n:i32)->&mut Self{self.string(&n.to_string())}
 fn f32(&mut self,n:f32)->&mut Self{self.i32(n.to_bits() as i32)}
 fn string(&mut self,s:&str)->&mut Self{self.0.push(s.into());self}
 // The framing of the real writer has its own case.
 fn inline_list<T>(&mut self,class:&str,items:impl IntoIterator<Item=T>,mut write:impl FnMut(&mut Self,T)){
  let items:Vec<_>=items.into_iter().collect();
  self.i32(1).i32(items.len() as i32);
  if !items.is_empty(){self.string(class);}
  for item in items{self.i32(1);write(self,item);}
 }
}
mod props{
use super::*;
""" + props[props.index("const NAME:"):] + r"""
}
fn main(){
 let field=|n:&str,v|vec![input(NAME.id,Value::Str(n.into())),input(0x01010024,v)];
 let mut authorized=Manifest{package:"own".into(),..Default::default()};
 let xs=&mut authorized.declared.application_properties;
 for _ in 0..64 {xs.push(field("a",Value::Str("old".into())));}
 xs.push(field("a",Value::Str("last".into())));
 FRESH.store(0,Relaxed);props::check(&authorized).unwrap();let count=FRESH.load(Relaxed);
 let make=|uid,manifest|Package{state:State{app_id:uid},manifest};
 let mut other=Manifest::default();other.declared.application_properties.push(vec![]);
 let mut a=PackageAuthority{packages:vec![make(7,authorized),make(8,other)],system:||Some(Image{properties:vec![]})};
 let call=Call{uid:7,_tag:""};
 let get=|a:&PackageAuthority,name:&str,p:&str,user| {
   let mut out=Writer::default();
   let mut req=Reader{words:vec![Some(name),Some(p),None].into_iter(),number:user};
   a.property(&call,&mut req,&mut out).map(|_|out.0)
 };
 let query=|a:&PackageAuthority| {
   let mut out=Writer::default();
   let mut req=Reader{words:vec![Some("a")].into_iter(),number:5};
   let res=a.query_property(&call,&mut req,&mut out);
   if res.is_err(){assert!(out.0.is_empty());}
   res.map(|_|out.0)
 };
 assert_eq!(get(&a,"a","own",0).unwrap(),["1","a","5","own","-1","last"]);
 assert_eq!(get(&a,"a","hidden",0).unwrap(),["0"]);
 assert!(get(&a,"a","own",1).is_err());
 assert_eq!(query(&a).unwrap(),["1","1","android.content.pm.PackageManager$Property","1","a","5","own","-1","last"]);
 a.packages[1].manifest.declared.component_properties=true;
 assert!(query(&a).is_err());a.packages[1].manifest.declared.component_properties=false;
 let mut priority=field("a",Value::Other);priority.push(input(0x01010025,Value::Reference(19)));
 a.packages[0].manifest.declared.application_properties.push(priority);
 assert_eq!(get(&a,"a","own",0).unwrap(),["1","a","4","own","-1","19"]);
 a.packages[0].manifest.declared.application_properties.push(field("z",Value::Other));
 assert!(query(&a).is_err());assert!(get(&a,"a","own",0).is_err());
 assert_eq!(props::check(&a.packages[0].manifest).unwrap_err().kind(),io::ErrorKind::Unsupported);
 println!("validation allocations {count}");assert_eq!(count,0);
}
""")

    def test_metadata(self):
        pilot(attributes() + r"""
mod android{pub mod binder{pub mod bundle{pub const MAX_ENTRIES:i32=512;}}}
#[derive(Debug,PartialEq)]enum MetaValue{Integer(i32),String(String),Boolean(bool),Float(u32)}
type MetaData=Option<Box<[(String,MetaValue)]>>;
mod metadata{use super::*;
""" + "use crate::core::constants::android::manifest::" + source("app_metadata").split("use crate::core::constants::android::manifest::",1)[1] + r"""
}
fn main(){
 let row=|n:&str,id:u32|vec![input(NAME.id,Value::Str(n.into())),input(0x01010025,Value::Reference(id)),input(0x01010024,Value::Other)];
 let data=[row("a",1),row("b",2),row("a",3)];
 READS.store(0,Relaxed);let out=metadata::bundle(&data).unwrap().unwrap();let reads=READS.load(Relaxed);
 assert_eq!(&*out,&[("b".into(),MetaValue::Integer(2)),("a".into(),MetaValue::Integer(3))]);
 assert!(metadata::bundle(&[row("a",0)]).is_err());
 assert!(metadata::bundle(&[row("a",1)[1..].to_vec()]).is_err());
 let mut fallback=row("f",0);fallback[2].value=Value::Bool(true);
 assert_eq!(metadata::bundle(&[fallback]).unwrap().unwrap()[0].1,MetaValue::Boolean(true));
 let mut full:Vec<_>=(0..512).map(|i|row(&i.to_string(),1)).collect();
 full.push(row("1",4));assert_eq!(metadata::bundle(&full).unwrap().unwrap().len(),512);
 full.push(row("x",5));assert!(metadata::bundle(&full).is_err());
 println!("attribute lookups {reads}");assert_eq!(reads,6);
}
""")

    def test_states(self):
        code=source("component_state").replace("use super::super::axml::Attribute;","").replace("pub(in crate::subsystems::android::package)","pub(super)")
        pilot(attributes() + r"""
struct Declaration{name:String}
struct Component{attributes:Vec<Attribute>}
struct Manifest{package:String,activity_declarations:Vec<Declaration>,declared:Declared}
#[derive(Default)]struct Declared{states:state::ComponentStates,private_services:Vec<Component>,private_receivers:Vec<Component>,private_providers:Vec<Component>}
""" + qualification() + function(source("app_info/attributes"),"class_name").replace("pub(super) ", "") + component_names() + "\nmod state{\n" + code + r"""
}
fn main(){
 let mut m=Manifest{package:"pkg".into(),activity_declarations:vec![Declaration{name:"b".into()}],declared:Default::default()};
 m.restore_component_states("a 1\nb 4\nc 3\n").unwrap();
 assert!(m.restore_component_states("a 1\na 3\n").is_err());
 assert_eq!(m.component_state("b"),4);
 for (name,val) in [("b",5),("missing",1)]{assert!(m.set_component_state(name,val,|_|panic!()).is_err());}
 assert!(m.set_component_state("b",2,|s|{assert_eq!(s,"a 1\nb 2\nc 3\n");Err(io::ErrorKind::BrokenPipe.into())}).is_err());
 assert_eq!(m.component_state("b"),4);
 m.set_component_state("b",0,|s|{assert_eq!(s,"a 1\nc 3\n");Ok(())}).unwrap();
 assert!(m.component_enabled("b",true));
 m.set_component_state("b",1,|s|{assert_eq!(s,"a 1\nb 1\nc 3\n");Ok(())}).unwrap();
 let many=(0..128).map(|i|format!("x{i:03} 3\n")).collect::<String>();
 m.restore_component_states(&many).unwrap();
 FRESH.store(0,Relaxed);m.set_component_state("b",2,|s|{assert!(s.starts_with("b 2\nx000 3\n"));Ok(())}).unwrap();
 let count=FRESH.load(Relaxed);
 assert!(!m.component_enabled("b",true));
 let huge=format!("{} 1\n","z".repeat(65534));m.restore_component_states(&huge).unwrap();
 assert_eq!(m.set_component_state("b",3,|_|panic!()).unwrap_err().kind(),io::ErrorKind::QuotaExceeded);
 assert_eq!(m.component_state("b"),0);
 println!("state allocations {count}");assert!(count<=4);
}
""")

    def test_colors(self):
        rows = [(i+1, 0xff000000+i) for i in range(13)]
        table = "".join(f"{k:x} {v:x}\\n" for k,v in rows)
        source_code = source("dynamic_colors").replace('include_str!("dynamic_colors.tsv")', '"'+table+'"')
        source_code = inject(source_code,'let (id, color) =','crate::READS.fetch_add(1,crate::Relaxed);let (id, color) =')
        def words(*nums):
            return struct.pack("<" + "I"*len(nums), *nums)
        expected = words(0x504d4449,9,0,0,0x13,1)
        for text in (b"/system/framework/framework-res.apk",b"/data/resource-cache/com.android.systemui-dynamic-AETH.frro",b"dynamic",b""):
            expected += words(len(text))+text+bytes(-len(text)%4)
        expected += words(0,len(rows),len(rows),1,0,0)
        for index,(key,_) in enumerate(rows):
            expected += words(key,index,1)
        for _,value in rows:
            expected += words(0,0x1c000008,value)
        expected += words(64)+bytes(60)+words(28,0x001c0001,28,0,0,256,28,0)
        pilot(attributes() + "\nmod colors{\n" + source_code + r"""
}
fn main(){
 let [(_,frro),(_,idmap)]=colors::files();
 assert_eq!(frro.len(),16);assert_eq!(idmap,&EXPECTED[..]);
 let reads=READS.load(Relaxed);println!("decoded rows {reads}");assert_eq!(reads,13);
}
""".replace("EXPECTED",str(list(expected))))

    def test_distribution(self):
        src=source("gapps/open_gapps")
        code=src[src.index("#[derive"):src.index("pub(super) fn recognize")]+function(src,"parse")
        pilot(FRESH_COUNTER + code + r"""
fn main(){
 let text="extra=no\nro.addon.arch=arm64\r\nro.addon.sdk=35\nro.addon.platform=15\nro.addon.type=gapps\nro.addon.open_type=pico\nro.addon.open_version=v.1  \n";
 FRESH.store(0,Relaxed);let p=parse(text.as_bytes()).unwrap();let count=FRESH.load(Relaxed);
 assert_eq!(p.arch,"arm64");assert_eq!(p.sdk,35);assert_eq!(p.platform,"15");assert_eq!(p.variant,"pico");assert_eq!(p.version,"v.1");
 for bad in ["ro.addon.arch=x","ro.addon.type=gapps","ro.addon.sdk=35","ro.addon.open_type="]{
    assert!(parse(format!("{text}{bad}").as_bytes()).is_none());
 }
 for bad in ["", "a b","a=b","á","123456789012345678901234567890123"]{
    assert!(parse(text.replace("arm64",bad).as_bytes()).is_none());
 }
 assert!(parse(text.replace("35","4294967296").as_bytes()).is_none());
 assert!(parse(text.replace("gapps","other").as_bytes()).is_none());
 assert!(parse(&[0xff]).is_none());
 println!("g.prop allocations {count}");assert_eq!(count,4);
}
""")

    def test_dex(self):
        checksum=(ROOT/"src/shared/algorithms/checksum.rs").read_text().split("\n#[cfg(test)]\nmod tests")[0]
        pos=checksum.index("impl Adler32")
        start=checksum.index("{",checksum.index("fn update(",pos))+1
        checksum=checksum[:start]+"crate::UPDATES.fetch_add(1,crate::Relaxed);"+checksum[start:]
        dex=source("dex").split("\n#[cfg(test)]\npub(super) fn parse")[0]
        data=bytearray(11309)
        data[:8]=b"dex\n035\0"
        struct.pack_into("<III",data,32,len(data),112,0x12345678)
        struct.pack_into("<I",data,96,7)
        data[112:]=bytes((i%251 for i in range(len(data)-112)))
        struct.pack_into("<I",data,8,zlib.adler32(data[12:]))
        pilot(r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static UPDATES:AtomicUsize=AtomicUsize::new(0);
mod shared{
 pub mod codecs{pub mod binary{pub mod little_endian{
    pub fn u32_at(s:&[u8],n:usize)->u32{u32::from_le_bytes(s[n..n+4].try_into().unwrap())}
 }}}
 pub mod algorithms{pub mod checksum{
""" + checksum + "\n}}\n}\nmod dex{\n"+dex+r"""
}
fn parse(parts:&[&[u8]])->Result<dex::DexHeader,String>{
 let mut stream=dex::DexStream::new();for chunk in parts{stream.push(chunk)}stream.finish()
}
fn main(){
 let file=include_bytes!("sample.dex");
 for split in [0,1,11,12,13,111,112,113,5552,11104,file.len()]{
    let info=parse(&[&file[..split],&[],&file[split..]]).unwrap();
    assert_eq!(info.version,"035");assert_eq!(info.class_defs,7);assert_eq!(info.file_size as usize,file.len());
 }
 assert!(parse(&[&file[..111]]).is_err());
 for k in [0,7,8,12,32,36,40,112,file.len()-1]{
    let mut bad=file.to_vec();bad[k]^=1;assert!(parse(&[&bad]).is_err());
 }
 UPDATES.store(0,Relaxed);parse(&[file]).unwrap();let updates=UPDATES.load(Relaxed);
 println!("checksum updates {updates}");assert_eq!(updates,1);
}
""",lambda folder:(folder/"sample.dex").write_bytes(data))

    def test_filters(self):
        body=source("intent_filter")
        pilot(attributes() + "\nmod filters{use super::*;use crate::core::constants::android::intent::CATEGORY_DEFAULT;\n"+body[body.index("use crate::core::constants::android::manifest::"):] + r"""
}
fn main(){
 use filters::{Wanted,ActivityFilter};
 let mut f=ActivityFilter::default();
 let mime=input(0x01010026,Value::Str("image/*".into()));
 READS.store(0,Relaxed);f.add_data(&[mime]);let reads=READS.load(Relaxed);
 f.actions.push("view".into());
 let w=Wanted{action:"view",categories:&[],mime_type:Some("image/png"),scheme:Some("content")};
 assert!(!f.accepts(&w));f.categories.push("android.intent.category.DEFAULT".into());assert!(f.accepts(&w));
 assert!(!f.accepts_data(&Wanted{scheme:Some("https"),..w}));
 f.add_data(&[input(0x01010027,Value::Str("https".into()))]);
 assert!(f.accepts_data(&Wanted{scheme:Some("https"),..w}));
 f.add_data(&[input(0x01010028,Value::Str("only".into()))]);assert!(f.narrowed&&!f.unread);
 f.add_data(&[input(0x01010026,Value::Int(3))]);assert!(f.unread);
 let mut raw=input(0,Value::Str("image/jpeg".into()));raw.name="mimeType".into();raw.namespace=Some(ANDROID_NS.into());
 let mut g=ActivityFilter::default();g.add_data(&[raw.clone()]);assert!(g.unread&&g.types.is_empty());
 raw.resource_id=None;g.add_data(&[raw]);assert_eq!(g.types,["image/jpeg"]);
 println!("MIME lookups {reads}");assert_eq!(reads,1);
}
""")

    def test_search(self):
        src=source("search")
        body=src[src.index("const SEARCHABLE:"):]
        body=inject(body,"let mut matches = activities", "READS.fetch_add(1,Relaxed);let mut matches = activities")
        pilot(attributes()+r"""
#[derive(Clone)]struct ActivityDeclaration{name:String,is_alias:bool,enabled:bool,target_activity:Option<String>}
struct Manifest{package:String,activities:usize,activity_declarations:Vec<ActivityDeclaration>}
mod search{use super::*;
""" + body + r"""
}
fn main(){
 use search::{SearchMetadata,SearchDeclarations,SearchLookup::*};
 let decl=|name:&str|ActivityDeclaration{name:name.into(),is_alias:false,enabled:true,target_activity:None};
 let mut m=Manifest{package:"p".into(),activities:2,activity_declarations:vec![decl("p.A"),decl("p.B")]};
 let default=|name:&str|{let mut md=SearchMetadata::empty();md.observe(&[input(NAME.id,Value::Str("android.app.default_searchable".into())),input(0x01010024,Value::Str(name.into()))]);md};
 let mut d=SearchDeclarations{application:default(".A"),activities:vec![SearchMetadata::empty(),SearchMetadata::empty()]};
 READS.store(0,Relaxed);assert_eq!(d.lookup(&m,"p.A"),NoSearchable);let calls=READS.load(Relaxed);
 d.activities[0]=default("p.A");assert_eq!(d.lookup(&m,"p.A"),NoSearchable);
 d.activities[0]=default("p.B");
 d.activities[1].observe(&[input(NAME.id,Value::Str("android.app.searchable".into()))]);
 assert_eq!(d.lookup(&m,"p.A"),RequiresMetadata);
 m.activity_declarations[1].enabled=false;assert_eq!(d.lookup(&m,"p.A"),NoSearchable);
 m.activity_declarations[1]=decl("p.A");assert_eq!(d.lookup(&m,"p.A"),Unknown);
 m.activity_declarations[1]=decl("p.B");m.activity_declarations[0].is_alias=true;
 m.activity_declarations[0].target_activity=Some("p.B".into());assert_eq!(d.lookup(&m,"p.A"),Unknown);
 assert_eq!(d.lookup(&m,"missing"),MissingComponent);
 d.activities.pop();assert_eq!(d.lookup(&m,"p.A"),Unknown);
 println!("self-reference searches {calls}");assert_eq!(calls,1);
}
""")
