"""R247-IPT. Paths and attributes that one installd operation reads, over a synthetic tree."""
import unittest

from .installd import APP, BASE, IDENTITY, part
from .constant_modules import CORE
from .selecao import pilot

TREE = r"""
use std::{cell::RefCell,collections::BTreeMap,ffi::CStr,io,rc::Rc};
mod storage{
use super::*;
#[derive(Default)]pub struct Tree{
    pub replace_on_stat:Option<String>,
    pub change_home:Option<(String,Identity)>,
    pub confirmations:Vec<String>,
    pub nodes:BTreeMap<String,(Identity,u64)>,pub noted:BTreeMap<(String,&'static str),u64>,
    pub opens:Vec<String>,pub reads:Vec<String>,pub writes:Vec<String>,next:u64,
}
#[derive(Clone)]pub struct Directory{pub path:String,pub tree:Rc<RefCell<Tree>>}
impl Tree{pub fn put(&mut self,path:&str,identity:Identity){
    self.next+=1;let inode=self.next;self.nodes.insert(path.into(),(identity,inode));
}}
fn attribute(name:&CStr)->&'static str{
    match name.to_str().unwrap(){"user.inode_cache"=>"cache","user.inode_code_cache"=>"code_cache",_=>panic!()}
}
impl Directory{
    pub fn child(&self,name:&str)->String{
        if self.path.is_empty(){name.into()}else{format!("{}/{name}",self.path)}
    }
    pub fn open(&self,name:&str)->io::Result<Self>{
        let path=self.child(name);let mut tree=self.tree.borrow_mut();
        tree.opens.push(path.clone());
        if name=="code_cache" && tree.change_home.as_ref().is_some_and(|(home,_)|home==&self.path){
            let (_,replacement)=tree.change_home.take().unwrap();
            tree.nodes.get_mut(&self.path).unwrap().0=replacement;
        }
        if !tree.nodes.contains_key(&path){return Err(io::ErrorKind::NotFound.into())}
        Ok(Self{path,tree:self.tree.clone()})
    }
    pub fn walk(&self,path:&str)->io::Result<Self>{
        let mut at=self.clone();for name in path.split('/'){at=at.open(name)?;}Ok(at)
    }
    pub fn create(&self,name:&str,identity:&Identity)->io::Result<Self>{
        let path=self.child(name);let mut tree=self.tree.borrow_mut();
        if tree.nodes.contains_key(&path){return Err(io::ErrorKind::AlreadyExists.into())}
        tree.put(&path,identity.clone());drop(tree);
        Ok(Self{path,tree:self.tree.clone()})
    }
    pub fn identity(&self)->io::Result<Identity>{
        let mut tree=self.tree.borrow_mut();tree.reads.push(self.path.clone());
        Ok(tree.nodes[&self.path].0.clone())
    }
    pub fn verify_identity(&self,expected:&Identity)->io::Result<()>{
        let mut tree=self.tree.borrow_mut();
        tree.confirmations.push(self.path.clone());
        if &tree.nodes[&self.path].0!=expected{return Err(io::ErrorKind::PermissionDenied.into())}
        Ok(())
    }
    pub fn set_identity(&self,identity:&Identity)->io::Result<()>{
        let mut tree=self.tree.borrow_mut();tree.writes.push(self.path.clone());
        tree.nodes.get_mut(&self.path).unwrap().0=identity.clone();Ok(())
    }
    pub fn inode(&self)->io::Result<u64>{
        let mut t=self.tree.borrow_mut();
        let (identity,pinned)=t.nodes[&self.path].clone();
        if t.replace_on_stat.as_ref()==Some(&self.path){
            t.replace_on_stat=None;
            t.put(&self.path,identity);
        }
        Ok(pinned)
    }
    pub fn named_inode(&self,name:&CStr,cache:&Self)->io::Result<u64>{
        let held=cache.inode()?;
        let path=self.child(name.to_str().unwrap());
        if held!=self.tree.borrow().nodes[&path].1{return Err(io::ErrorKind::PermissionDenied.into())}
        Ok(held)
    }
    pub fn noted_inode(&self,name:&CStr)->io::Result<Option<u64>>{
        Ok(self.tree.borrow().noted.get(&(self.path.clone(),attribute(name))).copied())
    }
    pub fn note_inode(&self,name:&CStr,inode:u64)->io::Result<()>{
        self.tree.borrow_mut().noted.insert((self.path.clone(),attribute(name)),inode);Ok(())
    }
    pub fn entries(&self)->io::Result<Vec<(String,bool)>>{
        let prefix=self.child("");let prefix=if self.path.is_empty(){String::new()}else{prefix};
        Ok(self.tree.borrow().nodes.keys().filter_map(|k|k.strip_prefix(&prefix))
            .filter(|k|!k.is_empty()&&!k.contains('/')).map(|k|(k.to_owned(),true)).collect())
    }
    pub fn private(file:Self)->io::Result<Self>{Ok(file)}
    pub fn root(file:Self,_:&Identity)->io::Result<Self>{Ok(file)}
    pub fn require_empty(&self)->io::Result<()>{Ok(())}
    pub fn remove_pinned(&self,_:&str,_:&Self)->io::Result<()>{panic!("removal")}
    pub fn single_file(&self,_:&str)->io::Result<(Identity,u64)>{panic!()}
    pub fn remove_stage(&self,_:&str,_:&Self,_:Option<u64>)->io::Result<()>{panic!()}
}}
use storage::{Directory,Tree};
fn empty()->Directory{Directory{path:String::new(),tree:Rc::new(RefCell::new(Tree::default()))}}
fn count(list:&[String],path:&str)->usize{list.iter().filter(|p|*p==path).count()}
"""


class InstalldPaths(unittest.TestCase):
    def test_reopened_layout(self):
        layout = (BASE / "layout.rs").read_text().split("use std::io;", 1)[1].split("\n#[cfg(test)]")[0]
        layout = layout.replace("std::fs::File", "Directory")
        endpoint = part((BASE / "endpoint.rs").read_text(),
                        "    let contexts = SeappContexts::parse(seapp_contexts)?;\n", "    if prepared {")
        initial = part((BASE / "initial.rs").read_text(), "    let root = layout::reopen(storage)?;",
                       "    let data = AppData {")
        pilot(CORE + IDENTITY + TREE + r"""
mod layout{use super::*;
use crate::core::constants::android::storage as storage_paths;
""" + layout + r"""
pub fn rows()->Vec<&'static str>{DIRECTORIES.iter().chain(&CE).map(|r|r.0).collect()}
pub fn parents()->Vec<&'static str>{DIRECTORIES.iter().map(|r|r.0).collect()}
pub fn set_root(d:&Directory){d.tree.borrow_mut().put("",identity(ROOT));}
}
use std::io::ErrorKind::{self,InvalidData};
fn endpoint(storage:Directory,reopen:bool)->io::Result<(Directory,bool)>{
""" + endpoint.split("\n", 1)[1] + r"""
    Ok((data,prepared))
}
fn initial(storage:Directory)->io::Result<Directory>{
""" + initial + r"""
    Ok(root)
}
fn main(){
    let volume=empty();layout::set_root(&volume);
    let (_,prepared)=endpoint(volume.clone(),false).unwrap();
    assert!(prepared);
    let clear=||{let mut t=volume.tree.borrow_mut();t.opens.clear();t.reads.clear();};
    let mut twice=Vec::new();
    for run in [(|v|endpoint(v,true).map(|r|assert!(r.1))) as fn(Directory)->io::Result<()>,
                |v|initial(v).map(drop)]{
        clear();run(volume.clone()).unwrap();
        for row in layout::rows(){
            let reads=count(&volume.tree.borrow().reads,row);
            assert!(reads>0,"{row} not compared");
            if reads>1{twice.push(row);}
        }
        // Any row that differs still refuses the volume.
        for row in layout::rows(){
            let held=volume.tree.borrow().nodes[row].0.clone();
            volume.tree.borrow_mut().nodes.get_mut(row).unwrap().0.mode^=1;
            assert_eq!(run(volume.clone()).unwrap_err().kind(),ErrorKind::PermissionDenied,"{row}");
            volume.tree.borrow_mut().nodes.get_mut(row).unwrap().0=held;
        }
        let whole=volume.tree.borrow().nodes["media/0"].0.clone();
        volume.tree.borrow_mut().put("media/0/found",whole);
        assert_eq!(run(volume.clone()).unwrap_err().kind(),ErrorKind::Unsupported);
        volume.tree.borrow_mut().nodes.remove("media/0/found");
    }
    // A later Binder call compares the parents again.
    for row in layout::parents(){
        let held=volume.tree.borrow().nodes[row].0.clone();
        volume.tree.borrow_mut().nodes.get_mut(row).unwrap().0.uid+=1;
        assert!(layout::prepared_ce(&volume).is_err(),"{row}");
        volume.tree.borrow_mut().nodes.get_mut(row).unwrap().0=held;
    }
    // An old store opens for inspection and is not prepared.
    volume.tree.borrow_mut().nodes.retain(|path,_|!path.starts_with("vendor_ce"));
    assert!(!endpoint(volume.clone(),true).unwrap().1);
    assert_eq!(initial(volume.clone()).err().unwrap().kind(),InvalidData);
    assert!(twice.is_empty(),"compared twice in one opening: {} {twice:?}",twice.len());
}
""")

    def test_cache_handles(self):
        app = (APP.replace("pub(in super::super) fn", "fn").replace("pub(super) fn", "fn")
               .split("//! Creation, removal"))
        app = app[0] + app[1].split("use super::*;\n", 1)[1]
        pilot(CORE + IDENTITY + TREE + r"""
use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;
const EPERM:i32=1;const ENOENT:i32=2;const EINVAL:i32=22;const ENOSYS:i32=38;
#[derive(Clone,Debug,PartialEq)]struct Failure(String);
impl Failure{
    fn argument(m:impl Into<String>)->Self{Self(m.into())}
    fn service(_:i32,m:impl Into<String>)->Self{Self(m.into())}
    fn io(e:&io::Error,m:impl std::fmt::Display)->Self{Self(format!("{m}: {e}"))}
}
#[derive(Clone,Copy)]struct AdmittedApp;
impl AdmittedApp{fn target_sdk(self)->u16{35}fn package(self)->&'static str{"dev.fixture"}}
struct FixturePrincipal;
impl FixturePrincipal{#[allow(non_snake_case)]fn VisualProbe(_:AdmittedApp)->Self{Self}fn uid(&self)->u32{10042}}
fn default_se_info(_:i32)->String{"default".into()}
struct Labels(RefCell<String>);
impl Labels{fn data_label(&self,_:u32,_:&str,_:&str)->io::Result<String>{Ok(self.0.borrow().clone())}}
struct AppData<'a>{data:Directory,contexts:Labels,authorize:Box<dyn Fn(&str,u16,u32)->io::Result<()>+'a>}
impl AppData<'_>{fn require(&self,label:&str,bits:u32)->io::Result<()>{(self.authorize)(label,DIRECTORY,bits)}}
""" + app.replace("super::E", "crate::E").replace("pub(super) ", "") + r"""
fn main(){
    let data=empty();
    let put=|path:&str,label:&str|data.tree.borrow_mut().put(path,
        Identity{uid:1000,gid:1000,mode:0o771,label:label.into()});
    for path in ["data","user_de","user_de/0","misc","misc/profiles","misc/profiles/cur",
                 "misc/profiles/cur/0","misc/profiles/ref"]{put(path,"parent");}
    let app=AppData{data:data.clone(),contexts:Labels(RefCell::new("app".into())),
        authorize:Box::new(|_,_,_|Ok(()))};
    let args=CreateArgs{package:"dev.fixture".into(),user:0,flags:STORAGE_CE|STORAGE_DE,app:10042,
        seinfo:"default".into(),target_sdk:35,..Default::default()};
    let inode=|path:&str|data.tree.borrow().nodes[path].1;
    let label=|path:&str|data.tree.borrow().nodes[path].0.label.clone();
    let homes=["data/dev.fixture","user_de/0/dev.fixture"];
    let mut paid=Vec::new();
    // A new package, the same one again, a new label, then a cache that went away.
    for step in ["new","same","label","replaced"]{
        match step{
            "label"=>*app.contexts.0.borrow_mut()="other".into(),
            "replaced"=>{data.tree.borrow_mut().nodes.remove("data/dev.fixture/cache");}
            _=>{}
        }
        {let mut t=data.tree.borrow_mut();t.opens.clear();t.reads.clear();t.writes.clear();t.confirmations.clear();}
        let made=app.create_app_data(&args);
        assert_eq!(made.status,Ok(()));
        assert_eq!(data.tree.borrow().confirmations,homes);
        assert_eq!((made.ce_inode as u64,made.de_inode as u64),(inode(homes[0]),inode(homes[1])));
        for name in ["cache","code_cache"]{
            let path=format!("data/dev.fixture/{name}");
            let noted=data.tree.borrow().noted.iter().find(|((_,n),_)|*n==name).map(|(k,v)|(k.0.clone(),*v));
            assert_eq!(noted,Some((homes[0].into(),inode(&path))),"{step}");
        }
        for home in homes{for name in ["","/cache","/code_cache"]{
            assert_eq!(label(&format!("{home}{name}")),*app.contexts.0.borrow(),"{step}");
        }}
        assert_eq!(data.tree.borrow().writes.is_empty(),matches!(step,"same"|"replaced"),"{step}");
        // relabel_tree walks the contents by name. Any other opening is one per cache.
        if step!="label"&&step!="new"{
            let t=data.tree.borrow();
            for name in ["cache","code_cache"]{
                let path=format!("data/dev.fixture/{name}");
                paid.push((step,path.clone(),count(&t.opens,&path)));
            }
        }
        if step=="same"{
            for home in homes{paid.push((step,home.into(),count(&data.tree.borrow().reads,home)));}
        }
    }
    assert!(paid.iter().all(|p|p.2==1),"{paid:?}");
    // Rename after preparation. The open descriptor still identifies the old cache.
    for name in ["cache","code_cache"]{
        let path=format!("data/dev.fixture/{name}");
        data.tree.borrow_mut().replace_on_stat=Some(path.clone());
        let previous=inode(&path);
        let changed=app.create_app_data(&args);
        assert_ne!(inode(&path),previous);
        assert!(changed.status.is_err(),"accepted a detached {name}");
        assert_eq!(changed.ce_inode,-1);
        assert_eq!(app.create_app_data(&args).status,Ok(()));
    }
    // A writer changes the home after the owner check and before cache repair completes.
    for home in homes {
        let before=data.tree.borrow().nodes[home].0.clone();
        for field in 0..4 {
            let mut changed=before.clone();
            match field {
                0=>changed.label="another_domain".into(),
                1=>changed.uid+=1,
                2=>changed.gid+=1,
                _=>changed.mode^=1,
            }
            data.tree.borrow_mut().change_home=Some((home.into(),changed.clone()));
            let result=app.create_app_data(&args);
            assert!(data.tree.borrow().change_home.is_none());
            assert!(result.status.is_err(),"accepted changed home {home} field {field}");
            assert_eq!(data.tree.borrow().nodes[home].0,changed);
            data.tree.borrow_mut().nodes.get_mut(home).unwrap().0=before.clone();
            assert_eq!(app.create_app_data(&args).status,Ok(()));
        }
        data.tree.borrow_mut().nodes.retain(|path,_|!path.starts_with(home));
        let mut foreign=before.clone();
        foreign.uid+=1;
        data.tree.borrow_mut().change_home=Some((home.into(),foreign.clone()));
        let result=app.create_app_data(&args);
        assert!(data.tree.borrow().change_home.is_none());
        assert!(result.status.is_err(),"accepted new home with foreign owner {home}");
        assert_eq!(data.tree.borrow().nodes[home].0,foreign);
        data.tree.borrow_mut().nodes.get_mut(home).unwrap().0=before;
    }
}
""")


if __name__ == "__main__":
    unittest.main()
