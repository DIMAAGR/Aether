"""AET-165. Extract the Studio map and the Admin classification it consumes."""
import unittest

from .selecao import ROOT, function, pilot

PAGE = ROOT / "interfaces/studio/src/pages/services.rs"
ADMIN = ROOT / "interfaces/admin/src/services.rs"


def types():
    text = ADMIN.read_text()
    start = text.rindex("#[derive", 0, text.index("pub struct Client"))
    code = text[start:text.index("    pub fn read(session:", start)] + "}\n"
    method = "pub fn usage(&self) -> Use {"
    assert code.count(method) == 1
    return r"""
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static VISITS: AtomicUsize = AtomicUsize::new(0);
""" + code.replace(method, method + " VISITS.fetch_add(1, Relaxed);") + r"""
fn service(name:&str, offer:Option<(i32,u64)>) -> Service {
    Service {name:name.into(), offer, lookups:vec![], clients:vec![]}
}
fn client(role:&str, first:u64) -> Client {
    Client {pid:37,role:role.into(),first,codes:vec![5,6]}
}
"""


class Titular(unittest.TestCase):
    def test_first_offer_pid(self):
        page = PAGE.read_text()
        if "fn owner(" in page:
            implementation = function(page, "owner") + r"""
fn display(x:&Service, all:&Services, s:&Session)->String {
    x.offer.map_or("nobody".into(), |o| owner(o.0, all, s))
}
"""
        else:
            implementation = function(page, "first_offer_pid") + r"""
fn display(x:&Service, _: &Services, _: &Session)->String { first_offer_pid(x) }
"""
        pilot(types() + r"""
const APP:&str="activity-probe";
struct Worker {pid:i32,name:String,start:u64}
struct Session {workers:Vec<Worker>}
""" + implementation + r"""
fn main() {
    let mut all=Services::default();
    let mut unrelated=service("foreign",None);
    unrelated.clients.push(client("quickcore_activity",10));
    all.items.push(unrelated);
    let offered=service("window",Some((37,1)));
    let mut session=Session{workers:vec![
        Worker{pid:37,name:"old".into(),start:1},
        Worker{pid:37,name:"other".into(),start:2},
    ]};
    assert_eq!(display(&offered,&all,&session),"37");
    session.workers.clear();
    assert_eq!(display(&offered,&all,&session),"37");
    assert_eq!(display(&service("power",None),&all,&session),"not recorded");
    assert_eq!(display(&service("app",Some((71,20))),&all,&session),"71");
}
""")

    def test_projection_cost(self):
        page = PAGE.read_text()
        if "struct ServiceRow" in page:
            projection = page[page.index("fn first_offer_pid"):page.index("impl Studio {")]
            body = """
    let map=project(all,only,needle);
    (map.counts,map.published,map.rows.iter().map(|x|
        (x.index,x.usage,x.first,x.codes)).collect())
"""
        else:
            projection = ""
            old = page[page.index("let mut list:"):page.index("let current =")]
            body = old + """
    (Use::ALL.map(|u|all.count(u)), all.published(), list.iter().map(|(index,x)|
        (*index,x.usage(),x.clients.iter().map(|c|c.first).min(),x.codes())).collect())
"""
        pilot(types() + projection + """
fn shown(all:&Services, only:Option<Use>, needle:&str)
    ->([usize;4],usize,Vec<(usize,Use,Option<u64>,usize)>) {
""" + body + r"""
}
fn main() {
    let mut all=Services::default();
    let mut called=service("Power/Default",Some((3,8)));
    called.clients=vec![client("app",33),client("other",17)];
    let mut queried=service("query",Some((2,6)));
    queried.lookups.push(("client".into(),20));
    all.items=vec![service("idle",Some((1,4))),service("missing",None),
        called,queried,service("tie",Some((1,4)))];
    for _ in 0..1019 {all.items.push(service("zz",Some((6,55))));}
    for (only,needle) in [(None,""),(Some(Use::Used),"default"),(None,"absent")] {
        VISITS.store(0,Relaxed);
        let (counts,published,rows)=shown(&all,only,needle);
        assert_eq!(counts,[1,1,1021,1]);
        assert_eq!(published,1023);
        if needle=="absent" {assert!(rows.is_empty());}
        else {
            assert_eq!(rows[0],(2,Use::Used,Some(17),4));
            if only.is_some() {assert_eq!(rows.len(),1);}
            else {
                assert_eq!(rows[1].0,3);
                assert_eq!((rows[2].0,rows[3].0),(0,4));
                assert_eq!(rows.last().unwrap().0,1);
            }
        }
        let visits=VISITS.load(Relaxed);
        println!("classification visits {visits} for {} services",all.items.len());
        assert_eq!(visits,all.items.len());
    }
}
""")

    def test_detail_binding(self):
        page = PAGE.read_text()
        self.assertGreaterEqual(page.count('"First offer PID"'), 2)
        self.assertNotIn("fn owner(", page)
        self.assertNotIn("x.name.to_lowercase()", page)
        self.assertNotIn("all.count(", page)
        self.assertNotIn("x.idle()", page)
        self.assertIn("self.data.offer_report", page)
        self.assertIn("report.offers(", page)
        self.assertIn("confirmed_us", page)
        self.assertIn("e.offered_us", page)
        self.assertIn("c.role", page)
        self.assertIn("methods.name(", page)
        self.assertIn("focus.id != s.id || focus.path != s.path", page)
