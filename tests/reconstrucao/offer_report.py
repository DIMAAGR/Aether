"""AET-165. Per-offer observations inside a private Admin fixture."""
import unittest

from .studio_sources import collector_source
from .broker_reader import BrokerReader
from .selecao import ROOT

STUDIO = ROOT / "interfaces/studio/src"
CASES = r"""
use std::fs;
use aether_admin::services::OfferReport;

const OFFER:&str="binder-offer us=1 pid=8 name=power\n";
const RELEASE:&str="binder-release us=8 pid=8 name=power offer=1 proof=unreferenced\n";
const END:&str="binder-release-end offers=1 confirmed=1\n";
const PART:&str="binder-release-incomplete us=9 reason=unconfirmed\n";

fn fixture()->Session {
    assert!(Path::new("probe.rs").is_file());
    assert!(!Path::new(ROOT).exists());
    let path=Path::new(ROOT).join("activity-releases");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("activation.jsonl"),"{\"event\":\"session.readiness.withdrawn\",\"monotonic_ns\":10}\n").unwrap();
    fs::write(path.join("regime.json"),r#"{"regime":"quickcore"}"#).unwrap();
    Session::load(&path).unwrap()
}
fn log(s:&Session)->PathBuf{s.path.join("authority.stderr")}
fn valid()->String{format!("{OFFER}{RELEASE}{END}")}
fn read(s:&Session)->(Focus,OfferReport){
    FocusVersion::probe(s).unwrap().read_with_releases(s).unwrap()
}
fn put(s:&Session,lines:&str)->OfferReport{
    fs::write(log(s),lines).unwrap();
    read(s).1
}

#[test]
fn sources(){
    let mut s=fixture();
    fs::write(s.path.join("manager.stderr"),valid()).unwrap();
    assert!(!put(&s,OFFER).verified());
    assert!(!put(&s,&format!("{RELEASE}{END}")).verified());
    let (f,_)=read(&s);
    assert_eq!(f.services.items.len(),1);
    assert_eq!(f.services.until,1);
    assert!(put(&s,&valid()).verified());
    assert_eq!(read(&s).1.offers(0).count(),1);
    for state in [sessions::State::Live,sessions::State::Closing,sessions::State::Interrupted] {
        s.state=state;
        assert!(!read(&s).1.verified());
    }
    s.state=sessions::State::Ended;
    s.failure=Some("failed".into());
    assert!(!read(&s).1.verified());
    s.failure=None;
    fs::write(s.path.join("regime.json"),r#"{"regime":"hybrid"}"#).unwrap();
    assert!(!read(&s).1.verified());
    fs::remove_file(s.path.join("manager.stderr")).unwrap();
    fs::write(log(&s),RELEASE).unwrap();
    let (f,r)=read(&s);
    assert!(f.services.items.is_empty() && f.services.until==0 && !r.verified());
}

#[test]
fn ordinals(){
    let s=fixture();
    let a=OFFER.replace("power","alias");
    let b=RELEASE.replace("power","alias").replace("offer=1","offer=2");
    let t=format!("{OFFER}{a}{OFFER}{RELEASE}{b}{PART}binder-release-end offers=3 confirmed=2\n");
    let r=put(&s,&t);
    assert!(r.verified() && r.partial());
    assert_eq!(r.offers(0).map(|v|(v.ordinal,v.pid,v.offered_us,v.confirmed_us)).collect::<Vec<_>>(),
        [(1,8,1,Some(8)),(3,8,1,None)]);
    assert_eq!(r.offers(1).next().unwrap().confirmed_us,Some(8));
    for bad in ["pid=9","name=other","us=0","offer=2","offer=0","proof=live","pid=8 pid=8"] {
        let token=RELEASE.split_whitespace().find(|w|w.starts_with(bad.split_once('=').unwrap().0)).unwrap();
        assert!(!put(&s,&valid().replace(RELEASE,&RELEASE.replace(token,bad))).verified(),"{bad}");
    }
    for bad in [valid().replace("name=power\n","name=power foreign=1\n"),
                valid().replace("offer=1","offer=+1"),valid().replace("pid=8","pid=08"),
                valid().replace("us=8","us=+8"),valid().replace("confirmed=1","confirmed=01"),
                valid().replace(OFFER,&format!("{OFFER}binder-first us=10 pid=20 role=app name=power code=2\n")),
                t.replace(&b,RELEASE),t.replace(&format!("{RELEASE}{b}"),&format!("{b}{RELEASE}")),
                t.replace(&b,&b.replace("us=8","us=7")),t.replace(OFFER,"binder-offer bad\n")]{
        assert!(!put(&s,&bad).verified());
    }
}

#[test]
fn partial(){
    let s=fixture();
    let partial=format!("{OFFER}{OFFER}{RELEASE}{PART}binder-release-end offers=2 confirmed=1\n");
    let r=put(&s,&partial);
    assert!(r.verified() && r.partial());
    assert_eq!(r.offers(0).filter(|x|x.confirmed_us.is_some()).count(),1);
    for bad in [partial.replace(PART,""),partial.replace("offers=2","offers=1"),
        partial.replace("confirmed=1","confirmed=2"),partial.replace(PART,"binder-release-incomplete reason=interrupted\n"),
        partial.replace(PART,&format!("{PART}{PART}")),format!("{OFFER}{RELEASE}"),
        format!("{}{END}",valid()),format!("{}{OFFER}",valid()),format!("{}{RELEASE}",valid()),
        format!("{OFFER}{RELEASE}binder-release-end offers=1 confirmed=1 extra=x\n")]{
        let r=put(&s,&bad);
        assert!(!r.verified() && r.offers(0).next().is_none(),"{bad}");
    }
}

#[test]
fn window(){
    let s=fixture();
    let text=valid();
    assert!(!put(&s,text.trim_end()).verified());
    assert!(put(&s,&text).verified());
    let stamp=FocusVersion::probe(&s).unwrap();
    fs::write("swap",&text).unwrap();
    fs::rename("swap",log(&s)).unwrap();
    assert!(stamp.read_with_releases(&s).is_err());
    let mut exact="x".repeat((32<<20)-text.len()-1);
    exact.push('\n');
    exact.push_str(&text);
    assert!(put(&s,&exact).verified());
    exact.push('x');
    assert!(!put(&s,&exact).verified());
    assert_eq!(read(&s).0.services.published(),1);
}

#[test]
fn publication(){
    let mut c=Collector::default();
    c.sessions.items.push(fixture());
    let path=log(&c.sessions.items[0]);
    fs::write(&path,valid()).unwrap();
    let mut w=Want{page:Page::Qgk,session:None,batch:None,threads:vec![],scope:Scope::Any,
        github:false,epoch:0,turn:1,held:vec![]};
    let mut d=Data::default();
    c.sessions.items[0].state=sessions::State::Closing;
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(!d.offer_report.verified());
    c.sessions.items[0].state=sessions::State::Ended;
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(d.offer_report.verified());
    assert!(c.step(Feed::Focus,&w,false).is_none());
    let old=d.offer_report.clone();
    w.turn+=1;
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(Arc::ptr_eq(&old,&d.offer_report));
    w.page=Page::Graphics; w.turn+=1;
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(!d.offer_report.verified());
    w.page=Page::Qgk; w.turn+=1;
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(d.offer_report.verified());
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink("regime.json",&path).unwrap();
    c.step(Feed::Focus,&w,false).unwrap()(&mut d);
    assert!(d.focus.id.is_empty() && !d.offer_report.verified());
}

#[test]
fn delimiters(){
    let s=fixture();
    for bad in [OFFER.replace(" us=", "  us="),OFFER.replace(" pid=", "\tpid="),
                OFFER.replace(" name=", "  name="),OFFER.replace("\n", " \n"),
                OFFER.replace("\n", "\r\n")] {
        let r=put(&s,&valid().replace(OFFER,&bad));
        assert_eq!(read(&s).0.services.published(),1);
        assert!(!r.verified() && r.offers(0).next().is_none(),"{bad:?}");
    }
    assert!(put(&s,&valid()).verified());
}

#[test]
fn cost(){
    let s=fixture();
    let mut t=OFFER.repeat(1025);
    for i in 1..=1024 {t.push_str(&RELEASE.replace("offer=1",&format!("offer={i}")));}
    t.push_str(PART);
    t.push_str("binder-release-end offers=1025 confirmed=1024\n");
    let r=put(&s,&t);
    assert!(r.verified() && r.partial());
    assert_eq!(r.offers(0).count(),1024);
    assert_eq!(r.offers(0).filter(|v|v.confirmed_us.is_some()).count(),1024);
    let f=read(&s).0;
    assert_eq!(f.services.published(),1);
    assert_eq!(f.services.until,1);
}
"""


class OfferReport(unittest.TestCase):
    def check(self, case):
        collector = collector_source().split("#[cfg(test)]\nmod tests {", 1)[0]
        BrokerReader.run_case(self, case, "#![allow(dead_code)]\n" + collector + CASES)

    def test_sources(self):
        self.check("sources")

    def test_ordinals(self):
        self.check("ordinals")

    def test_partial(self):
        self.check("partial")

    def test_window(self):
        self.check("window")

    def test_publication(self):
        self.check("publication")
        page = (STUDIO / "pages/services.rs").read_text()
        self.assertIn("self.data.offer_report", page)
        self.assertNotIn('pair("Revocation"', page)

    def test_cost(self):
        self.check("cost")

    def test_delimiters(self):
        self.check("delimiters")
