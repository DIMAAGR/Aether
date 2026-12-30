"""R249-PKG. Exercise the transport branch with counted permission reads."""
import re
import unittest

from .account_choice import part
from .activity_owners import method
from .selecao import PACKAGE, ROOT, pilot

ANDROID = "src/subsystems/android/"
FIELD = re.compile(r"\bself\.(requested|can_install_packages|store)\b")
READERS = {"GET_PACKAGE_INFO", "GET_APPLICATION_INFO", "GET_INSTALLED_PACKAGES",
           "GET_INSTALLED_APPLICATIONS", "CAN_REQUEST_PACKAGE_INSTALLS"}

MODEL = r"""
use std::{cell::{Cell,RefCell},io,rc::Rc};
const ALL_FILES:&str="all";
const PACKAGE_NODE:u64=7;
#[derive(Clone,Copy,PartialEq)]enum Decision{Allow,Deny}
#[derive(Clone,Copy)]struct Record{install:Decision,store:Decision,camera:Decision}
impl Record{fn get(&self,_:&str)->Option<Decision>{None}}
#[derive(Default)]struct Permissions{install:Option<bool>,store:bool,camera:bool,written:Cell<usize>}
impl Permissions{
    fn apply(&mut self,_:u32,c:&Record)->io::Result<()>{
        self.install=self.install.map(|_|c.install==Decision::Allow);
        self.store=c.store==Decision::Allow;
        self.camera|=c.camera==Decision::Allow;
        Ok(())
    }
    fn install_packages(&self,_:u32)->Option<bool>{self.install}
    fn store(&self,_:u32)->bool{self.store}
    fn may_open_all_files(&self,_:u32)->bool{false}
    fn refresh_requested(&self,_:u32,held:&mut Vec<(String,i32)>){
        self.written.set(self.written.get()+1);
        *held=vec![("camera".into(),if self.camera{3}else{1})];
    }
}
struct Store{load:Box<dyn Fn()->io::Result<Record>>}
struct UserChoices{store:Option<Store>}
#[derive(Default)]struct Packages{can_install_packages:bool,store:bool,requested:Vec<(String,i32)>}
type Seen=(bool,bool,i32);
impl Packages{fn answer(&mut self,_:&Call)->Seen{
    (self.can_install_packages,self.store,self.requested.first().map_or(0,|r|r.1))
}}
struct Start{permissions:Permissions,uid:u32,user_choices:UserChoices,packages:Option<Packages>}
struct Owner{start:Start,display:Option<()>}
struct Call{node:u64,code:u32}
"""

CASES = r"""
fn owner(declared:bool,stored:bool)->(Owner,Rc<Cell<usize>>,Rc<RefCell<Record>>){
    let loads=Rc::new(Cell::new(0));
    let record=Rc::new(RefCell::new(Record{install:Decision::Deny,store:Decision::Deny,camera:Decision::Deny}));
    let (count,read)=(loads.clone(),record.clone());
    let store=stored.then(||Store{load:Box::new(move||{count.set(count.get()+1);Ok(*read.borrow())})});
    let permissions=Permissions{install:declared.then_some(false),..Default::default()};
    (Owner{start:Start{permissions,uid:10009,user_choices:UserChoices{store},packages:Some(Packages::default())},
        display:None},loads,record)
}
fn main(){
    let mut paid=Vec::new();
    for (name,code,reads) in CODES{
        let (mut app,loads,record)=owner(true,true);
        let ask=|app:&mut Owner|app.route(&Call{node:PACKAGE_NODE,code}).unwrap();
        ask(&mut app);
        let first=(loads.get(),app.start.permissions.written.get());
        if reads{
            assert_eq!(first,(1,1),"{name}");
            *record.borrow_mut()=Record{install:Decision::Allow,store:Decision::Allow,camera:Decision::Allow};
            assert_eq!(ask(&mut app),(true,true,3),"{name}");
            // The same call that follows the revocation already denies it.
            *record.borrow_mut()=Record{install:Decision::Deny,store:Decision::Deny,camera:Decision::Deny};
            let (install,store,_)=ask(&mut app);
            assert_eq!((install,store),(false,false),"{name}");
            assert_eq!(loads.get(),3);
        }else if first!=(0,0){paid.push((name,first));}
        // No declaration, no store or another node: nothing is read.
        for (declared,stored) in [(false,true),(true,false)]{
            let (mut app,loads,_)=owner(declared,stored);
            ask(&mut app);
            assert_eq!(loads.get(),0,"{name}");
        }
        let (mut app,loads,_)=owner(true,true);
        assert!(app.route(&Call{node:9,code}).is_none());
        assert_eq!(loads.get(),0);
    }
    // A call that answers from the manifest leaves the next one its reading.
    let (mut app,loads,record)=owner(true,true);
    record.borrow_mut().install=Decision::Allow;
    for (_,code,_) in CODES.iter().filter(|c|!c.2){app.route(&Call{node:PACKAGE_NODE,code:*code});}
    assert_eq!(loads.get(),0);
    let code=CODES.iter().find(|c|c.0=="CAN_REQUEST_PACKAGE_INSTALLS").unwrap().1;
    assert!(app.route(&Call{node:PACKAGE_NODE,code}).unwrap().0);
    assert_eq!(loads.get(),1);
    assert!(paid.is_empty(),"reads the record for nothing: {paid:?}");
}
"""


class PackageChoices(unittest.TestCase):
    def test_reads_by_code(self):
        front = (ROOT / ANDROID / "package/authority/mod.rs").read_text()
        transport = (ROOT / ANDROID / "activity/authority/transport.rs").read_text()
        choices = (ROOT / ANDROID / "activity/authority/grants/choices.rs").read_text()
        declarations = front.split("const PING:", 1)[0]
        codes = dict(re.findall(r"^(?:pub\S* )?const (\w+): u32 = (\d+);", declarations, re.M))
        self.assertTrue(READERS <= codes.keys())
        self.assertTrue({"IS_PACKAGE_AVAILABLE", "GET_ACTIVITY_INFO", "GET_SERVICE_INFO",
                         "HAS_SYSTEM_FEATURE", "RESOLVE_SERVICE", "QUERY_INTENT_ACTIVITIES",
                         "GET_COMPONENT_ENABLED_SETTING"} <= codes.keys())
        helper = re.search(r"^pub\(crate\) const CHOICE_READERS:.*?^\];", front, re.M | re.S)
        self.assertIsNotNone(helper)
        table = ",".join(f'("{n}",{codes[n]},{str(n in READERS).lower()})' for n in codes)
        route = part(transport, "                    if self.start.packages.is_some()",
                     "                    (DISPLAY_NODE, _, Some(display))")
        methods = "\n".join(method(choices, n) for n in
                            ("refresh_choices", "revocable", "install_packages_allowed"))
        pilot("mod android{pub mod package{pub mod authority{\n"
              + "".join(f"const {n}:u32={codes[n]};\n" for n in codes)
              + helper[0] + "\n}}}\n" + MODEL
              + f"const CODES:[(&str,u32,bool);{len(codes)}]=[{table}];\n"
              + "impl Owner{\nfn open_all_files(&mut self){unreachable!()}\n" + methods
              + "\nfn route(&mut self,call:&Call)->Option<Seen>{let local=Call{..*call};\nSome({\n"
              + "if call.node==PACKAGE_NODE{\n"
              + route.replace("return packages.answer(&local);", "packages.answer(&local)")
              + "\n_=>return None}})}\n}\n" + CASES)

    def test_only_these_readers(self):
        """The three fields reach an answer from these methods alone."""
        found = set()
        folder = PACKAGE / "authority"
        for path in sorted(folder.rglob("*.rs")):
            name = ""
            for line in path.read_text().split("\n#[cfg(test)]\nmod tests")[0].splitlines():
                if match := re.search(r"^\s*(?:pub(?:\([^)]*\))? )?fn (\w+)", line):
                    name = match[1]
                found.update((path.stem, name, field) for field in FIELD.findall(line))
        self.assertEqual(found, {
            ("projection", "named", "requested"), ("projection", "named", "can_install_packages"),
            ("projection", "info", "store"), ("projection", "info", "requested"),
            ("listing", "installed_list", "store"), ("listing", "installed_list", "requested")})
