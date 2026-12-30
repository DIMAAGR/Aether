"""R247-AXC. Allocations of the real binary XML reader and of its manifest state."""
import struct
import unittest

from .allocations import FRESH_COUNTER
from .account_choice import part
from .selecao import PACKAGE, function
from .constant_modules import pilot

ANDROID = "http://schemas.android.com/apk/res/android"
TOOLS = "http://schemas.android.com/tools"
NONE = 0xffffffff


def document(utf8, start, repeat, tail=b""):
    """`repeat` elements with the attributes of `start`, each closed at once."""
    texts = [ANDROID, TOOLS, "item", "name", "vã🌊"]
    data, offsets = b"", []
    for text in texts:
        offsets.append(len(data))
        if utf8:
            raw = text.encode()
            data += bytes([len(text.encode("utf-16-le")) // 2, len(raw)]) + raw + b"\0"
        else:
            raw = text.encode("utf-16-le")
            data += struct.pack("<H", len(raw) // 2) + raw + b"\0\0"
    data += b"\0" * (-len(data) % 4)
    at = 28 + 4 * len(texts)
    pool = struct.pack("<HHIIIIII", 1, 28, at + len(data), len(texts), 0, 256 if utf8 else 0, at, 0)
    pool += struct.pack(f"<{len(texts)}I", *offsets) + data
    fields = b"".join(struct.pack("<IIIHBBI", ns, 3, NONE, 8, 0, kind, value) for ns, kind, value in start)
    node = struct.pack("<HHIII", 0x102, 16, 36 + len(fields), 1, NONE)
    node += struct.pack("<IIHHHHHH", NONE, 2, 20, 20, len(start), 0, 0, 0) + fields
    end = struct.pack("<HHIIIII", 0x103, 16, 24, 1, NONE, NONE, 2)
    body = pool + (node + end) * repeat + tail
    return struct.pack("<HHI", 3, 8, 8 + len(body)) + body


def literal(value):
    return "&[" + ",".join(map(str, value)) + "]"


def reader():
    source = (PACKAGE / "axml.rs").read_text().split("\n#[cfg(test)]\nmod tests")[0]
    source = source.replace('#[cfg(feature = "keystore")]\n', "")
    return FRESH_COUNTER + r"""
mod shared{pub mod codecs{pub mod binary{pub mod little_endian{
    pub fn u16_at(bytes:&[u8],at:usize)->u16{u16::from_le_bytes(bytes[at..at+2].try_into().unwrap())}
    pub fn u32_at(bytes:&[u8],at:usize)->u32{u32::from_le_bytes(bytes[at..at+4].try_into().unwrap())}
}}}}
mod axml{
""" + source + "\n}\nuse axml::{Event,Value,parse,drawable};\n"


class AxmlCost(unittest.TestCase):
    def test_one_namespace_per_document(self):
        many = document(True, [(0, 0x12, 1)] * 3, 40)
        mixed = document(True, [(0, 3, 4), (1, 0x10, 7), (NONE, 1, 9)], 2)
        # A drawable still pays for each reference to the shared text.
        costly = document(True, [(0, 0x12, 1)] * 60, 200)
        truncated = document(True, [(9, 0x12, 1)], 1)
        pilot(reader() + f"const MANY:&[u8]={literal(many)};const MIXED:&[u8]={literal(mixed)};"
              f"const COSTLY:&[u8]={literal(costly)};const BAD:&[u8]={literal(truncated)};"
              f'const ANDROID:&str="{ANDROID}";const TOOLS:&str="{TOOLS}";' + r"""
fn main(){
    let events=parse(MIXED).unwrap();
    assert_eq!(events.len(),4);
    for pair in events.chunks(2){
        let [Event::Start{name,attributes},Event::End{name:end}]=pair else{panic!()};
        assert_eq!((name.as_str(),end.as_str()),("item","item"));
        let seen:Vec<_>=attributes.iter().map(|a|(a.namespace.as_deref(),a.name.as_str(),a.value.clone())).collect();
        assert_eq!(seen,[(Some(ANDROID),"name",Value::Str("vã🌊".into())),
            (Some(TOOLS),"name",Value::Int(7)),(None,"name",Value::Reference(9))]);
    }
    assert!(parse(BAD).unwrap_err().contains("fora do pool"));
    assert_eq!(drawable(COSTLY).unwrap_err(),"drawable excede limite de texto");
    assert_eq!(drawable(MIXED).unwrap().len(),4);
    FRESH.store(0,Relaxed);
    let events=parse(MANY).unwrap();
    let total=FRESH.load(Relaxed);
    // Two element names, one attribute list and three attribute names per
    // element, the growing event list once, and the namespace of the document.
    let expected=40*(2+1+3)+1;
    println!("allocations {total}, without namespaces {expected}");
    assert!(total-expected<=2,"{}",total-expected);
    FRESH.store(0,Relaxed);
    let Event::Start{attributes,..}=&events[0] else{panic!()};
    let copy=attributes.clone();
    let cloned=FRESH.load(Relaxed);
    assert_eq!(&copy,attributes);
    println!("clone of three attributes {cloned}");
    assert_eq!(cloned,1+3);
}
""")

    def test_utf16_text_in_one_block(self):
        source = (PACKAGE / "axml.rs").read_text()
        pilot(FRESH_COUNTER + r"""
fn u16_at(bytes:&[u8],at:usize)->u16{u16::from_le_bytes(bytes[at..at+2].try_into().unwrap())}
""" + function(source, "utf16_string") + r"""
fn wire(units:&[u16])->Vec<u8>{
    let mut out=(units.len() as u16).to_le_bytes().to_vec();
    out.extend(units.iter().flat_map(|u|u.to_le_bytes()));out.extend([0,0]);out
}
fn main(){
    let units=|text:&str|text.encode_utf16().collect::<Vec<_>>();
    for text in ["","ok","vã🌊 fim","\0"]{
        assert_eq!(utf16_string(&wire(&units(text))).as_deref(),Some(text));
    }
    for bad in [&[0xd83c][..],&[0xdf0a],&[97,0xd83c,98]]{assert!(utf16_string(&wire(bad)).is_none())}
    let mut long=vec![0,0x80,3,0];long.extend([97,0,98,0,99,0]);
    assert_eq!(utf16_string(&long).as_deref(),Some("abc"));
    // An untrusted length is refused before it sizes anything.
    FRESH.store(0,Relaxed);
    for bad in [&[][..],&[1],&[0,0x80],&[0xff,0x7f],&[0xff,0xff,0xff,0xff],&[2,0,97,0,98]]{
        assert!(utf16_string(bad).is_none());
    }
    assert_eq!(FRESH.load(Relaxed),0);
    let text=wire(&units("dev.aether.manifest.Application"));
    FRESH.store(0,Relaxed);
    let value=utf16_string(&text).unwrap();
    let used=FRESH.load(Relaxed);
    assert_eq!(value,"dev.aether.manifest.Application");
    println!("allocations {used}");
    assert_eq!(used,1);
}
""")


def production(name):
    source = (PACKAGE / f"{name}.rs").read_text().split("\n#[cfg(test)]\nmod tests")[0]
    return source.replace('#[cfg(feature = "keystore")]\n', "").replace(
        '#[cfg(any(test, feature = "keystore"))]\n', "")


def manifest_tree():
    """The real manifest reader, with its fixture compiler and stub neighbours."""
    whole = (PACKAGE / "manifest.rs").read_text()
    fixture = whole[whole.index("    pub(in super::super) enum V {"):
                    whole.index("\n    fn launcher(kind:")].replace("pub(in super::super)", "pub(crate)")
    inner = "".join(f"\nmod {n}{{\n{production('manifest/' + n)}\n}}" for n in ("filters", "libraries", "parser"))
    manifest = production("manifest")
    for name in ("filters", "libraries", "parser"):
        manifest = manifest.replace(f"\nmod {name};\n", "\n")
    manifest += inner + "\npub(crate) mod fixture{\nuse super::*;\n" + fixture + "\n}\n"
    files = "".join(f"\nmod {n}{{\n{production(n)}\n}}" for n in (
        "axml", "search", "intent_filter", "visibility", "resource_table", "theme"))
    return FRESH_COUNTER + r"""
mod shared{pub mod codecs{pub mod binary{pub mod little_endian{
    pub fn u16_at(bytes:&[u8],at:usize)->u16{u16::from_le_bytes(bytes[at..at+2].try_into().unwrap())}
    pub fn u32_at(bytes:&[u8],at:usize)->u32{u32::from_le_bytes(bytes[at..at+4].try_into().unwrap())}
}}}}
mod package{
use manifest::{ActivityDeclaration,Manifest};
pub(crate) mod app_info{
    use super::manifest::{AndroidAttr,Manifest};
    #[derive(Clone,Debug,Default,PartialEq,Eq)]pub(crate) struct ComponentStates;
    pub(crate) const THEME:AndroidAttr=AndroidAttr{name:"theme",id:0x01010000};
    pub(crate) const KNOWN_EMBEDDING_CERTS:AndroidAttr=AndroidAttr{name:"knownActivityEmbeddingCerts",id:0x0101062a};
    pub(crate) fn target_sdk(_:&Manifest)->std::io::Result<i32>{Ok(35)}
}
mod microg{pub fn may_report_google_signature(_:bool,_:&str,_:&str)->bool{false}}
""" + files + "\npub(crate) mod manifest{\n" + manifest + r"""
}
pub(crate) fn events(bytes:&[u8])->usize{axml::parse(bytes).unwrap().len()}
pub(crate) fn read(bytes:&[u8])->Result<Manifest,String>{manifest::parse(bytes)}
pub(crate) fn sees(a:&Manifest,b:&Manifest)->std::io::Result<bool>{visibility::sees(a,b)}
}
use package::manifest::fixture::{E,V,compile};
"""


class ManifestState(unittest.TestCase):
    def test_open_elements_are_borrowed(self):
        pilot(manifest_tree() + r"""
fn cost(plain:usize)->(usize,usize,package::manifest::Manifest){
    let action=||E("intent-filter",vec![],vec![E("action",vec![("name",V::S("a.VIEW"))],vec![]),
        E("category",vec![("name",V::S("a.HOME"))],vec![])]);
    let mut inside=vec![
        E("activity",vec![("name",V::S(".Main"))],vec![action()]),
        E("service",vec![("name",V::S(".Work"))],vec![action(),E("meta-data",vec![("name",V::S("k"))],vec![])]),
        E("receiver",vec![("name",V::S(".Hear"))],vec![action()]),
        E("provider",vec![("name",V::S(".Data")),("authorities",V::S("p.data"))],
            vec![E("grant-uri-permission",vec![],vec![]),E("other",vec![],vec![])]),
    ];
    inside.extend((0..plain).map(|_|E("vendor-extension",vec![],vec![])));
    let root=E("manifest",vec![],vec![
        E("queries",vec![],vec![E("package",vec![("name",V::S("dev.seen"))],vec![]),
            E("intent",vec![],vec![E("action",vec![("name",V::S("a.VIEW"))],vec![])])]),
        E("application",vec![],inside)]);
    let bytes=compile(&root,"dev.app");
    FRESH.store(0,Relaxed);
    assert_eq!(package::events(&bytes),2*(22+plain));
    let events=FRESH.swap(0,Relaxed);
    let manifest=package::read(&bytes).unwrap();
    (events,FRESH.load(Relaxed),manifest)
}
fn main(){
    let (events,total,few)=cost(0);
    let (more_events,more,many)=cost(64);
    assert_eq!(few,many);
    assert_eq!((few.services,few.receivers,few.providers,few.activities),(1,1,1,1));
    let target=package::read(&compile(&E("manifest",vec![],vec![]),"dev.seen")).unwrap();
    assert!(package::sees(&few,&target).unwrap());
    let hidden=package::read(&compile(&E("manifest",vec![],vec![]),"dev.hidden")).unwrap();
    assert!(!package::sees(&few,&hidden).unwrap());
    let extra=(more-more_events)-(total-events);
    println!("state allocations {} for 22 elements, {extra} for 64 without meaning",total-events);
    assert_eq!(extra,0);
}
""")
