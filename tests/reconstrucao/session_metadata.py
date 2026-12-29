"""AET-241. Detached metadata on a retained journal, in a private workspace."""
import unittest

from .broker_reader import BrokerReader
from .session_cache import CASES as CACHE


# Reuse the original allocation meter and synthetic records, no legacy tests.
CASES = "#![allow(unused_imports)]\n" + CACHE.split("#[test]", 1)[0] + r"""
const FAILED: &str = r#"{"event":"worker.activity-probe.started","monotonic_ns":10,"pid":42,"start_ticks":11}
{"event":"session.core.collected","monotonic_ns":13}
"#;
fn late(s:&mut Sessions,name:&str,text:&str) -> PathBuf {
    let file=put(name,text);
    assert!(s.refresh(8));
    file.parent().unwrap().to_owned()
}
#[test]
fn regime() {
    let mut s=fresh();
    let dir=late(&mut s,"a",END);
    let file=dir.join("regime.json");
    assert!(s.items[0].regime.is_none());
    fs::write(&file,r#"{"regime":"hybrid   "}"#).unwrap();
    assert!(!s.beat(8));
    fs::write(&file,r#"{"regime":"quickcore"}"#).unwrap();
    assert!(s.beat(8),"late regime ignored");
    assert_eq!(s.items[0].regime,Some(Regime::QuickCore));
    let meta=file.metadata().unwrap();
    let next=dir.join("rename");
    fs::write(&next,r#"{"regime":"hybrid"   }"#).unwrap();
    assert_eq!(next.metadata().unwrap().len(),meta.len());
    File::open(&next).unwrap().set_modified(meta.modified().unwrap()).unwrap();
    fs::rename(&next,&file).unwrap();
    assert!(s.refresh(8));
    assert_eq!(s.items[0].regime,Some(Regime::Hybrid));
    fs::write(&file,r#"{"regime":"hybrid"}"#).unwrap();
    assert!(!s.beat(8),"identity alone must not republish");
    fs::remove_file(&file).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].regime,None);
}
#[test]
fn precedence() {
    let mut s=fresh();
    let dir=late(&mut s,"a",FAILED);
    let broker=dir.join("authority.stderr");
    let lmkd=dir.join("lmkd.stderr");
    let activity=dir.join("activity-probe.stdout");
    fs::write(&broker,"binder-first us=5 role=org.broker code=3\n").unwrap();
    assert!(s.beat(8),"late role ignored");
    assert_eq!(s.items[0].package,"org.broker");
    fs::write(&lmkd,"registered 'org.old' (42)\nregistered 'org.live' (42)\nregistered 'org.wrong' (43)\n").unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.live");
    fs::write(&activity,"observing org.generic\nvisual: observing org.visual\n").unwrap();
    assert!(s.refresh(8));
    assert_eq!(s.items[0].package,"org.visual");
    fs::write(&lmkd,"registered 'org.back' (42)\n").unwrap();
    assert!(!s.beat(8));
    fs::write(&activity,"observing org.generic\n").unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.generic");
    fs::write(&activity,vec![0xff]).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.back");
    fs::write(&lmkd,format!("{} registered 'org.large' (42)\n"," ".repeat(128*1024))).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.large");
    File::options().append(true).open(&lmkd).unwrap().write_all(&[0xff]).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.broker");
    fs::write(&lmkd,"registered 'org.return' (42)\n").unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.return");
    fs::remove_file(lmkd).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.broker");
    fs::remove_file(broker).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"");
}
#[test]
fn failure() {
    let mut s=fresh();
    let dir=late(&mut s,"a",FAILED);
    let reason=dir.join("supervision.stderr");
    assert_eq!(s.items[0].failure.as_deref(),Some(sessions::COLLECTED));
    fs::write(&reason,"\n  \ndomínio: one\nignored\n").unwrap();
    assert!(s.beat(8),"supervisor did not replace fallback");
    assert_eq!(s.items[0].failure.as_deref(),Some("domain: one"));
    fs::write(&reason,"\n  \ndomínio: two\nignored\n").unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].failure.as_deref(),Some("domain: two"));
    fs::write(&reason,format!("{}late"," ".repeat(4096))).unwrap();
    assert!(s.refresh(8));
    assert_eq!(s.items[0].failure.as_deref(),Some(sessions::COLLECTED));
    fs::remove_file(reason).unwrap();
    assert!(!s.beat(8));
    fs::write(dir.join(FILE),END).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].failure,None);
}
#[test]
fn refusal() {
    let mut s=fresh();
    let dir=late(&mut s,"a",FAILED);
    let link=dir.join("activity-probe.stdout");
    fs::write(dir.join("other"),"observing org.secret\n").unwrap();
    symlink("other",&link).unwrap();
    assert!(Session::load(&dir).unwrap().package.is_empty(),"read linked worker");
    assert!(!s.beat(8));
    fs::remove_file(&link).unwrap();
    fs::write(&link,"observing org.public\n").unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].package,"org.public");
    fs::remove_file(&link).unwrap();
    symlink("other",&link).unwrap();
    assert!(s.beat(8));
    assert!(s.items[0].package.is_empty());
    fs::remove_file(&link).unwrap();
    fs::create_dir(&link).unwrap();
    assert!(!s.beat(8));
    let scratch=put("scratch.scratch/session",&format!("{DORMANT}\n"));
    fs::write(scratch.with_file_name("activity-probe.stdout"),"observing org.private\n").unwrap();
    s.scan=Scan(private);
    assert!(s.refresh(8));
    assert_eq!(s.items.len(),1);
    assert_eq!(s.items[0].id,"a");
    assert!(s.items[0].package.is_empty());
}
#[test]
fn reuse() {
    let mut s=fresh();
    let dir=late(&mut s,"large",&END.repeat(TOTAL));
    let events=s.items[0].events.as_ptr();
    let activity=dir.join("activity-probe.stdout");
    BIG.store(0,Relaxed);
    for i in 0..4 {
        fs::write(&activity,format!("observing org.app{i}\n")).unwrap();
        assert!(s.beat(8),"late observation ignored");
        assert_eq!(s.items[0].package,format!("org.app{i}"));
        assert!(!s.refresh(8));
        assert_eq!(s.items[0].events.as_ptr(),events);
        assert_eq!(s.items[0].events.len(),TOTAL);
    }
    let n=BIG.load(Relaxed);
    println!("new large event vectors={n}");
    assert_eq!(n,0);
    let second=put("other",END);
    assert!(s.refresh(8));
    assert_eq!(s.items.iter().find(|s|s.path==dir).unwrap().events.as_ptr(),events);
    fs::remove_file(second).unwrap();
    assert!(s.beat(8));
    assert_eq!(s.items[0].events.as_ptr(),events);
}

#[test]
fn short() {
    let mut s=Session::default();
    for (id,expected) in [
        ("1234567é","1234567"), ("123456éx","123456é"),
        ("12345🍊", "12345"), ("1234🍊9","1234🍊"),
        ("café","café"), ("123456789","12345678"), ("","")
    ] {
        s.id=id.into();
        assert_eq!(s.short(),expected);
        assert!(s.short().len()<=8);
    }
}
"""


class SessionMetadata(unittest.TestCase):
    def test_regime(self):
        BrokerReader.run_case(self, "regime", CASES)

    def test_precedence(self):
        BrokerReader.run_case(self, "precedence", CASES)

    def test_failure(self):
        BrokerReader.run_case(self, "failure", CASES)

    def test_refusal(self):
        BrokerReader.run_case(self, "refusal", CASES)

    def test_reuse(self):
        BrokerReader.run_case(self, "reuse", CASES)

    def test_short(self):
        BrokerReader.run_case(self, "short", CASES)
