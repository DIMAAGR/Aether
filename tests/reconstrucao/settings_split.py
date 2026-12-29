"""Private Settings controller fixture. No AppKit, external CLI or real profile."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import pilot
from .settings_profile import SRC, part


def run(case):
    root = SRC / "window"
    ui = ((root / "mod.rs") if root.is_dir() else SRC / "window.rs").read_text()
    actions = (root / "management.rs").read_text() if root.is_dir() else ui
    model = SRC / "model/mod.rs" if (SRC / "model").is_dir() else SRC / "model.rs"
    profile = part(ui.split("enum Target {", 1)[1], "    Profile(", "    Choice {")
    draw = part(actions, "    fn profile_card(", "\n    }") + "\n    }"
    click = part(actions, "            Some(Target::Profile(", "            Some(Target::Launch(")
    answer = part(ui, "            Answer::Profile(request, result) =>", "            Answer::Refused")
    count = FRESH_COUNTER.replace("FRESH.fetch_add(1, Relaxed);",
                                  "if layout.size()>=4093 { FRESH.fetch_add(1, Relaxed); }")
    pilot(count + f'#[path="{model}"] mod model;\n' + r"""
use model::{ProfileAction,ProfilePanel,ProfileRequest,ProfileState,Page,History};
use std::{cell::{Cell,RefCell},rc::Rc,sync::mpsc};
enum Target {
""" + profile + r"""
}
enum Job {Profile(ProfileRequest)}
enum Answer {Profile(ProfileRequest,Result<ProfileState,()>)}
struct App {package:String}
impl App {fn name(&self)->&str{"Example"}}
type NSView=();
struct Retained<T>(T);
fn row(_:Option<()>,_:&str,_:&[String],_:Option<&()>,_:()){}
fn card(_:&[()],_:())->Retained<NSView>{Retained(())}
struct Controller {
    history:RefCell<History>,
    profile:RefCell<ProfilePanel>,
    targets:RefCell<Vec<Target>>,
    jobs:mpsc::Sender<Job>,
    redraws:Cell<u32>,
}
impl Controller {
    fn ivars(&self)->&Self {self}
    fn mtm(&self){}
    fn button(&self,_:&str,_:&str,target:Option<Target>){
        self.targets.borrow_mut().extend(target);
    }
    fn show(&self) {
        self.targets.borrow_mut().clear();
        self.redraws.set(self.redraws.get()+1);
    }
""" + draw + r"""
    fn click(&self,index:usize) {
        let targets=self.targets.borrow();
        match targets.get(index) {
""" + click + r"""
            _=>{}
        }
    }
    fn answer(&self,answer:Answer){
        match answer {
""" + answer + r"""
        }
    }
}
fn main(){
    use ProfileAction::*;
    let (jobs,rx)=mpsc::channel();
    let app=App{package:"x".repeat(4093)};
    let c=Controller{
        history:RefCell::new(History::new(Page::App(app.package.clone()))),
        profile:Default::default(),targets:Default::default(),jobs,redraws:Cell::new(0)
    };
    let _=c.profile_card(&app);
    assert_eq!(c.targets.borrow().len(),1);
    assert!(rx.try_recv().is_err());
""" + case + "\n}")


class SettingsSplit(unittest.TestCase):
    def test_targets(self):
        run(r"""
        c.click(0);
        let Job::Profile(status)=rx.try_recv().unwrap();
        FRESH.store(0,Relaxed);
        let _=c.profile_card(&app);
        assert_eq!(FRESH.load(Relaxed),0);
        assert!(c.targets.borrow().is_empty());
        c.answer(Answer::Profile(status,Ok(ProfileState::Off)));
        FRESH.store(0,Relaxed);
        let _=c.profile_card(&app);
        let copies=FRESH.load(Relaxed);
        assert_eq!(c.targets.borrow().len(),3);
        assert_eq!(copies,1);
        assert!(rx.try_recv().is_err());
        c.click(2);
        let Job::Profile(request)=rx.try_recv().unwrap();
        assert_eq!((request.package,request.action),(app.package,Detailed));
        assert!(rx.try_recv().is_err());
        """)

    def test_send(self):
        run(r"""
        c.history.borrow_mut().visit(Page::App("other".into()));
        c.click(0);
        assert!(rx.try_recv().is_err());
        assert_eq!(c.redraws.get(),0);
        c.history.borrow_mut().go(false);
        drop(rx);
        c.click(0);
        assert_eq!(c.redraws.get(),1);
        assert!(c.profile.borrow().description().contains("unavailable"));
        assert!(!c.profile.borrow().permits(Detailed));
        assert!(c.profile.borrow().permits(Status));
        c.click(0);
        assert_eq!(c.redraws.get(),1);
        """)

    def test_late(self):
        run(r"""
        c.click(0);
        let Job::Profile(before)=rx.try_recv().unwrap();
        c.profile.borrow_mut().invalidate();
        let _=c.profile_card(&app);
        c.click(0);
        let Job::Profile(now)=rx.try_recv().unwrap();
        assert_eq!(c.redraws.get(),2);
        c.answer(Answer::Profile(before,Ok(ProfileState::Off)));
        assert_eq!(c.redraws.get(),2);
        assert!(!c.profile.borrow().permits(Status));
        c.answer(Answer::Profile(now,Err(())));
        assert_eq!(c.redraws.get(),3);
        assert!(c.profile.borrow().permits(Status));
        assert!(!c.profile.borrow().permits(Cancel));
        assert!(rx.try_recv().is_err());
        """)

    def test_routes(self):
        self.assertFalse((SRC / "model.rs").exists() or (SRC / "window.rs").exists())
        panel = (SRC / "model/profile.rs").read_text()
        self.assertIn("pub struct ProfilePanel", panel)
        self.assertNotIn("crate::cli", panel)
        root = SRC / "window"
        view = (root / "mod.rs").read_text()
        for fragment in ("define_class!(", "fn work(", "fn deliver(", "fn answered("):
            self.assertEqual(view.count(fragment), 1)
        for name, fn in [("launch", "launch"), ("display", "display_page"), ("management", "perform")]:
            child = (root / (name+".rs")).read_text()
            self.assertIn("mod "+name+";", view)
            self.assertIn("fn "+fn+"(", child)
            self.assertNotIn("define_class!(", child)
            self.assertNotIn("fn work(", child)
