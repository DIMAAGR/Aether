"""R249-SCL1. STOP and PEEK may consume the class after successful resolution."""
import re
import unittest

from .selecao import PACKAGE, pilot


class ServiceClass(unittest.TestCase):
    def test_consumed_name(self):
        text = (PACKAGE.parent / 'activity/authority/services/dispatch.rs').read_text()
        methods = text[text.index('    pub(in super::super) fn service_info('):]
        methods = methods.replace('pub(in super::super) ', '')
        branches = []
        for code in ('STOP_SERVICE', 'PEEK_SERVICE'):
            branch = text.split(code + ' => {', 1)[1]
            expression = re.search(r'let class = (.*?);', branch, re.S)[1]
            branches.append('fn ' + code.lower() + '''(&self,intent: Intent)->Result<Option<String>,Refusal>{
                let class = ''' + expression + '''; Ok(class) }''')
        pilot(r"""
use std::cell::Cell;
type Refusal = String;
fn unanswered(message:impl ToString)->String{message.to_string()}
#[derive(Default)]
struct Intent{component:Option<(String,String)>,package:Option<String>,bad:bool,empty:bool}
struct ServiceInfo{component:Component}
struct Component{item:Item}
struct Item{name:Option<String>}
struct Bind{package_name:String,info:()}
struct Start{bind:Bind,packages:Option<Packages>}
struct Packages{original:Cell<usize>,calls:Cell<usize>}
impl Packages{
 fn own_service(&self,_:&(),intent:&Intent)->Result<Option<ServiceInfo>,String>{
    self.calls.set(self.calls.get()+1);
    if intent.bad{return Err("malformed".into())}
    let name=(!intent.empty).then(||String::from("app.Local"));
    self.original.set(name.as_ref().map_or(0,|s|s.as_ptr() as usize));
    Ok(Some(ServiceInfo{component:Component{item:Item{name}}}))
 }
}
struct Authority{start:Start}
impl Authority{
""" + '\n'.join(branches) + methods + r"""
fn main(){
 let a=Authority{start:Start{bind:Bind{package_name:"app".into(),info:()},
    packages:Some(Packages{original:Cell::new(0),calls:Cell::new(0)})}};
 let p=a.start.packages.as_ref().unwrap();
 let mut copies=0;
 for call in [Authority::stop_service,Authority::peek_service]{
    let before=p.calls.get();
    for foreign in [Intent{component:Some(("other".into(),"x".into())),..Default::default()},
                    Intent{package:Some("other".into()),..Default::default()}]{
        assert!(call(&a,foreign).unwrap().is_none());
    }
    assert_eq!(p.calls.get(),before);
    assert_eq!(call(&a,Intent{bad:true,..Default::default()}).unwrap_err(),"malformed");
    assert!(call(&a,Intent{empty:true,..Default::default()}).unwrap().is_none());
    let name=call(&a,Intent::default()).unwrap().unwrap();
    assert_eq!(name,"app.Local");
    assert_eq!(p.calls.get(),before+3);
    copies+=usize::from(name.as_ptr() as usize!=p.original.get());
 }
 let (name,info)=a.service_info(&Intent::default()).unwrap().unwrap();
 assert_eq!(info.component.item.name.as_ref(),Some(&name));
 assert_eq!(copies,0,"copies in STOP and PEEK");
}
""")
