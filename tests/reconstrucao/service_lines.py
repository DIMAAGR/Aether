"""AET-241. Service evidence in the public readers and a metered private parser."""
import unittest

from .broker_reader import BrokerReader
from .selecao import ROOT, pilot


CASES = r"""
use aether_admin::{services::{FocusVersion,Services,Use},sessions::Session};
use std::{fs,path::Path};

#[test]
fn unknown() {
    let input="noise us=91 pid=1 name=noise\n\
        binder-release us=92 pid=1 name=power\n\
        binder-offer us=8 pid=1 name=activity\n\
        binder-future us=93 pid=2 name=activity\n\
        binder-count us=94 pid=2 name=audio code=4\n";
    let seen=Services::parse(input);
    assert_eq!(seen.items.len(),1,"unknown type created a service");
    assert_eq!(seen.until,8);
    assert_eq!(seen.count(Use::Missing),0);
}

#[test]
fn malformed() {
    for event in [
        "binder-first us=5 pid=1 name=a role=app",
        "binder-first us=6 pid=1 name=a role=app code=4294967296",
        "binder-first us=7 pid=1 name=a code=1",
        "binder-interest us=8 pid=1 name=a role= code=1",
        "binder-interest us=9 pid=1 name=a role=app code=3",
        "binder-interest us=10 pid=1 name=a role=app",
        "binder-offer us=11 pid=0 name=a",
        "binder-offer us=12 pid=-1 name=a",
        "binder-offer us=13 pid=1 name=\u{202e}",
        "binder-first us=14 pid=1 name=a role=bad\u{2066}role code=3",
        "binder-offer us=x pid=1 name=a",
        "binder-offer us=15 pid=1 name=a name=b",
    ] {
        assert_eq!(Services::parse(event),Services::default(),"{event:?}");
    }
    let all=Services::parse("binder-offer us=1 pid=8 name=a\nbinder-first us=90 pid=3 name=a role=x code=x");
    assert_eq!(all.until,1);
    assert_eq!(all.items[0].usage(),Use::Unused);
}

#[test]
fn parity() {
    let dir=Path::new("target/differential/activity-index");
    assert!(!dir.exists());
    fs::create_dir_all(dir).unwrap();
    let s=Session{path:dir.into(),id:"index".into(),..Session::default()};
    let a="binder-offer us=1 pid=5 name=x.y/default\n\
        binder-interest us=2 pid=7 role=android:ui name=power code=2\r\n\
        binder-first us=3 pid=4 role=app name=x.y/default code=4294967295\n\
        binder-release us=71 pid=5 name=bad\n\
        binder-offer us=4 pid=8 name=unused\n\
        binder-offer us=5 pid=8 name=one";
    let b="binder-offer us=6 pid=6 name=x.y/default\n\
        binder-interest us=7 pid=8 role=android:ui name=power code=1\n\
        binder-first us=8 pid=4 role=app name=x.y/default code=4294967295 since_offer_us=7\n\
        binder-first code=0 us=9 pid=4 name=x.y/default role=app extra=ok\n\
        binder-interest us=10 pid=7 role=app name=one code=2\n\
        binder-first us=11 pid=8 name=only role=app code=1";
    fs::write(dir.join("authority.stderr"),a).unwrap();
    fs::write(dir.join("manager.stderr"),b).unwrap();
    let all=Services::parse(&format!("{a}\n{b}"));
    assert_eq!(Services::read(&s),all);
    assert_eq!(FocusVersion::probe(&s).unwrap().read(&s).unwrap().services,all);
    assert_eq!(all.items.iter().map(|s|s.name.as_str()).collect::<Vec<_>>(),
        ["x.y/default","power","unused","one","only"]);
    assert_eq!(all.items[0].offer,Some((5,1)));
    assert_eq!(all.items[0].idle(),Some(2));
    assert_eq!(all.items[0].clients[0].codes,[u32::MAX,0]);
    assert_eq!(all.items[1].lookups,[("android:ui".into(),2)]);
    assert_eq!(Use::ALL.map(|u|all.count(u)),[2,1,1,1]);
    assert_eq!((all.published(),all.until),(3,11));
}

#[test]
fn capacity() {
    let mut lines=String::new();
    for n in 0..1024 {lines+=&format!("binder-invalid us=5000 pid=1 name=i{n}\n");}
    for n in 0..1025 {lines+=&format!("binder-offer us={n} pid=1 name=n{n}\n");}
    lines+="binder-first us=1025 pid=4 name=n1023 role=r code=1\n";
    let all=Services::parse(&lines);
    assert_eq!(all.published(),1024);
    assert_eq!(all.items[1023].usage(),Use::Used);
    assert_eq!(all.until,1025);
    assert!(all.items.iter().all(|s|s.name!="n1024"));
}
"""


class ServiceLines(unittest.TestCase):
    def test_unknown(self):
        BrokerReader.run_case(self, "unknown", CASES)

    def test_malformed(self):
        BrokerReader.run_case(self, "malformed", CASES)

    def test_parity(self):
        BrokerReader.run_case(self, "parity", CASES)

    def test_capacity(self):
        BrokerReader.run_case(self, "capacity", CASES)

    def test_search_cost(self):
        folder = ROOT / "interfaces/admin/src"
        src = (folder / "services.rs").read_text()
        src = src[src.rindex("#[derive", 0, src.index("pub struct Client")):src.index("/// Who the regime")]
        record = src.index(" fn record(")
        src = src[:src.index("    pub fn read(session:")] + src[src.rindex("\n", 0, record):]
        src = src.replace("name: name.to_owned(),", "name: { OWNED.fetch_add(1,Relaxed); name.to_owned() },")
        if "s.name == name" in src:
            src = src.replace("s.name == name", "compare(&s.name, &name).is_eq()")
        else:
            self.assertIn("self.items[i].name.as_str().cmp(name)", src)
            src = src.replace("self.items[i].name.as_str().cmp(name)", "compare(&self.items[i].name, name)")
        journal = (folder / "journal.rs").read_text()
        clean = journal[journal.index("pub fn clean("):journal.index("pub fn field(")]
        clean = clean.replace("-> String {", "-> String { CLEANS.fetch_add(1,Relaxed);")
        pilot(r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static COMPARES: AtomicUsize=AtomicUsize::new(0);
static CLEANS: AtomicUsize=AtomicUsize::new(0);
static OWNED: AtomicUsize=AtomicUsize::new(0);
fn compare(a:&str,b:&str)->std::cmp::Ordering{
    COMPARES.fetch_add(1,Relaxed);
    a.cmp(b)
}
""" + clean + src + r"""
fn main(){
    for size in [1024,1,8] {
        let mut lines=String::new();
        for i in (0..size).rev(){lines+=&format!("binder-offer us=0 pid=7 name=n{i:04}\n");}
        for i in 0..8192{lines+=&format!("binder-offer us={i} pid=8 name=n0000\n");}
        COMPARES.store(0,Relaxed);
        CLEANS.store(0,Relaxed);
        OWNED.store(0,Relaxed);
        let all=Services::parse(&lines);
        let (cmp,clean)=(COMPARES.load(Relaxed),CLEANS.load(Relaxed));
        let owned=OWNED.load(Relaxed);
        println!("services={size} comparisons={cmp} clean={clean} owned={owned}");
        assert_eq!(all.items.len(),size);
        assert_eq!(all.items[size-1].offer,Some((7,0)));
        assert!(cmp>0 && cmp<=(size+8192)*12);
        assert!(clean<=size);
        assert_eq!(clean+owned,size);
    }
}
""")
