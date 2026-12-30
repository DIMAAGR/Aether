"""AET-247. Real receipt/file barriers and synthetic manifest and signature readers."""
import re
import textwrap
import unittest

from .container_source import apk_digest_source, container_source
from .selecao import ROOT, function
from .constant_modules import pilot


FIXTURE = r'''
use std::{collections::BTreeMap, fs::{self, File}, io::{self, ErrorKind, Read},
          os::unix::fs::{FileExt, PermissionsExt}, sync::{Arc, Mutex, MutexGuard},
          sync::atomic::{AtomicUsize, Ordering::SeqCst}};
const NAME: &str = "com.sample";
const FILE: &str = "package/base.apk";
const SOURCE_LIMIT: u64 = 1024;
const MANIFEST_NAME: &str = "receipt";
const MANIFEST_LIMIT: usize = 128;
const HEX: &str = "0101010101010101010101010101010101010101010101010101010101010101";
static HASHES: AtomicUsize = AtomicUsize::new(0);
static VERIFY: AtomicUsize = AtomicUsize::new(0);
static READS: AtomicUsize = AtomicUsize::new(0);
static PARSES: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
static RUNTIME: AtomicUsize = AtomicUsize::new(1);
fn counts() -> [usize;4] {
    [READS.swap(0,SeqCst),HASHES.swap(0,SeqCst),VERIFY.swap(0,SeqCst),PARSES.swap(0,SeqCst)]
}
fn runtime(_: &str)->io::Result<Option<()>> {Ok((RUNTIME.load(SeqCst)==1).then_some(()))}
fn reset() -> io::Result<()> {
    fs::write(FILE,b"verified")?;
    fs::set_permissions(FILE,fs::Permissions::from_mode(0o600))?;
    fs::write(MANIFEST_NAME,b"receipt")?;
    MODE.store(0,SeqCst);
    counts();
    Ok(())
}
mod shared { pub mod algorithms { pub mod digest {
    DIGEST_READER
    use super::super::super::*;
    pub fn sha256_stream_hex(mut file:&File, _:u64)->io::Result<String>{
        HASHES.fetch_add(1,SeqCst);
        let mut bytes=Vec::new();
        file.read_to_end(&mut bytes)?;
        assert_eq!(bytes,b"verified");
        Ok(HEX.into())
    }
}}}
mod package {
    use super::*;
    #[derive(Clone)]
    pub struct Manifest {pub package:String,pub origin:String}
    pub fn manifest(name:&str,source:&str)->Manifest {
        Manifest{package:name.into(),origin:source.into()}
    }
    pub fn in_sight(_: &Manifest)->io::Result<Option<&[String]>>{Ok(None)}
    pub fn unverified_manifest_for_providers(_: &File)->io::Result<Manifest>{
        let mode=MODE.load(SeqCst);
        Ok(manifest(if mode==6 {"com.other"} else {NAME},if mode==1 {"unresolved"} else {"hint"}))
    }
    pub fn unverified_manifest(file: &File)->io::Result<Manifest>{
        PARSES.fetch_add(1,SeqCst);
        let mut data=[0;8];
        file.read_exact_at(&mut data,0)?;
        assert_eq!(&data,b"verified");
        let mode=MODE.load(SeqCst);
        match mode {
            3 => fs::write(FILE,b"changed-size")?,
            4 => {fs::write("new",b"receipt")?;fs::rename("new",MANIFEST_NAME)?;}
            _ => ()
        }
        Ok(manifest(if mode==2 {"com.other"} else {NAME}, "verified"))
    }
    pub mod signature {
        use super::*;
        pub struct Signature {pub signers:Vec<String>,pub lineage:()}
        pub fn signed()->Signature{ Signature{signers:vec!["signer".into()],lineage:()} }
        pub fn verify_file_with_digest(_: &File,d:&str)->io::Result<Signature>{
            VERIFY.fetch_add(1,SeqCst);
            assert_eq!(d,HEX);
            if MODE.load(SeqCst)==5 {return Err(ErrorKind::PermissionDenied.into())}
            Ok(signed())
        }
    }
    pub mod settings {
        use super::*;
        pub fn verified_signing_info_from_file(_: &File,_:&signature::Signature,_:&str)->io::Result<()>{Ok(())}
        pub fn verified_signing_info_with_digest(_: &[u8],_:&signature::Signature,_:&str)->io::Result<()>{Ok(())}
    }
}
mod app_info {
    use super::*;
    pub fn provider_class(_: &package::Manifest,_:&str)->io::Result<Option<()>>{Ok(Some(()))}
}
mod admission_check {
    use super::*;
    pub struct Inv{pub manifest:package::Manifest}
    pub struct Report{pub inventory:Inv,pub incompatibilities:Vec<String>,pub signature:package::signature::Signature}
    pub fn preflight_bytes_with_digest(_: &[u8],_: &str)->Result<Report,((),String)>{
        let name=if MODE.load(SeqCst)==2 {"com.other"} else {NAME};
        Ok(Report{inventory:Inv{manifest:package::manifest(name,"verified")},
            incompatibilities:vec!["launcher MAIN/LAUNCHER habilitado ausente".into()],
            signature:package::signature::signed()})
    }
}
struct Known {package:String,manifest:package::Manifest,signer:String,lineage:(),
              signing:Option<()>,digest:[u8;32],has_runtime:bool,uid:u32}
#[derive(Default)]
struct State {
    known:BTreeMap<String,Option<Arc<Known>>>,
    LISTED_FIELD
}
#[derive(Default)]
struct Shared(Mutex<State>);
impl Shared {
    fn own(&self)->io::Result<Arc<Known>> {
        Ok(Arc::new(Known{package:"com.self".into(),manifest:package::manifest("com.self","own"),
          signer:"own".into(),lineage:(),signing:None,digest:[0;32],has_runtime:true,uid:10100}))
    }
    fn state(&self)->MutexGuard<'_,State>{self.0.lock().unwrap()}
    METHODS
}
const FIRST_UID:u32=10100;
const UIDS:u32=9900;
SUPPORT
mod files {
    use super::*;
    pub fn open_directory(_: &File, component:&[u8])->io::Result<File>{
        assert_eq!(component,b"package"); File::open("package")
    }
    pub fn open(_: &File,name:&[u8],_:bool,_:bool,_:bool)->io::Result<File>{
        match name {
            b"base.apk"=>File::open(FILE),
            b"receipt"=>File::open(MANIFEST_NAME),
            _=>panic!("unexpected component")
        }
    }
    pub fn read_versioned_object(_: &File,_:&[u8],_:usize)->io::Result<(Vec<u8>,fs::Metadata)>{
        READS.fetch_add(1,SeqCst);
        Ok((fs::read(MANIFEST_NAME)?,fs::metadata(MANIFEST_NAME)?))
    }
    CHECKS
}
mod container {
    use super::*;
    struct Manifest {package:String,base:String,sha256:String}
    impl Manifest {
        fn parse(_: &[u8])->Result<Self,String>{
            Ok(Self{package:NAME.into(), base:FILE.into(),sha256:HEX.into()})
        }
    }
    fn invalid(message:impl std::fmt::Display)->io::Error{
        io::Error::new(ErrorKind::InvalidData,message.to_string())
    }
    fn located(name:&str)->io::Result<File>{assert_eq!(name,NAME); File::open(".")}
    pub fn container_states()->io::Result<Vec<(String,())>>{Ok(vec![(NAME.into(),())])}
    pub fn base_file(_: &str)->io::Result<File>{ File::open(FILE) }
    pub fn stored_mapped_with_digest(_: &str)->io::Result<(File,Vec<u8>,String)>{
        Ok((File::open(".")?,fs::read(FILE)?,HEX.into()))
    }
    CONTAINER
}
fn main()->io::Result<()> {
    fs::create_dir("package")?;
    reset()?;
    CASE
    Ok(())
}
'''


def exercise(case):
    visual = ROOT / "src/core/app/activity/visual"
    peers = visual / "neighbors"
    source = "\n".join((peers / f"{part}.rs").read_text() for part in ("mod", "identity", "discovery"))
    source = source.replace("pub(super) fn ", "fn ")
    container = container_source("location")
    private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()

    def method(name):
        found = re.search(r"^    fn " + name + r"\b.*?^    }", source, re.M | re.S)
        if not found:
            raise AssertionError(name)
        return textwrap.dedent(found.group())

    readers = ["versioned_receipt", "apk_parent", "with_receipt", "stored_checked",
               "stream_base", "stored_file_and_digest"]
    if "fn inspect_stored_base" in container:
        readers.append("inspect_stored_base")
    listed = next(l for l in source.splitlines() if l.strip().startswith("listed:"))
    probe = FIXTURE.replace("LISTED_FIELD", listed)
    probe = probe.replace("METHODS", method("app") + "\n" + method("owner_of"))
    digest = (ROOT / "src/shared/algorithms/digest.rs").read_text()
    probe = probe.replace("DIGEST_READER", function(digest, "parse_digest_hex"))
    probe = probe.replace("SUPPORT", function(source, "number"))
    probe = probe.replace("CHECKS", function(private, "open_private_object") + "\n" +
                          function(private, "same_version"))
    probe = probe.replace("CONTAINER", apk_digest_source() + "\n" +
                          "\n".join(function(container, name) for name in readers))
    pilot(probe.replace("CASE", case))


class NeighborIdentity(unittest.TestCase):
    def test_verified_manifest(self):
        exercise(r'''
        for mode in [0,1] {
            let s=Shared::default();
            MODE.store(mode,SeqCst);
            assert_eq!(s.owner_of("authority")?.as_deref(),Some(NAME));
            let k=s.app(NAME)?.unwrap();
            assert_eq!(k.manifest.origin,"verified");
            assert_eq!(k.digest,[1;32]);
            assert_eq!(counts(),[1,1,1,1]);
            assert!(Arc::ptr_eq(&k,&s.app(NAME)?.unwrap()));
            assert_eq!(counts(),[0;4]);
        }
        let s=Shared::default();
        MODE.store(5,SeqCst);
        assert!(s.app(NAME).is_err());
        assert!(s.state().known.is_empty());
        assert_eq!(counts(),[1,1,1,0]);
        ''')

    def test_package_identity(self):
        exercise(r'''
        for runtime in [1,0] {
            let s=Shared::default();
            RUNTIME.store(runtime,SeqCst);
            MODE.store(2,SeqCst);
            assert!(matches!(s.app(NAME),Err(e) if e.kind()==ErrorKind::InvalidData));
            assert!(s.state().known.is_empty());
            MODE.store(0,SeqCst);
            let k=s.app(NAME)?.unwrap();
            assert_eq!(k.has_runtime,runtime==1);
            assert_eq!(k.manifest.package,NAME);
        }
        ''')

    def test_mutation(self):
        exercise(r'''
        for mode in [3,4] {
            let s=Shared::default();
            reset()?;
            MODE.store(mode,SeqCst);
            assert!(matches!(s.app(NAME),Err(e) if e.kind()==ErrorKind::InvalidData));
            assert!(s.state().known.is_empty());
            assert_eq!(counts(),[1,1,1,1]);
            reset()?;
            assert_eq!(s.app(NAME)?.unwrap().manifest.origin,"verified");
        }
        ''')

    def test_provider_hint(self):
        exercise(r'''
        MODE.store(6,SeqCst);
        assert!(Shared::default().owner_of("authority")?.is_none());
        MODE.store(0,SeqCst);
        assert_eq!(Shared::default().owner_of("authority")?.as_deref(),Some(NAME));
        assert_eq!(counts(),[0;4]);
        ''')

    def test_provider_scan(self):
        package = ROOT / "src/subsystems/android/package"
        source = (package / "inspection/file.rs").read_text()
        manifest = (package / "manifest.rs").read_text()

        def method(name, count):
            match = re.search(r"^    (?:pub\(super\) )?fn " + name + r"\b.*?^    }",
                              manifest, re.M | re.S)
            self.assertIsNotNone(match, name)
            body = match.group().replace("pub(super) ", "")
            if count:
                body = body.replace("{", "{ " + count + ".fetch_add(1,SeqCst);", 1)
            return body

        readers = ("unverified_manifest_for_providers", "resolve_manifest_components",
                   "unverified_manifest")
        pilot(r'''
use crate::core::constants::android::apk::RESOURCES_ENTRY;
use std::{fs::{self,File}, io, sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static FULL:AtomicUsize=AtomicUsize::new(0);
static HINT:AtomicUsize=AtomicUsize::new(0);
static TABLE:AtomicUsize=AtomicUsize::new(0);
fn counts()->[usize;3]{[HINT.swap(0,SeqCst),FULL.swap(0,SeqCst),TABLE.swap(0,SeqCst)]}
const MAX_ENTRY_SIZE:usize=1024;
struct Id {id:u32}
const ENABLED:Id=Id{id:1};
const AUTHORITIES:Id=Id{id:2};
const NAME:Id=Id{id:3};
const METADATA_VALUE:u32=4;
enum Value { Reference(u32), Plain }
struct Attribute {resource_id:Option<u32>,value:Value}
#[derive(Default)]
struct Item {attributes:Vec<Attribute>, metadata:Vec<Vec<Attribute>>}
#[derive(Default)]
struct Declared{
    private_services:Vec<Item>,private_receivers:Vec<Item>,private_providers:Vec<Item>,
    activity_metadata:Vec<Vec<Vec<Attribute>>>,application_metadata:Vec<Vec<Attribute>>,
    resolved:bool,
}
struct Manifest {declared:Declared}
''' + function(manifest, "values") + r'''
impl Declared {
    fn needs_resources(&mut self)->bool { self.has_component_references() }
    fn resolve_components(&mut self,table:&[u8]){
        assert_eq!(table,b"table");
        self.resolved=true;
    }
''' + method("component_references", None) + "\n" + method("has_provider_references", "HINT") + "\n" + method("has_component_references", "FULL") + r'''
}
fn unverified_manifest_light(file:&File)->io::Result<Manifest>{
    let mut declared=Declared::default();
    let mode=file.metadata()?.len();
    let attr=|id|Attribute{resource_id:Some(id),value:Value::Reference(1)};
    let mut provider=Item::default();
    match mode {
        0=>provider.attributes.push(Attribute{resource_id:Some(AUTHORITIES.id),value:Value::Plain}),
        1=>declared.private_services.push(Item{attributes:vec![attr(ENABLED.id)],..Item::default()}),
        2=>declared.application_metadata.push(vec![attr(METADATA_VALUE)]),
        3=>provider.attributes.push(attr(AUTHORITIES.id)),
        4|5=>provider.attributes.push(attr(ENABLED.id)),
        _=>unreachable!(),
    }
    declared.private_providers.push(provider);
    Ok(Manifest{declared})
}
fn with_peeked_entry(file:&File,name:&str,limit:usize,visit:impl FnOnce(&[u8]))->io::Result<()>{
    assert_eq!((name,limit),("resources.arsc",MAX_ENTRY_SIZE));
    TABLE.fetch_add(1,SeqCst);
    if file.metadata()?.len()==5 {return Err(io::ErrorKind::InvalidData.into())}
    visit(b"table");
    Ok(())
}
// Both shapes must reach the same behavioral assertion across the API change.
trait Hint {fn manifest(self)->Manifest;}
impl Hint for (Manifest,bool) {fn manifest(self)->Manifest{self.0}}
impl Hint for Manifest {fn manifest(self)->Manifest{self}}
''' + "\n".join(function(source, n) for n in readers) + r'''
fn main()->io::Result<()>{
    let f=File::create("hint")?;
    for mode in 0..=5 {
        f.set_len(mode)?;
        let hint=unverified_manifest_for_providers(&f);
        let needs=mode>=3;
        if mode==5 {
            assert!(matches!(hint,Err(e) if e.kind()==io::ErrorKind::InvalidData));
        } else {
            assert_eq!(hint?.manifest().declared.resolved,needs);
        }
        assert_eq!(counts(),[1,0,usize::from(needs)],"mode={mode}");
        let full=unverified_manifest(&f);
        if mode==5 {
            assert!(matches!(full,Err(e) if e.kind()==io::ErrorKind::InvalidData));
        } else {
            assert_eq!(full?.declared.resolved,mode!=0);
        }
        assert_eq!(counts(),[0,1,usize::from(mode!=0)]);
    }
    Ok(())
}
''')
