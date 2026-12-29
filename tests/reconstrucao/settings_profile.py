"""AET-245. Exercise the Settings contract without invoking Aether or AppKit."""
import unittest

from .selecao import ROOT, pilot

SRC = ROOT / "interfaces/settings/src"


def part(text, start, end):
    pos = text.index(start)
    return text[pos:text.index(end, pos)]


def model():
    return f'#[path="{SRC / "model/mod.rs"}"] mod model;\nuse model::*;\n'


def client():
    source = (SRC / "cli.rs").read_text()
    return model() + r"""
use std::cell::RefCell;
#[derive(Default)]
struct Cli {
    calls:RefCell<Vec<Vec<String>>>,
    reply:Option<&'static str>,
}
impl Cli {
    fn run<'a>(&self,args:impl IntoIterator<Item=&'a str>)->Result<String,String>{
        self.calls.borrow_mut().push(args.into_iter().map(str::to_owned).collect());
        self.reply.map(str::to_owned).ok_or_else(||"private error".into())
    }
""" + part(source, "    pub fn profile_next(", "\n    }") + "\n    }\n}\n"


class SettingsProfile(unittest.TestCase):
    def test_arguments(self):
        self.assertTrue("pub fn profile_next(" in (SRC / "cli.rs").read_text())
        pilot(client() + r'''
fn main(){
    use ProfileAction::*;
    for (action,verb,deep) in [(Status,"status",false),(Aggregate,"arm",false),
                                (Detailed,"arm",true),(Cancel,"cancel",false)] {
        let cli=Cli::default();
        assert!(cli.profile_next("test.sample",action).is_err());
        let mut args=vec!["profile-next",verb,"test.sample"];
        if deep { args.push("--deep"); }
        assert_eq!(*cli.calls.borrow(),[args]);
    }
}''')

    def test_fixed_replies(self):
        self.assertTrue("pub fn profile_next(" in (SRC / "cli.rs").read_text())
        pilot(client() + r'''
fn main(){
    use ProfileAction::*;
    let off=Some("{\"state\":\"off\"}\n");
    let aggregate=Some("{\"state\":\"aggregate\"}\n");
    let detailed=Some("{\"state\":\"detailed\"}\n");
    for action in [Status,Aggregate,Detailed,Cancel] {
        for reply in [off,aggregate,detailed,None,Some(""),Some("{}\n"),
            Some("{\"state\":\"off\"}"),Some("{\"state\":\"unknown\"}\n"),
            Some("{\"state\":\"off\",\"state\":\"off\"}\n"),
            Some("{\"state\":\"off\"}\n{\"state\":\"off\"}\n"),
            Some("{\"state\":\"off\",\"id\":1}\n")] {
            let expected=if reply==off && matches!(action,Status|Cancel){Ok(ProfileState::Off)}
                else if reply==aggregate && matches!(action,Status|Aggregate){Ok(ProfileState::Aggregate)}
                else if reply==detailed && matches!(action,Status|Detailed){Ok(ProfileState::Detailed)}
                else {Err(())};
            let cli=Cli{reply,..Cli::default()};
            assert_eq!(cli.profile_next("test.sample",action),expected);
            assert_eq!(cli.calls.borrow().len(),1);
        }
    }
}''')

    def test_scope(self):
        self.assertTrue("struct ProfilePanel" in (SRC / "model/profile.rs").read_text())
        pilot(model() + r'''
fn main(){
    use ProfileAction::*;
    let mut p=ProfilePanel::default();
    assert!(p.begin("a",Aggregate).is_none());
    let a=p.begin("a",Status).unwrap();
    assert!(p.begin("a",Status).is_none());
    let mut wrong=a.clone();wrong.package="b".into();
    assert!(!p.finish(&wrong,Ok(ProfileState::Off)));
    wrong=a.clone();wrong.action=Detailed;
    assert!(!p.finish(&wrong,Ok(ProfileState::Detailed)));
    p.invalidate();
    let b=p.begin("b",Status).unwrap();
    p.invalidate();
    let current=p.begin("a",Status).unwrap();
    for old in [a,b]{assert!(!p.finish(&old,Ok(ProfileState::Detailed)))}
    assert!(p.finish(&current,Ok(ProfileState::Off)));
    assert!(!p.finish(&current,Err(())));
    let arm=p.begin("a",Detailed).unwrap();
    assert!(p.begin("a",Aggregate).is_none());
    p.invalidate();
    assert!(!p.finish(&arm,Ok(ProfileState::Detailed)));
    assert!(!p.permits(Cancel));
    let refresh=p.begin("a",Status).unwrap();
    assert!(p.finish(&refresh,Err(())));
    assert!(p.description().contains("unavailable"));
    assert!(!p.description().contains("Off"));
    assert!(p.permits(Status));assert!(!p.permits(Aggregate));assert!(!p.permits(Cancel));
}''')

    def test_on_demand(self):
        ui = (SRC / "window/mod.rs").read_text()
        manage = (SRC / "window/management.rs").read_text()
        self.assertTrue("Job::Profile(request) =>" in ui)
        worker = part(ui, "fn work(", "\nfn deliver(")
        branch = part(worker, "Job::Profile(request) =>", "\n            }")
        self.assertNotIn("profile_next", part((SRC / "cli.rs").read_text(), "pub fn load(", "\n    }"))
        self.assertIn("self.profile_card(app)", part(manage, "fn app_page(", "\n    }"))
        self.assertIn("profile.borrow_mut().invalidate()", part(ui, "fn show(", "fn page("))
        self.assertIn("profile.borrow_mut().invalidate()", part(ui, "Answer::Loaded(result) =>", "Answer::Refused"))
        self.assertNotIn("profile_next(", part(manage, "fn profile_card(", "fn app_page("))
        pilot(client() + r'''
enum Job{Profile(ProfileRequest),Load}
enum Answer{Profile(ProfileRequest,Result<ProfileState,()>)}
fn deliver(answer:Answer){
    let Answer::Profile(request,state)=answer;
    assert_eq!(request.package,"a");assert_eq!(state,Ok(ProfileState::Aggregate));
}
fn main(){
    use ProfileAction::*;
    let mut p=ProfilePanel::default();
    let status=p.begin("a",Status).unwrap();
    assert!(p.finish(&status,Ok(ProfileState::Off)));
    assert!(!p.permits(Cancel));assert!(p.permits(Aggregate));assert!(p.permits(Detailed));
    let action=p.begin("a",Aggregate).unwrap();
    let cli=Cli{reply:Some("{\"state\":\"aggregate\"}\n"),..Cli::default()};
    for job in [Job::Profile(action.clone())] {
        match job {
''' + branch + r'''
            }
            Job::Load => {}
        }
        panic!("must not reload the catalog")
    }
    assert_eq!(cli.calls.borrow().len(),1);
    assert!(p.finish(&action,Ok(ProfileState::Aggregate)));
    assert!(p.permits(Cancel));assert!(!p.permits(Aggregate));assert!(p.permits(Detailed));
}''')
