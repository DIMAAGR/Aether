"""AET-249. Host results follow the Activity that requested them."""
import unittest

from .account_choice import part
from .activity_owners import leaf, method
from .document_grants import CALLBACKS, pilot


STATE = r"""
#[derive(Default)]
struct Task{
    results:Vec<(u64,ActivityResult)>,
    finishing:Vec<u64>,deferred:Vec<Deferred>,leaving:Leaving,
}
enum Deferred{Finish(u64,i32)}
#[derive(Default,PartialEq)]
enum Leaving{#[default] No,Closing}
enum Visit{Stopped,Returning(())}
#[derive(Default)]
enum Handoff{#[default] Initial,Visiting{parent:u64,phase:Visit},Requested{finishing:bool}}
impl Handoff{fn node(&self)->u64{1}}
struct Drain{deadline:Option<u64>}
"""


def mounted(case):
    picker = leaf("documents", "picker")
    choices = leaf("grants", "choices")
    task = leaf("handoff", "task")
    owner = CALLBACKS.replace("struct Task{results:Vec<(u64,ActivityResult)>}",
                              STATE.removeprefix("\n#[derive(Default)]\n"))
    owner = owner.replace("Resumed, Pausing", "Resumed, Pausing, Destroying, Destroyed, Lost")
    owner = owner.replace("struct Owner{", """struct Owner{
        handoff:Handoff,ancestors:Vec<(u64,())>,drain:Option<Drain>,""")
    owner = owner.replace("let [Item::Result", """
        if let [Item::NoResults{token:Token::Node(1)}]=items {
            self.sent.push(-1);return Ok(());
        }
        let [Item::Result""")
    owner = owner.replace("fn lives(&self,t:Token)->bool{matches!(t,Token::Node(1|2))}",
                          "\n".join(method(task, name) for name in
                                    ("lives", "leaves", "covered", "top_leaves")))
    assert "fn top_leaves(" in owner
    pilot(owner
          + part(picker, "    pub(super) fn document_chosen(", "    fn hand_over(")
          + part(picker, "    pub(super) fn deliver(", "\n}\n")
          + part(choices, "    pub(super) fn settings_left(", "    /// Read the record again")
          + r"""
}
fn scenario(k:u8)->(Owner,Token){
    let mut a=Owner::default();
    let mut t=Token::Node(1);
    match k {
        0=>t=Token::Node(3),
        1=>{t=Token::Node(2);a.ancestors.push((2,()));a.task.finishing.push(2);}
        2=>a.task.deferred.push(Deferred::Finish(1,0)),
        3=>a.task.leaving=Leaving::Closing,
        4=>a.handoff=Handoff::Visiting{parent:2,phase:Visit::Returning(())},
        5=>a.handoff=Handoff::Requested{finishing:true},
        6=>a.state=State::Destroying,
        7=>a.state=State::Destroyed,
        8=>a.state=State::Lost,
        9=>a.drain=Some(Drain{deadline:Some(5)}),
        10=>{t=Token::Node(2);a.ancestors.push((2,()));a.task.deferred.push(Deferred::Finish(2,0));}
        _=>unreachable!()
    }
    (a,t)
}
""" + case)


class DocumentOwner(unittest.TestCase):
    def test_retired(self):
        mounted(r"""
fn main(){
    for k in 0..=10{
        let (mut a,t)=scenario(k);
        a.documents.asking=Some((t,4,Asked::Create));
        a.document_chosen(Some("synthetic".into())).unwrap();
        assert_eq!(a.handed,0,"hand_over called for stale owner {k}");
        assert!(a.sent.is_empty() && a.task.results.is_empty());
        assert!(a.documents.asking.is_none());
        assert_eq!(a.document_chosen(None).unwrap_err().kind(),io::ErrorKind::InvalidData);
    }
}
""")

    def test_settings(self):
        mounted(r"""
fn main(){
    for k in 0..=10{
        for wanted in [Some(5),None]{
            let (mut a,t)=scenario(k);
            a.away=Some((t,wanted));
            a.settings_left().unwrap();
            assert_eq!((a.refreshes,a.source),(1,1));
            assert!(a.sent.is_empty() && a.task.results.is_empty(),"stale settings result {k}");
            assert!(a.away.is_none());
            assert_eq!(a.settings_left().unwrap_err().kind(),io::ErrorKind::InvalidData);
            assert_eq!((a.refreshes,a.source),(1,1));
        }
    }
}
""")

    def test_live(self):
        mounted(r"""
fn main(){
    for k in 0..=4 {
        let mut a=Owner::default();
        a.drain=Some(Drain{deadline:None});
        let mut id=1;
        match k{
            0=>{},
            1=>{id=2;a.handoff=Handoff::Visiting{parent:2,phase:Visit::Stopped};}
            2=>{id=3;a.ancestors.push((3,()));}
            3=>a.state=State::Pausing,
            4=>{id=2;a.handoff=Handoff::Visiting{parent:2,phase:Visit::Returning(())};}
            _=>unreachable!()
        }
        let t=Token::Node(id);
        for (request,path) in [(4,Some("synthetic".into())),(5,None)]{
            a.documents.asking=Some((t,request,Asked::Create));
            a.document_chosen(path).unwrap();
        }
        a.away=Some((t,Some(6)));
        a.settings_left().unwrap();
        assert_eq!((a.handed,a.refreshes,a.source),(1,1,1));
        a.away=Some((t,None));
        a.settings_left().unwrap();
        assert_eq!((a.refreshes,a.source),(2,2));
        if k==0{
            assert_eq!(a.sent,[4,5,6,-1]);assert!(a.task.results.is_empty());
        }else{
            assert!(a.sent.is_empty());
            let saved:Vec<_>=a.task.results.iter()
              .map(|(n,r)|(*n,r.request,r.code,r.data.is_some())).collect();
            assert_eq!(saved,[(id,4,RESULT_OK,true),(id,5,0,false),(id,6,0,false)]);
        }
    }
}
""")
