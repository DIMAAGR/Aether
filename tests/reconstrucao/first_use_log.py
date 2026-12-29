"""AET-245. Broker observations with real private pipes and synthetic offers."""
import unittest

from .binder_observation import observe


PROBE = r"""
use std::{io, process::Command, fs::File};
fn child(case:&str)->Command {
    let mut c=Command::new(std::env::current_exe().unwrap());
    c.arg(case).env("AETHER_TEST_BINDER_COUNT","1");
    c
}
fn closed(case:&str) {
    let (reader,writer)=io::pipe().unwrap();
    drop(reader);
    let result=child(case).stderr(writer).output().unwrap();
    assert!(result.status.success(),"{case}: {}",result.status);
    assert_eq!(result.stdout,b"returned\n");
}
fn offer(trace:&FirstUse) {
    trace.delivered((8,SystemServer),(2,ServiceManager),0,3,
        Some((offers::Offer{owner:(8,SystemServer),binder:7,name:"audio".into()},None)),None);
}
fn interest(trace:&FirstUse,code:u32){
    trace.delivered((5,SurfaceFlinger),(2,ServiceManager),0,code,None,Some("audio"));
}
if let Some(case)=std::env::args().nth(1){
    match case.as_str(){
        "first"=>{
            let mut trace=FirstUse::new(None);
            interest(&trace,1);
            offer(&trace);
            interest(&trace,2);
            assert_eq!(CLOCK.load(Relaxed),3);
            assert!(!trace.tracks_releases());
            assert!(trace.finish().unwrap().is_none());
        },
        "events"=>{
            let trace=FirstUse::new(None);
            offer(&trace);
            for _ in 0..2 {
                interest(&trace,1);
                trace.delivered((5,SurfaceFlinger),(8,SystemServer),7,9,None,None);
            }
        },
        "count"|"incomplete"=>{
            let count=TransactionCount::enabled().unwrap();
            if case=="incomplete" {
                for n in 0..4097 {count.absent(SystemServer,format!("item{n}"))}
            } else {count.absent(SystemServer,"audio".into())}
            drop(count);
        },
        _=>unreachable!()
    }
    println!("returned");
    return
}
"""


class FirstUseLog(unittest.TestCase):
    def test_delivery(self):
        observe(PROBE + 'closed("first");')

    def test_report(self):
        observe(PROBE + r"""
File::create("audit").unwrap();
let mut trace=FirstUse::new(Some(File::open("audit").unwrap()));
assert!(trace.tracks_releases());
interest(&trace,1);
assert!(!trace.tracks_releases());
offer(&trace);
assert_eq!(CLOCK.load(Relaxed),2);
assert!(trace.finish().is_err());
assert!(trace.finish().unwrap().is_none());
assert!(std::fs::read("audit").unwrap().is_empty());
let mut valid=FirstUse::new(Some(File::create("good").unwrap()));
interest(&valid,2);
drop(valid.finish().unwrap().unwrap());
let data=std::fs::read_to_string("good").unwrap();
assert!(data.starts_with("binder-interest us="));
assert!(data.ends_with(" pid=5 role=display name=audio code=2\nbinder-release-end offers=0 confirmed=0\n"));
""")

    def test_events(self):
        observe(PROBE + r"""
let out=child("events").output().unwrap();
assert!(out.status.success());
let raw=String::from_utf8(out.stderr).unwrap();
assert!(raw.ends_with('\n'));
let mut lines=raw.lines();
for (tag,suffix) in [("binder-offer","pid=8 name=audio"),
                     ("binder-interest","pid=5 role=display name=audio code=1"),
                     ("binder-first","pid=5 role=display name=audio code=9")] {
    let tail=lines.next().unwrap().strip_prefix(&format!("{tag} us=")).unwrap();
    let (time,fields)=tail.split_once(' ').unwrap();
    time.parse::<u128>().unwrap();
    if tag=="binder-first" {
        let (fields,delta)=fields.split_once(" since_offer_us=").unwrap();
        assert_eq!(fields,suffix);
        delta.parse::<u128>().unwrap();
    } else {assert_eq!(fields,suffix)}
}
assert_eq!(lines.next(),None);
""")

    def test_count(self):
        observe(PROBE + r"""
let normal=child("count").output().unwrap();
assert!(normal.status.success());
assert_eq!(normal.stderr,b"binder-absent sender=system name=audio n=1\nbinder-count-end keys=0 absent=1\n");
let overflow=child("incomplete").output().unwrap();
assert!(overflow.status.success());
assert_eq!(overflow.stderr,b"binder-count incomplete: binder-count capacity exceeded\n");
closed("count");
closed("incomplete");
""")
