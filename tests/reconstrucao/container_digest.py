"""R247-CVD. The digest that proves an APK of a container also names its inventory."""
import unittest

from .selecao import PACKAGE, ROOT, function, pilot
from .shared_hex import hex_functions

SRC = ROOT / "src"
ENV = SRC / "subsystems/environment"


def production(path):
    return path.read_text().split("\n#[cfg(test)]")[0].replace('#[cfg(feature = "keystore")]', "")


# The digest and the APK reader are stand-ins that count passes over the same
# bytes. An APK here is one line: package, version, split and ABI.
HOST = r"""
mod shared{pub mod algorithms{pub mod digest{
    pub fn sha256_hex(b:&[u8])->String{
        crate::HASHED.with(|h|h.borrow_mut().push(b.to_vec()));
        let n=b.iter().fold(7u64,|a,b|a.wrapping_mul(31).wrapping_add(*b as u64));
        format!("{n:064x}")}
}}pub mod codecs{pub mod json{
"""
PACKAGES = r"""
pub mod package{
    pub const MAX_APK_SIZE:u64=4096;
    pub type ApkError=String;
    #[derive(Debug)]pub struct Apk{pub package:String,pub version_code:Option<i64>,
        pub version_name:Option<String>,pub split:Option<String>}
    #[derive(Debug)]pub struct Inventory{pub sha256:String,pub manifest:Apk,abi:String}
    impl Inventory{pub fn abis(&self)->Vec<&str>{if self.abi=="-"{vec![]}else{vec![&self.abi]}}}
    pub fn inspect(b:&[u8])->Result<Inventory,String>{
        inspect_with_arm64_native_compat_and_digest(b,None,|_:&(),_:()|{})}
    pub fn inspect_with_arm64_native_compat_and_digest(b:&[u8],digest:Option<&str>,_:impl FnMut(&(),()))
        ->Result<Inventory,String>{
        let sha256=digest.map(str::to_owned)
            .unwrap_or_else(||crate::shared::algorithms::digest::sha256_hex(b));
        let text=std::str::from_utf8(b).map_err(|e|e.to_string())?;
        let v:Vec<_>=text.split(' ').collect();
        let [p,n,s,a]=v[..] else{return Err("apk".into())};
        Ok(Inventory{sha256,abi:a.into(),manifest:Apk{package:p.into(),version_code:n.parse().ok(),
            version_name:None,split:(s!="-").then(||s.into())}})}
}
"""
CHECK = r"""
thread_local!{static HASHED:std::cell::RefCell<Vec<Vec<u8>>> =const{std::cell::RefCell::new(vec![])};}
use subsystems::environment::{container::{Rule,validate},manifest::*};
use std::{fs,path::{Path,PathBuf}};
struct Dir(PathBuf);impl Drop for Dir{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn sum(b:&str)->String{let s=shared::algorithms::digest::sha256_hex(b.as_bytes());
    HASHED.with(|h|h.borrow_mut().clear());s}
fn run(root:&Path)->(Result<String,Rule>,usize){
    HASHED.with(|h|h.borrow_mut().clear());
    let r=validate(root).map(|r|{assert_eq!(r.inventory.sha256,r.manifest.sha256);r.inventory.sha256})
        .map_err(|e|e.rule);
    (r,HASHED.with(|h|h.borrow().len()))}
fn main(){
    let dir=Dir(std::env::temp_dir().join(format!("aether-cvd-{}",std::process::id())));
    fs::create_dir_all(dir.0.join("package")).unwrap();
    let (base,split)=("com.test 3 - arm64-v8a","com.test 3 config.pt x86_64");
    let details=|splits:&[(&str,&str)]|Details{instance:"b".repeat(32),generation:1,version_code:3,
        version_name:None,signers:vec![],lineage:vec![],
        abis:if splits.is_empty(){vec!["arm64-v8a".into()]}else{vec!["arm64-v8a".into(),"x86_64".into()]},
        installed_at:1,install_source:None,
        splits:splits.iter().map(|(n,s)|(n.to_string(),sum(s))).collect()};
    let put=|declared:&str,found:&str,splits:&[(&str,&str)],stored:&str|{
        let (manifest,wire)=Manifest::installed("com.test","package/base.apk",&sum(declared),details(splits)).unwrap();
        fs::write(dir.0.join(MANIFEST_NAME),wire).unwrap();
        fs::write(dir.0.join("package/base.apk"),found).unwrap();
        for (n,_) in splits{let p=dir.0.join(manifest.split_path(n));
            fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,stored).unwrap();}};
    put(base,base,&[],"");let one=run(&dir.0);assert_eq!(one.0,Ok(sum(base)));
    put(base,base,&[("config.pt",split)],split);let two=run(&dir.0);assert_eq!(two.0,Ok(sum(base)));
    // The bytes still have to match the manifest before they are inspected.
    put(base,"com.evil 3 - arm64-v8a",&[],"");assert_eq!(run(&dir.0),(Err(Rule::Hash),1));
    put(base,base,&[("config.pt",split)],"com.evil 3 config.pt x86_64");
    assert_eq!(run(&dir.0).0,Err(Rule::Hash));
    let other="com.other 3 - arm64-v8a";
    put(other,other,&[],"");assert_eq!(run(&dir.0).0,Err(Rule::Identity));
    put("junk","junk",&[],"");assert_eq!(run(&dir.0).0,Err(Rule::ApkInvalid));
    assert_eq!((one.1,two.1),(1,2),"one digest for each APK");
}
"""


class ContainerDigest(unittest.TestCase):
    def test_one_digest_per_apk(self):
        admission = production(PACKAGE.parent / "admission/digest.rs")
        admission += "\n" + hex_functions()
        rules = "\n".join(function(admission, n) for n in (
            "java_name", "package_name", "split_name", "split_file", "hex_text", "hex"))
        pilot(HOST + production(SRC / "shared/codecs/json.rs").replace(
            '#[cfg(any(test, feature = "keystore"))]', "")
            + "\n}}}\nmod subsystems{pub mod android{\n" + PACKAGES + "pub mod admission{\n"
            + rules.replace("pub(super)", "pub(crate)") + "\n}}\npub mod environment{pub mod container{\n"
            + production(ENV / "container.rs").replace("//!", "//") + "\n}\npub mod manifest{\n"
            + production(ENV / "manifest.rs").replace("//!", "//") + "\n}}}\n" + CHECK)


if __name__ == "__main__":
    unittest.main()
