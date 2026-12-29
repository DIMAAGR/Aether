"""AET-241. Real Collector and Admin, with only private, closed sessions."""
import unittest

from . import broker_reader
from .selecao import ROOT


PROBES = r"""
fn setup() -> (Collector, Want, Data, PathBuf) {
    assert!(Path::new("probe.rs").is_file());
    assert!(!Path::new(ROOT).exists());
    let path=Path::new(ROOT).join("activity-focus");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("activation.jsonl"),
        "{\"event\":\"session.readiness.withdrawn\",\"monotonic_ns\":10}\n").unwrap();
    let mut c=Collector::default();
    c.sessions.items.push(Session::load(&path).unwrap());
    let w=Want {
        page: Page::Qgk, batch:None, threads:vec![],scope:Scope::Any,session:None,
        github:false, epoch:0,turn:1,held:vec![]
    };
    (c,w,Data::default(),path)
}
fn acquire(c:&mut Collector, w:&Want, d:&mut Data)->bool {
    if let Some(change)=c.step(Feed::Focus,w,false) {change(d); true} else {false}
}
fn offer(name:&str)->String {format!("binder-offer us=1 pid=7 name={name}\n")}

#[test]
fn replacement() {
    use std::os::unix::fs::MetadataExt;
    let (mut c,w,mut d,path)=setup();
    let log=path.join("authority.stderr");
    std::fs::write(&log,offer("radio")).unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert_eq!(d.focus.services.items[0].name,"radio");
    let old=log.metadata().unwrap();
    let temp=path.join("swap");
    std::fs::write(&temp,offer("power")).unwrap();
    std::fs::File::open(&temp).unwrap().set_modified(old.modified().unwrap()).unwrap();
    std::fs::rename(temp,&log).unwrap();
    assert_eq!(log.metadata().unwrap().len(),old.len());
    assert_ne!(log.metadata().unwrap().ino(),old.ino());
    assert!(acquire(&mut c,&w,&mut d),"same-size rename ignored");
    assert_eq!(d.focus.services.items[0].name,"power");
    let ino=log.metadata().unwrap().ino();
    std::fs::write(&log,offer("audio")).unwrap();
    std::fs::File::open(&log).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH+
        Duration::from_secs(20)).unwrap();
    assert_eq!(log.metadata().unwrap().ino(),ino);
    assert!(acquire(&mut c,&w,&mut d));
    assert_eq!(d.focus.services.items[0].name,"audio");
    assert!(!acquire(&mut c,&w,&mut d));
}

#[test]
fn balanced() {
    let (mut c,w,mut d,path)=setup();
    let first=path.join("authority.stderr");
    let second=path.join("manager.stderr");
    std::fs::write(&first,offer("power")).unwrap();
    std::fs::write(&second,offer("window")).unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    let total=|| first.metadata().unwrap().len()+second.metadata().unwrap().len();
    let before=total();
    std::fs::write(&first,offer("window")).unwrap();
    std::fs::write(&second,offer("power")).unwrap();
    assert_eq!(before,total());
    assert!(acquire(&mut c,&w,&mut d),"balanced change ignored");
    assert_eq!(d.focus.services.items[0].name,"window");
    assert_eq!(d.focus.services.items[1].name,"power");
    std::fs::write(&first,format!("{}surfaceflinger: created layer \"Display#1\" parent=None flags=0x80004 metadata=0\n",offer("audio"))).unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert_eq!(d.focus.scene.as_ref().unwrap().layers[0].id,1);
    assert_eq!(d.focus.services.items[0].name,"audio");
}

#[test]
fn ownership() {
    let (mut c,w,mut d,path)=setup();
    let file=path.join("regime.json");
    std::fs::write(path.join("authority.stderr"),offer("power")).unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert!(d.focus.ownership.is_none());
    assert!(c.watched(&w).0.contains(&file),"owner absent from watch plan");
    std::fs::write(&file,"{").unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert!(d.focus.ownership.is_none());
    for name in ["A","B"] {
        std::fs::write(&file,format!("{{\"regime\":\"hybrid\",\"default_owner\":\"{name}\",\"partial\":[\"power\"]}}")).unwrap();
        assert!(acquire(&mut c,&w,&mut d));
        let o=d.focus.ownership.as_ref().unwrap();
        assert_eq!(o.default_owner,name);
        assert_eq!(o.partial,["power"]);
    }
    std::fs::remove_file(&file).unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert!(d.focus.ownership.is_none());
    assert!(!acquire(&mut c,&w,&mut d));
}

#[test]
fn refusal() {
    let (mut c,w,mut d,path)=setup();
    let log=path.join("activity-probe.stdout");
    let other=path.join("unrelated");
    std::fs::write(&other,"visual: resumed private\n").unwrap();
    std::os::unix::fs::symlink("unrelated",&log).unwrap();
    acquire(&mut c,&w,&mut d);
    assert!(d.focus.lifecycle.is_empty(),"followed linked activity");
    std::fs::remove_file(&log).unwrap();
    std::fs::write(&log,"visual: resumed visible\n").unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert_eq!(d.focus.lifecycle[0].1,"visible");
    std::fs::remove_file(&log).unwrap();
    std::fs::create_dir(&log).unwrap();
    acquire(&mut c,&w,&mut d);
    assert!(d.focus.lifecycle.is_empty());
    assert!(c.watched(&w).1,"missing recovery for a non-regular candidate");
    std::fs::remove_dir(&log).unwrap();
    std::fs::write(&log,"visual: paused visible\n").unwrap();
    assert!(acquire(&mut c,&w,&mut d));
    assert_eq!(d.focus.lifecycle[0].0,"Paused");
    assert!(!c.watched(&w).1);
    let s=&c.sessions.items[0];
    let observed=FocusVersion::probe(s).unwrap();
    std::fs::rename(&other,&log).unwrap();
    assert!(observed.read(s).is_err(),"published a replacement after probe");
    let observed=FocusVersion::probe(s).unwrap();
    std::fs::write(path.join("manager.stderr"),offer("power")).unwrap();
    assert!(observed.read(s).is_err(),"ignored a newly present dependency");
}

#[test]
fn delivery() {
    let (mut c,mut w,mut d,path)=setup();
    std::fs::write(path.join("authority.stderr"),offer("power")).unwrap();
    drop(c.step(Feed::Focus,&w,false).unwrap());
    w.turn+=1;
    assert!(acquire(&mut c,&w,&mut d));
    let sent=d.focus.clone();
    assert!(!acquire(&mut c,&w,&mut d));
    w.turn+=1;
    assert!(acquire(&mut c,&w,&mut d));
    assert!(Arc::ptr_eq(&sent,&d.focus));
    w.turn+=1;
    w.epoch+=1;
    assert!(acquire(&mut c,&w,&mut d));
    assert!(!Arc::ptr_eq(&sent,&d.focus),"manual refresh kept old snapshot");
    w.session=Some(SessionChoice::Unavailable);
    assert!(acquire(&mut c,&w,&mut d));
    assert!(d.focus.id.is_empty());
    assert!(!acquire(&mut c,&w,&mut d));
}
"""


class FocusVersion(unittest.TestCase):
    def check(self, case):
        source = (ROOT / "interfaces/studio/src/collect.rs").read_text()
        body = source.split("#[cfg(test)]\nmod tests {", 1)[0]
        self.assertNotIn("#[test]", body)
        broker_reader.BrokerReader.run_case(self, case, "#![allow(dead_code)]\n" + body + PROBES)

    def test_replacement(self):
        self.check("replacement")

    def test_balanced(self):
        self.check("balanced")

    def test_ownership(self):
        self.check("ownership")

    def test_refusal(self):
        self.check("refusal")

    def test_delivery(self):
        self.check("delivery")
