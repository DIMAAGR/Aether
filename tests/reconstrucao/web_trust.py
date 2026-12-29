"""AET-249. The code check of the WebView follows the version it was made for."""
import textwrap
import unittest

from .selecao import ROOT, pilot

SOURCE = ROOT / "src/core/app/activity/visual/neighbors/mod.rs"


def method(name):
    text = SOURCE.read_text()
    start = text.index(f"    fn {name}(")
    return textwrap.dedent(text[start:text.index("\n    }\n", start) + 7])


def forgets():
    """What a change of one package drops, up to the first question about it."""
    text = SOURCE.read_text()
    start = text.index("            let old = {\n", text.index("(package, change) in found"))
    return text[start:text.index("            let seen =", start)]


class WebTrust(unittest.TestCase):
    def test_changed_provider(self):
        pilot(r"""
use std::{cell::{Cell,RefCell,RefMut},collections::{BTreeMap,BTreeSet},io};
mod android { pub mod web { pub mod provider {
    pub const PACKAGE:&str="org.aether.webview";
    pub fn trusted(file:&u32)->std::io::Result<bool>{super::super::super::READS.with(|n|n.set(n.get()+1));Ok(*file==1)}
}}}
thread_local!{static READS:Cell<u32>=const{Cell::new(0)};static VERSION:Cell<u32>=const{Cell::new(1)};}
mod container{pub fn base_file(_:&str)->std::io::Result<u32>{Ok(super::VERSION.with(|v|v.get()))}}
#[derive(Default)] struct State{listed:Option<()>,libraries:BTreeMap<(String,String),()>,known:BTreeMap<String,Option<u32>>,callers:BTreeSet<String>}
struct Own;impl Own{fn package(&self)->&str{"own"}}
struct Shared{own:Own,state:RefCell<State>}
impl Shared{fn state(&self)->RefMut<'_,State>{self.state.borrow_mut()}}
#[derive(Debug,PartialEq)] struct Other(u32);
struct Neighbors{shared:Shared,web_trusted:Option<bool>}
impl Neighbors{
fn installed(&mut self,_:&str)->io::Result<Option<Other>>{Ok(Some(Other(VERSION.with(|v|v.get()))))}
fn changed(&mut self,package:String){
""" + forgets() + "let _=old;}\n" + method("web_provider") + r"""}
fn main(){
    let mut own=Neighbors{shared:Shared{own:Own,state:RefCell::default()},web_trusted:None};
    let reads=||READS.with(|n|n.get());
    assert_eq!(own.web_provider().unwrap(),Some(Other(1)));
    assert_eq!(own.web_provider().unwrap(),Some(Other(1)));
    assert_eq!(reads(),1,"one check for one version");
    own.changed("com.example".into());
    own.web_provider().unwrap();
    assert_eq!(reads(),1,"another package changes nothing here");
    VERSION.with(|v|v.set(2));
    own.changed("org.aether.webview".into());
    assert_eq!(own.web_provider().unwrap(),None,"code that was never checked is offered");
    VERSION.with(|v|v.set(1));
    own.changed("org.aether.webview".into());
    assert_eq!(own.web_provider().unwrap(),Some(Other(1)));
    assert_eq!(reads(),3);
}
""")
