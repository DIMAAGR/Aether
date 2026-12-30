"""AET-247. An approval hashes and reads each APK it received only as often as it must."""
import unittest

from .container_source import container_source
from .selecao import ROOT, function, pilot

VISUAL = ROOT / "src/core/app/activity/visual"


def cut(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at)]


# An APK of the pilot is text: "<split or ->,<signer>,<required>,<provided>,<code>".
PACKAGE = r"""
use std::{cell::Cell,collections::BTreeMap,fs,io::{self,ErrorKind},ops::Deref,path::Path};
thread_local!{
    static HASHES:Cell<usize>=Cell::default();
    static TYPE_READS:Cell<usize>=Cell::default();
    static OUTLINES:Cell<usize>=Cell::default();
    static INSPECTIONS:Cell<usize>=Cell::default();
    static VERIFIED:Cell<usize>=Cell::default();
}
fn add(counter:&'static std::thread::LocalKey<Cell<usize>>){counter.set(counter.get()+1)}
fn name(bytes:&[u8])->String{format!("sha:{}",String::from_utf8_lossy(bytes))}
fn sha256_hex(bytes:&[u8])->String{add(&HASHES);name(bytes)}
mod package {
    use super::*;
    #[derive(Clone,Debug,Default)] pub struct Manifest{
        pub package:String,pub version_code:Option<i64>,pub split:Option<String>,asks:String,is:String}
    impl Manifest{
        pub fn isolates_splits(&self)->bool{false}
        pub fn has_components(&self)->bool{false}
        pub fn revision(&self)->u32{0}
        pub fn needs_splits(&self)->bool{!self.asks.is_empty()}
        pub fn split_types(&self)->[Vec<&str>;2]{
            add(&TYPE_READS);
            [&self.asks,&self.is].map(|v|v.split('+').filter(|s|!s.is_empty()).collect())
        }
    }
    pub struct Outline{pub manifest:Manifest,pub abis:Vec<String>}
    pub struct Inventory{pub manifest:Manifest,pub sha256:String}
    fn manifest(bytes:&[u8])->Result<Manifest,String>{
        let text=std::str::from_utf8(bytes).unwrap();
        let f:Vec<_>=text.split(',').collect();
        if f.len()!=5{return Err("zip".into())}
        Ok(Manifest{package:"com.x".into(),version_code:Some(1),split:(f[0]!="-").then(||f[0].into()),
            asks:f[2].into(),is:f[3].into()})
    }
    pub fn outline(bytes:&[u8],_:&str)->Result<Outline,String>{
        add(&OUTLINES);Ok(Outline{manifest:manifest(bytes)?,abis:vec!["arm64-v8a".into()]})
    }
    pub fn inspect(bytes:&[u8])->Result<Inventory,String>{
        add(&INSPECTIONS);
        if bytes.ends_with(b"bad"){return Err("dex".into())}
        Ok(Inventory{manifest:manifest(bytes)?,sha256:sha256_hex(bytes)})
    }
    pub fn inspect_with_arm64_native_compat_and_digest(bytes:&[u8],digest:Option<&str>,_:impl FnMut(&(),()))
        ->Result<Inventory,String>{
        add(&INSPECTIONS);
        if bytes.ends_with(b"bad"){return Err("dex".into())}
        Ok(Inventory{manifest:manifest(bytes)?,sha256:digest.map_or_else(||sha256_hex(bytes),str::to_owned)})
    }
    pub mod app_info{pub fn debuggable(m:&super::Manifest)->std::io::Result<bool>{Ok(m.asks=="debug")}}
    pub mod signature{
        use super::super::*;
        #[derive(Clone,Debug)] pub struct VerifiedSignature{pub signers:Vec<String>}
        #[derive(Debug)] pub enum SignatureError{Rejected(String),Host(String)}
        impl std::fmt::Display for SignatureError{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"{self:?}")}}
        impl std::error::Error for SignatureError{}
        pub fn verify_for_storage(bytes:&[u8])->Result<Option<VerifiedSignature>,SignatureError>{
            verify_for_storage_with_digest(bytes,&sha256_hex(bytes))
        }
        pub fn verify_for_storage_with_digest(bytes:&[u8],digest:&str)->Result<Option<VerifiedSignature>,SignatureError>{
            add(&VERIFIED);
            // The real verifier answers with the digest of what it read.
            if digest!=name(bytes){return Err(SignatureError::Host("digest".into()))}
            let text=std::str::from_utf8(bytes).unwrap();
            match text.split(',').nth(1).unwrap(){
                "v1"=>Ok(None),
                "forged"=>Err(SignatureError::Rejected("forged".into())),
                "down"=>Err(SignatureError::Host("down".into())),
                signer=>Ok(Some(VerifiedSignature{signers:vec![signer.into()]})),
            }
        }
    }
}
"""

RECEIVED = r"""
#[derive(Clone,Debug,Default)] struct Split{name:String,digest:String,revision:u32}
fn split_name(name:&str)->bool{!name.is_empty()}
const MAX_SPLITS:usize=4;
mod admission_check{
    use super::*;
    pub fn split_profile(bytes:&[u8],digest:&str)->io::Result<(package::Outline,package::signature::VerifiedSignature)>{
        let signed=package::signature::verify_for_storage_with_digest(bytes,digest).map_err(io::Error::other)?;
        Ok((package::outline(bytes,digest).map_err(io::Error::other)?,signed.ok_or(ErrorKind::InvalidData)?))
    }
}
fn read_source(path:&Path)->io::Result<Vec<u8>>{fs::read(path)}
struct Received{bytes:Vec<u8>,inventory:package::Inventory,
    signature:Option<package::signature::VerifiedSignature>,splits:Vec<splits::SplitApk<Vec<u8>>>}
"""


class ApprovalCost(unittest.TestCase):
    def test_folder(self):
        """A base and two splits: one digest each, and no manifest read to repeat an answer."""
        source = (VISUAL / "splits.rs").read_text()
        owner = cut(source, "fn refused(", "/// What the volume of an app gets")
        apk = (ROOT / "src/core/constants/android/apk.rs").read_text()
        owner = next(line for line in apk.splitlines() if "const ARM64_ABI:" in line) + "\n" + owner
        approval = container_source("approval")
        methods = cut(approval, "    fn read(path", "    fn digest(") + cut(
            approval, "    /// Only an installation asks", "pub fn preview_install")
        pilot(PACKAGE + RECEIVED + "mod splits{use super::*;" + owner + "}\nimpl Received{" + methods + r"""
fn folder(name:&str,files:&[&str])->std::path::PathBuf{
    let dir=std::env::current_dir().unwrap().join(name);fs::create_dir(&dir).unwrap();
    for (i,text) in files.iter().enumerate(){fs::write(dir.join(format!("{i}.apk")),text).unwrap();}
    dir
}
fn run(name:&str,files:&[&str])->(Result<Vec<String>,ErrorKind>,Option<String>,[usize;4]){
    for c in [&HASHES,&OUTLINES,&INSPECTIONS,&VERIFIED,&TYPE_READS]{c.set(0)}
    let received=Received::read(&folder(name,files));
    let missing=received.as_ref().ok().and_then(|r|r.complete().err()).map(|e|e.to_string());
    let got=received.map(|r|{
        assert_eq!(r.inventory.sha256,name_of(&r.bytes));
        r.splits.iter().map(|p|{assert_eq!(p.split.digest,name_of(&p.bytes));p.split.name.clone()}).collect()
    }).map_err(|e|e.kind());
    (got,missing,[HASHES.get(),OUTLINES.get(),INSPECTIONS.get(),VERIFIED.get()])
}
fn name_of(bytes:&[u8])->String{name(bytes)}
fn main(){
    let (got,missing,counts)=run("whole",&["-,a,abi+pt,,ok","pt,a,,pt,ok","arm,a,,abi,ok"]);
    assert_eq!(got,Ok(vec!["arm".to_owned(),"pt".into()]));
    assert_eq!(missing,None);
    // `read` still has to tell the base from the rest before anything is checked.
    assert_eq!(counts,[3,5,1,3],"digests, manifests, inventories, signatures");
    assert_eq!(TYPE_READS.get(),3);
    let (got,missing,counts)=run("optional",&["-,a,,,ok","arm,a,more,abi,ok"]);
    assert_eq!(got.unwrap(),["arm"]);
    assert_eq!(missing,None);
    assert_eq!(counts,[2,3,1,2],"optional splits still require verification");
    assert_eq!(TYPE_READS.get(),0,"no type lists needed for optional splits");
    let (got,missing,_)=run("part",&["-,a,abi+pt,,ok","arm,a,,abi,ok"]);
    assert_eq!(got,Ok(vec!["arm".to_owned()]));
    assert!(missing.unwrap().contains("(pt)"));
    // What a split asks for counts too.
    assert!(run("asks",&["-,a,abi,,ok","arm,a,more,abi,ok"]).1.unwrap().contains("(more)"));
    assert_eq!(run("signer",&["-,a,,,ok","arm,b,,,ok"]).0,Err(ErrorKind::PermissionDenied));
    assert_eq!(run("twice",&["-,a,,,ok","arm,a,,,1","arm,a,,,2"]).0,Err(ErrorKind::InvalidInput));
    assert_eq!(run("forged",&["-,forged,,,ok"]).0,Err(ErrorKind::Other));
    assert_eq!(run("dex",&["-,a,,,bad"]).0,Err(ErrorKind::Other));
}""")

    def test_file(self):
        """A file outside the profile is hashed once, and an admitted one is not read whole again."""
        text = (VISUAL / "launch.rs").read_text().replace("pub fn ", "fn ")
        selection = (VISUAL / "selection.rs").read_text()
        body = cut(text, "/// The app and the bytes to open outside", "pub(super) fn origin(")
        pilot(PACKAGE + r"""
use package::signature;
thread_local!{static ASKED:Cell<Option<(Signature,bool,bool)>>=Cell::default();}
#[derive(Clone,Copy,Debug,PartialEq)] struct AdmittedApp(&'static str);
impl AdmittedApp{
    fn from_digest(digest:&str)->Option<Self>{(digest=="sha:-,a,debug,,known").then_some(Self("sha:-,a,debug,,known"))}
    fn digest(self)->&'static str{self.0}
    fn signer(self)->&'static str{"a"}
}
mod external{use super::*;pub fn authenticate_with_digest(bytes:&[u8],digest:&str)->io::Result<AdmittedApp>{
    if bytes.ends_with(b"ok"){return Ok(AdmittedApp(digest.to_owned().leak()))}
    Err(io::Error::other("outside"))
}}
#[derive(Clone,Copy,Debug,PartialEq)] enum Signature{Verified,Legacy,Invalid}
#[derive(Clone,Copy,Debug,PartialEq)] enum Operation{Install,Run,Debug{authorized:bool}}
#[derive(Clone,Copy,Debug,PartialEq)] enum Mode{Developer,Automation}
#[derive(Clone,Copy,Debug,PartialEq)] enum Environment<'a>{Installed,Named(&'a str),Disposable}
impl Environment<'_>{fn mode(self,automation:bool)->Mode{if automation{Mode::Automation}else{Mode::Developer}}}
#[derive(Clone,Copy,Debug,PartialEq)] enum Place{Container,Named,Disposable}
fn origin(app:Option<&AdmittedApp>)->bool{app.is_some()}
mod environment{pub struct D;impl D{pub fn automation(&self,_:Option<&str>,_:&str)->bool{true}pub fn tool(&self,_:&str,_:&str)->bool{true}}
    pub fn declaration()->std::io::Result<D>{Ok(D)}}
mod policy{use super::*;
    pub struct Request{pub mode:Mode,pub origin:bool,pub signature:Signature,pub debuggable:bool,
        pub operation:Operation,pub place:Place,pub declared:bool}
    #[derive(Debug)] pub struct Denial;
    impl std::fmt::Display for Denial{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"denied")}}
    impl From<Denial> for io::Error{fn from(_:Denial)->Self{ErrorKind::PermissionDenied.into()}}
    pub fn decide(r:&Request)->Result<(),Denial>{
        ASKED.set(Some((r.signature,r.debuggable,r.declared)));
        if r.origin{Ok(())}else{Err(Denial)}
    }
}
type Mapped=(Box<[u8]>,());
fn selection_with_data(target:&str)->io::Result<Option<(AdmittedApp,Option<Mapped>)>>{Ok(match target{
    "com.x"=>Some((AdmittedApp("sha:-,a,,,ok"),Some((Box::from(*b"-,a,,,ok"),())))),
    "counter"=>Some((AdmittedApp("sha:-,a,debug,,known"),None)),
    _=>None})}
mod container{use super::*;pub fn admitted_bytes(app:AdmittedApp)->io::Result<Vec<u8>>{Ok(app.0[4..].into())}}
fn read_source(path:&Path)->io::Result<Vec<u8>>{Ok(path.to_str().unwrap().into())}
""" + function(selection, "admitted").replace("pub(super) ", "") + body + r"""
type Asked=Option<(Signature,bool,bool)>;
fn run(target:&str,mode:Mode)->(Result<&'static str,(ErrorKind,String)>,Asked,[usize;4]){
    for c in [&HASHES,&OUTLINES,&INSPECTIONS,&VERIFIED]{c.set(0)}ASKED.set(None);
    let got=subject(target,Environment::Named("n"),mode).map(|(app,_)|app.digest()).map_err(|e|(e.kind(),e.to_string()));
    (got,ASKED.get(),[HASHES.get(),OUTLINES.get(),INSPECTIONS.get(),VERIFIED.get()])
}
fn main(){
    use Signature::*;
    let dev=Mode::Developer;
    let denied=|t:&str|Err((ErrorKind::PermissionDenied,t.to_owned()));
    // Refused files keep the whole inspection. Only its digest is not repeated.
    assert_eq!(run("-,a,debug,,x",dev),(denied("denied (outside)"),Some((Verified,true,false)),[1,0,1,1]));
    assert_eq!(run("-,v1,,,x",dev),(denied("denied (outside)"),Some((Legacy,false,false)),[1,0,1,1]));
    assert_eq!(run("-,forged,debug,,x",dev),(denied("denied (outside)"),Some((Invalid,false,false)),[1,0,0,1]));
    assert_eq!(run("-,down,,,x",dev).0.unwrap_err().0,ErrorKind::Other);
    assert_eq!(run("-,a,,,bad",dev).0,Err((ErrorKind::Other,"dex".into())));
    // An admission already read all the code in these bytes.
    assert_eq!(run("-,a,debug,,known",dev),(Ok("sha:-,a,debug,,known"),Some((Verified,true,false)),[1,1,0,0]));
    assert_eq!(run("counter",dev),(Ok("sha:-,a,debug,,known"),Some((Verified,true,false)),[0,1,0,0]));
    assert_eq!(run("com.x",Mode::Automation),(Ok("sha:-,a,,,ok"),Some((Verified,false,true)),[0,1,0,0]));
    for (operation,refusal) in [("run",false),("debug",false),("none",true)]{
        let r=review(Path::new("-,a,,,ok"),operation,Environment::Named("n"),false,Some("k"));
        assert_eq!(r.is_err(),refusal);
    }
    let r=review(Path::new("-,a,,,x"),"install",Environment::Installed,false,None);
    assert_eq!(r.unwrap_err().to_string(),"permission denied");
}""")
