"""AET-241. Count list copies and category classification in the active Settings sources."""
import unittest

from .selecao import pilot
from .settings_profile import SRC, part


def method(text, name):
    return part(text, "    fn " + name + "(", "\n    }") + "\n    }\n"


def fixture(model):
    model = model.replace("mod profile;", f'#[path="{SRC / "model/profile.rs"}"] mod profile;')
    return "mod model {\n" + model.split("#[cfg(test)]")[0] + "\n}\nuse model::*;\n"


class SettingsCost(unittest.TestCase):
    def test_account_targets(self):
        model = (SRC / "model/mod.rs").read_text()
        model = model.replace("#[derive(Clone, Debug, PartialEq, Eq)]\npub struct Account {",
                              "#[derive(Debug, PartialEq, Eq)]\npub struct Account {")
        window = (SRC / "window/mod.rs").read_text()
        cli = (SRC / "cli.rs").read_text()
        revoke = part(cli, "    pub fn revoke_account(", "\n    }") + "\n    }\n"
        targets = part(window, "    RemoveAccount(", "    ZoomControl,")
        page = method(window, "accounts_page")
        queued = part((SRC / "window/management.rs").read_text(), "Job::RevokeAccount {", "\n                    },")
        job = part(window, "    RevokeAccount {", "\n    SetZoom(")
        ownership = ""
        if "Arc<AccountIdentity>" in targets:
            ownership = r"""
    let Target::RemoveAccount(first)=&targets[0] else{panic!()};
    let Target::RemoveAccount(last)=&targets[67] else{panic!()};
    let Target::RevokeAccount{account,package}=&targets[64] else{panic!()};
    assert!(Arc::ptr_eq(first,account));
    assert!(!Arc::ptr_eq(first,last));
    let pending = """ + queued + r"""};
    drop(targets);
    let Job::RevokeAccount{account,package}=pending;
    Cli.revoke_account(&account,&package).unwrap();
    assert_eq!(Arc::strong_count(&account),1);
"""
        pilot(fixture(model) + r'''
use std::{cell::{Cell,RefCell},sync::Arc};
thread_local! {static COPIES:Cell<usize>=Cell::default();}
impl Clone for Account {
    fn clone(&self)->Self{
        COPIES.set(COPIES.get()+self.allowed.len());
        Account{account_type:self.account_type.clone(),name:self.name.clone(),
                owner:self.owner.clone(),allowed:self.allowed.clone()}
    }
}
struct Cli;
impl Cli {
    fn run(&self,args:[&str;5])->Result<(),String>{
        assert_eq!(args,["accounts","revoke","kind.a","same","app.63"]);
        Ok(())
    }
''' + revoke + r'''
}
enum Target {
''' + targets + r'''
}
enum Job {
''' + job + r'''
}
struct NSView;
type Retained<T>=T;
fn row(_:Option<&NSView>,_:&str,_:&[String],_:Option<&NSView>,_:())->NSView{NSView}
fn picture(_:Option<&[u8]>,_:f64,_:())->NSView{NSView}
fn card(_:&[NSView],_:())->NSView{NSView}
struct Ui(RefCell<Vec<Target>>);
impl Ui {
    fn mtm(&self){}
    fn header(&self,_:&Look,_:&str)->Vec<(NSView,f64)>{Vec::new()}
    fn button(&self,_:&str,_:&str,t:Option<Target>)->NSView{
        self.0.borrow_mut().push(t.unwrap()); NSView
    }
    fn text(&self,_:&str,_:f64)->NSView{NSView}
''' + page + r'''
}
fn account(kind:&str,count:usize)->Account{
    Account{account_type:kind.into(),name:"same".into(),owner:"owner".into(),
            allowed:(0..count).map(|i|format!("app.{i}")).collect()}
}
fn main(){
    let known=App{package:"app.1".into(),label:Some("Name".into()),version:None,
        target_sdk:None,apk_size:None,icon:None,notices_blocked:false,
        permissions:Err(String::new()),installation:None};
    let ui=Ui(RefCell::default());
    for (kind,n) in [("kind.a",64),("kind.b",1),("kind.a",0)]{
        ui.accounts_page(&Ok(vec![account(kind,n)]),std::slice::from_ref(&known));
    }
    let targets=ui.0.into_inner();
    assert_eq!(targets.len(),68);
    for (index,kind) in [(0,"kind.a"),(65,"kind.b"),(67,"kind.a")]{
        let Target::RemoveAccount(id)=&targets[index] else{panic!()};
        assert_eq!((&*id.account_type,&*id.name),(kind,"same"));
    }
    for i in 0..64 {
        let Target::RevokeAccount{account,package}=&targets[i+1] else{panic!()};
        assert_eq!(account.account_type,"kind.a");
        assert_eq!(package,&format!("app.{i}"));
        if i==63 {Cli.revoke_account(account,package).unwrap()}
    }
    let Target::RevokeAccount{account,..}=&targets[66] else{panic!()};
    assert_eq!(account.account_type,"kind.b");
''' + ownership + r'''
    assert_eq!(COPIES.get(),0,"allowed entries copied while building targets");
}
''')
        self.assertIn("account: Arc<AccountIdentity>", part(window, "enum Job {", "enum Answer {"))

    def test_permission_totals(self):
        model = (SRC / "model/mod.rs").read_text()
        start = "pub fn of(permission: &str) -> Self {"
        self.assertEqual(model.count(start), 1)
        model = model.replace(start, start + " crate::N.set(crate::N.get()+1);")
        page = method((SRC / "window/mod.rs").read_text(), "privacy_page")
        pilot(fixture(model) + r'''
use std::cell::{Cell,RefCell};
thread_local! {static N:Cell<usize>=Cell::default();}
struct NSView;
type Retained<T>=T;
fn row(_:Option<&NSView>,_:&str,_:&[String],_:Option<&NSView>,_:())->NSView{NSView}
fn tile(_:&Look,_:f64,_:())->NSView{NSView}
fn chevron(_:&str,_:())->NSView{NSView}
fn card(_:&[NSView],_:())->NSView{NSView}
struct Ui(RefCell<Vec<(Category,String)>>);
impl Ui {
    fn mtm(&self){}
    fn header(&self,_:&Look,_:&str)->Vec<(NSView,f64)>{Vec::new()}
    fn effect(&self)->(NSView,f64){(NSView,0.)}
    fn unreadable(&self,_:&[App])->Option<(NSView,f64)>{None}
    fn open(&self,_:NSView,title:&str,page:Page)->NSView{
        let Page::Category(c)=page else{panic!()};
        self.0.borrow_mut().push((c,title.to_owned())); NSView
    }
''' + page + r'''
}
fn app(names:&[&str])->App{
    App{package:"test".into(),label:None,version:None,target_sdk:None,apk_size:None,
        icon:None,notices_blocked:false,installation:None,
        permissions:Ok(names.iter().enumerate().map(|(i,s)|
            (format!("android.permission.{s}"),[None,Some(Decision::Allow),Some(Decision::Deny)][i%3])).collect())}
}
fn main(){
    let mut bad=app(&[]);bad.permissions=Err("unknown".into());
    let apps=vec![bad,app(&[]),
        app(&["ACCESS_BACKGROUND_LOCATION"]),
        app(&["ACCESS_FINE_LOCATION","ACCESS_COARSE_LOCATION","ACCESS_BACKGROUND_LOCATION",
              "CAMERA","MANAGE_EXTERNAL_STORAGE","REQUEST_INSTALL_PACKAGES"]),
        app(&["POST_NOTIFICATIONS","CAMERA","NOT_RECOGNIZED","SECOND_UNKNOWN"])];
    let mut checks=0;
    for n in 0..=apps.len(){
        let slice=&apps[..n];
        let expected:Vec<_>=Category::ALL.into_iter().filter_map(|c|{
            let count=slice.iter().filter(|a|a.choice(c).is_some()).count();
            let v=match count {0 if c==Category::Other=>return None,0=>"None".into(),
                               1=>"1 app".into(),_=>format!("{count} apps")};
            Some((c,format!("{}, {v}",c.look().title)))
        }).collect();
        N.set(0);
        let ui=Ui(RefCell::default());
        ui.privacy_page(slice);
        assert_eq!(ui.0.into_inner(),expected);
        checks+=N.get();
    }
    let expected:usize=(0..=apps.len()).map(|n|apps[..n].iter().filter_map(|a|
        a.permissions.as_ref().ok()).map(|p|p.len()).sum::<usize>()).sum();
    assert_eq!(checks,expected,"classify each permission once");
}
''')
