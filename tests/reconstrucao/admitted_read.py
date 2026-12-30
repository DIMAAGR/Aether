"""R247-AR. Change the receipt by rename while a real file is being read."""
import unittest

from .container_source import apk_digest_source, container_package_source, container_source
from .selecao import ROOT, function, pilot


def exercise(case):
    source = container_source("location", "publication", "inventory")
    private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
    names = """located receipt versioned_receipt stored_checked checked_directory
               checked_receipt validate_admitted admitted_bytes admitted_splits
               base base_with_digest base_mapped_with_digest others check_stored verify_admitted stream_base""".split()
    for name in ("with_receipt", "read_admitted", "apk_parent", "matches_set", "map_apk", "verify_splits"):
        if "fn " + name in source:
            names.append(name)
    pilot(r'''
use std::{fs::{self,File},io::{self, ErrorKind},os::fd::AsRawFd,
          sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static LOOKUP:AtomicUsize=AtomicUsize::new(0);
static PARSE:AtomicUsize=AtomicUsize::new(0);
static HASH:AtomicUsize=AtomicUsize::new(0);
static DUP:AtomicUsize=AtomicUsize::new(0);
static DIRS:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
fn work()->(usize,usize,usize,usize,usize) {
    (DIRS.swap(0,SeqCst),COPIES.swap(0,SeqCst),PEAK.swap(0,SeqCst),LIVE.load(SeqCst),HASH.swap(0,SeqCst))
}
static ROOT:AtomicUsize=AtomicUsize::new(0);
const MANIFEST_NAME:&str="receipt";
const MANIFEST_LIMIT:usize=128;
const SOURCE_LIMIT:u64=1024;
mod platforms { pub mod memory { pub mod file {
    use super::super::super::*;
    #[derive(Debug)]
    pub struct ReadOnlyMap(pub File,pub Vec<u8>);
    impl Drop for ReadOnlyMap {
        fn drop(&mut self){LIVE.fetch_sub(1,SeqCst);}
    }
    impl ReadOnlyMap {pub fn metadata(&self)->io::Result<fs::Metadata>{self.0.metadata()}}
    impl std::ops::Deref for ReadOnlyMap {
        type Target=[u8];
        fn deref(&self)->&[u8]{&self.1}
    }
}}}
use platforms::memory::file::ReadOnlyMap;
mod android {pub mod admission {
    pub fn split_file(name:&str)->String{format!("{name}.apk")}
}}
struct Manifest {package:String,base:String,sha256:String,parts:Vec<(String,String)>}
impl Manifest {
    fn parse(bytes:&[u8])->Result<Self,String>{
        PARSE.fetch_add(1,SeqCst);
        let parts=match bytes {
            b"original"=>vec![("a".into(),"A".into()),("b".into(),"B".into())],
            b"rename"=>vec![("x".into(),"A".into()),("b".into(),"B".into())],
            b"reverse"=>vec![("b".into(),"B".into()),("a".into(),"A".into())],
            _=>return Err("bad receipt".into())
        };
        Ok(Self{package:"com.a".into(),base:"package/2/base.apk".into(),sha256:"BASE".into(),parts})
    }
    fn splits(&self)->&[(String,String)]{&self.parts}
}
struct Split {name:String,digest:String}
#[derive(Copy,Clone)]
struct AdmittedApp<'a>(&'a [Split]);
impl AdmittedApp<'_>{
    fn package(self)->&'static str{"com.a"}
    fn digest(self)->&'static str{"BASE"}
    fn splits(&self)->&[Split]{self.0}
}
fn package_name(s:&str)->bool{s=="com.a"}
fn home()->io::Result<()>{Ok(())}
fn root(_: &(),_:bool)->io::Result<()>{Ok(())}
fn locate(_: &(),_:&str)->io::Result<File>{
    LOOKUP.fetch_add(1,SeqCst);
    let f=File::open(".")?;
    ROOT.store(f.as_raw_fd() as usize,SeqCst);
    Ok(f)
}
fn invalid(reason:impl std::fmt::Display)->io::Error{io::Error::new(ErrorKind::InvalidData,reason.to_string())}
fn sha256_hex(bytes:&[u8])->String {
    HASH.fetch_add(1,SeqCst);
    if fs::exists("swap").unwrap(){fs::rename("swap",MANIFEST_NAME).unwrap();}
    String::from_utf8(bytes.to_vec()).unwrap()
}
mod shared { pub mod algorithms { pub mod digest {
    use super::super::super::*;
    pub fn sha256_stream_hex(mut f:&File,limit:u64)->io::Result<String>{
        use std::io::Read;
        assert_eq!(limit,SOURCE_LIMIT);
        let mut bytes=vec![];
        f.read_to_end(&mut bytes)?;
        Ok(sha256_hex(&bytes))
    }
}}}
mod files {
    use super::*;
    use std::io::Read;
    pub fn open_directory(dir:&File,name:&[u8])->io::Result<File>{
        DIRS.fetch_add(1,SeqCst);
        if name==b"package" && dir.as_raw_fd() as usize!=ROOT.load(SeqCst){DUP.fetch_add(1,SeqCst);}
        let path=match name { b"package"=>"package", b"2"=>"package/2", _=>panic!() };
        File::open(path)
    }
    pub fn open(_: &File,name:&[u8],_:bool,_:bool,_:bool)->io::Result<File>{
        assert_eq!(name,b"receipt"); File::open(MANIFEST_NAME)
    }
    pub fn read_versioned_object(_: &File,name:&[u8],limit:usize)->io::Result<(Vec<u8>,fs::Metadata)>{
        assert_eq!((name,limit),(b"receipt".as_slice(),MANIFEST_LIMIT));
        Ok((fs::read(MANIFEST_NAME)?,fs::metadata(MANIFEST_NAME)?))
    }
    pub fn open_private_object(dir:&File,name:&[u8],limit:u64)->io::Result<(File,fs::Metadata)>{
        use std::os::unix::fs::MetadataExt;
        assert_eq!(limit,SOURCE_LIMIT);
        assert_eq!(dir.metadata()?.ino(),fs::metadata("package/2")?.ino());
        let f=File::open(format!("package/2/{}",std::str::from_utf8(name).unwrap()))?;
        let before=f.metadata()?;
        Ok((f,before))
    }
    pub fn map_versioned_object(dir:&File,name:&[u8],limit:usize)->io::Result<(ReadOnlyMap,fs::Metadata)>{
        use std::os::unix::fs::MetadataExt;
        assert_eq!(limit,SOURCE_LIMIT as usize);
        assert_eq!(dir.metadata()?.ino(),fs::metadata("package/2")?.ino());
        let mut f=File::open(format!("package/2/{}",std::str::from_utf8(name).unwrap()))?;
        let before=f.metadata()?;
        let mut bytes=vec![];
        f.read_to_end(&mut bytes)?;
        PEAK.fetch_max(LIVE.fetch_add(1,SeqCst)+1,SeqCst);
        Ok((ReadOnlyMap(f,bytes),before))
    }
    pub fn read_object(dir:&File,name:&[u8],limit:usize)->io::Result<(Vec<u8>,u64)>{
        COPIES.fetch_add(1,SeqCst);
        let (mut file,_)=open_private_object(dir,name,limit as u64)?;
        let mut bytes=Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok((bytes,0))
    }
''' + function(private, "same_version") + r'''
}
mod container {
    use super::*;
''' + container_package_source() + apk_digest_source() + "\n" + "\n".join(function(source, n) for n in names) + r'''
    pub(super) fn verify_for_test(dir:&File,m:&Manifest)->io::Result<()>{check_stored(dir,m)}
    pub(super) fn mapped()->io::Result<()>{
        let dir=located("com.a")?;
        let saved=receipt(&dir,"com.a")?;
        assert_eq!(&*base_mapped_with_digest(&dir,&saved)?.0,b"BASE");
        Ok(())
    }
}
use container::{receipt as receipt_for_test_inner, verify_for_test};
fn receipt_for_test(dir:&File)->io::Result<Manifest>{receipt_for_test_inner(dir,"com.a")}
fn counts()->(usize,usize,usize){
    (LOOKUP.swap(0,SeqCst),PARSE.swap(0,SeqCst),HASH.swap(0,SeqCst))
}
fn main()->io::Result<()>{
    fs::create_dir_all("package/2")?;
    fs::write("package/2/base.apk","BASE")?;
    fs::write("package/2/a.apk","A")?;
    fs::write("package/2/b.apk","B")?;
    fs::write(MANIFEST_NAME,"original")?;
    let parts=[Split{name:"a".into(),digest:"A".into()},Split{name:"b".into(),digest:"B".into()}];
    let app=AdmittedApp(&parts);
''' + case + "\nOk(())\n}")


class AdmittedRead(unittest.TestCase):
    def test_once(self):
        exercise(r'''
    assert_eq!(container::admitted_bytes(app)?,b"BASE");
    let base=counts();
    let parts=container::admitted_splits(app)?;
    assert_eq!(parts.len(),2);
    assert_eq!((&*parts[0],&*parts[1]),(b"A".as_slice(),b"B".as_slice()));
    let splits=counts();
    for mismatch in ["rename","reverse"] {
        fs::write(MANIFEST_NAME,mismatch)?;
        assert_eq!(container::admitted_bytes(app).unwrap_err().kind(),ErrorKind::PermissionDenied);
        assert_eq!(container::admitted_splits(app).unwrap_err().kind(),ErrorKind::PermissionDenied);
        assert_eq!(counts(),(2,2,0));
    }
    fs::write(MANIFEST_NAME,"original")?;
    fs::write("package/2/base.apk","BAD")?;
    assert_eq!(container::admitted_bytes(app).unwrap_err().kind(),ErrorKind::InvalidData);
    fs::write("package/2/b.apk","BAD")?;
    assert_eq!(container::admitted_splits(app).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!((base,splits),((1,1,1),(1,1,2)));
''')

    def test_base_swap(self):
        exercise(r'''
    for substitute in ["original","rename"] {
        fs::write("swap",substitute)?;
        assert_eq!(container::admitted_bytes(app).unwrap_err().kind(),ErrorKind::InvalidData);
        assert_eq!(counts(),(1,1,1));
    }
''')

    def test_split_swap(self):
        exercise(r'''
    for substitute in ["original","reverse"] {
        fs::write("swap",substitute)?;
        assert_eq!(container::admitted_splits(app).unwrap_err().kind(),ErrorKind::InvalidData);
        assert_eq!(counts(),(1,1,2));
    }
''')

    def test_parent(self):
        exercise(r'''
    container::admitted_bytes(app)?;
    container::mapped()?;
    container::admitted_splits(app)?;
    assert_eq!(DUP.load(SeqCst),0);
''')

    def test_private_contract(self):
        source = container_source("location", "publication", "inventory")
        private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        stream = function(source, "stream_base")
        self.assertEqual(stream.count("files::open_private_object("), 1)
        self.assertLess(stream.index("open_private_object("), stream.index("digest_open_apk("))
        self.assertIn("digest_open_apk(&file, &before, SOURCE_LIMIT)?", stream)
        digest = apk_digest_source()
        self.assertLess(digest.index("sha256_stream_hex("), digest.index("files::same_version("))
        self.assertIn("files::same_version(before, &file.metadata()?)?", digest)
        for reader in ("map_versioned_object", "read_versioned_object"):
            self.assertIn("open_private_object(", function(private, reader))
        self.assertIn("metadata.uid() != dir.metadata()?.uid()", function(private, "open_private_object"))

    def test_foreign_parent(self):
        from .custo_container import run_case
        run_case(r'''
    assert_eq!(container::stored_file_and_digest("com.a").unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(),(1,1,0,0));
    let parts = [Split { name:"config".into(), digest:"split-a".into() }];
    assert_eq!(container::verify_admitted(AdmittedApp(&parts)).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(counts(),(1,1,0,1));
''', foreign_parent=True)
