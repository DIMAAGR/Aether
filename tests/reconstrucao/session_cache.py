"""AET-241. Exercise Admin discovery only under the pilot's private Cargo directory."""
import unittest

from .broker_reader import BrokerReader


CASES = r"""
use aether_admin::{gates, runs::Run, sessions::{self, Event, Regime, Scan, Session, Sessions, State}};
use std::{alloc::{GlobalAlloc, Layout, System}, fs::{self, File}, io::Write,
          os::unix::fs::{symlink, MetadataExt}, path::{Path, PathBuf},
          sync::atomic::{AtomicUsize, Ordering::Relaxed}, time::{SystemTime, Duration}};
const ROOT: &str = "target/differential";
const FILE: &str = "activation.jsonl";
const END: &str = "{\"event\":\"session.readiness.withdrawn\",\"monotonic_ns\":10}\n";
const DORMANT: &str = r#"{"event":"qgk.snapshot","schema":2,"monotonic_ns":11,"pid":3,"gate":"power.suspend.blockers","state":"dormant","consumers":0,"generation":0,"policy":"last_consumer","resource":"idle_sleep_assertion","reason":"never_requested","resources":0,"launch":1,"endpoint":2,"sequence":1}"#;
const TOTAL: usize = 4096;
static BIG: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOC: Count = Count;
struct Count;
// SAFETY: each operation forwards the exact layout and pointer to System.
// Counter updates never allocate. Only one exact probe runs per process.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == TOTAL * std::mem::size_of::<Event>() {
            BIG.fetch_add(1, Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
fn fresh() -> Sessions {
    // Cargo's test CWD must be the temporary manifest directory.
    assert!(Path::new("probe.rs").is_file());
    assert!(!Path::new(ROOT).exists());
    let mut sessions = Sessions::default();
    sessions.scan = Scan(Vec::new);
    sessions
}
fn put(name: &str, text: &str) -> PathBuf {
    let dir = Path::new(ROOT).join(format!("activity-{name}"));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(FILE);
    fs::write(&file, text).unwrap();
    file
}
fn private() -> Vec<Run> {
    vec![Run { pid:77, start:91, at:1, target:String::new(), regime:Regime::QuickCore,
               bench:false, private:true, processes:vec![] }]
}

#[test]
fn same_length() {
    let mut sessions = fresh();
    let file = put("cache", END);
    assert!(sessions.refresh(5));
    assert_eq!(sessions.items[0].origin_ns,10);
    let old = file.metadata().unwrap();
    let other = file.with_file_name("swap");
    fs::write(&other,END.replace("10","11")).unwrap();
    File::open(&other).unwrap().set_modified(old.modified().unwrap()).unwrap();
    fs::rename(&other,&file).unwrap();
    assert_ne!(file.metadata().unwrap().ino(),old.ino());
    assert_eq!(file.metadata().unwrap().len(),old.len());
    assert!(sessions.beat(5), "equal-length replacement ignored");
    assert_eq!(sessions.items[0].origin_ns,11);
    let same = file.metadata().unwrap();
    fs::write(&file,END.replace("10","12")).unwrap();
    File::open(&file).unwrap().set_modified(SystemTime::UNIX_EPOCH+Duration::from_secs(20)).unwrap();
    assert_eq!(file.metadata().unwrap().ino(),same.ino());
    assert!(sessions.beat(5));
    assert_eq!(sessions.items[0].origin_ns,12);
    fs::write(&file, vec![0xff; END.len()]).unwrap();
    assert!(sessions.beat(5));
    assert!(sessions.items.is_empty());
    fs::write(&file,END).unwrap();
    assert!(sessions.refresh(5));
    fs::write(&other,END).unwrap();
    fs::rename(&other,&file).unwrap();
    // Replacing the inode also changes the displayed creation time on
    // some filesystems. Compare with an independent parse in that case.
    let expected = Session::load(file.parent().unwrap()).unwrap();
    let visibly_changed = expected != sessions.items[0];
    assert_eq!(sessions.beat(5),visibly_changed);
    assert_eq!(sessions.items[0],expected);
}

#[test]
fn reuse() {
    let mut sessions = fresh();
    let original = put("old",&END.repeat(TOTAL));
    assert!(sessions.refresh(5));
    let events = sessions.items[0].events.as_ptr();
    assert_eq!(sessions.items[0].events.len(),TOTAL);
    BIG.store(0,Relaxed);
    for _ in 0..3 { assert!(!sessions.beat(5)); }
    assert!(!sessions.refresh(5));
    let count = BIG.load(Relaxed);
    println!("unchanged large vector allocations={count}");
    assert_eq!(count,0,"repeated full Event vector copies");
    assert_eq!(sessions.items[0].events.as_ptr(),events);
    let new = put("zzz",&END.replace("10","13"));
    assert!(sessions.refresh(5));
    assert_eq!(sessions.items.iter().find(|s| s.id == "old").unwrap().events.as_ptr(),events);
    assert!(!sessions.beat(5));
    fs::remove_file(new).unwrap();
    assert!(sessions.beat(5));
    assert_eq!(sessions.items.len(),1);
    assert_eq!(sessions.items[0].events.as_ptr(),events);
    fs::remove_file(original).unwrap();
    assert!(sessions.beat(5));
    assert!(sessions.items.is_empty());
}

#[test]
fn live_privacy() {
    let mut sessions = fresh();
    let file = put("open.scratch/session",&format!("{DORMANT}\n"));
    let journal = File::open(file).unwrap();
    journal.set_modified(SystemTime::UNIX_EPOCH+Duration::from_secs(30)).unwrap();
    assert!(sessions.refresh(5));
    assert_eq!(sessions.items[0].state,State::Interrupted);
    journal.set_modified(SystemTime::now()-Duration::from_secs(2)).unwrap();
    sessions.scan = Scan(private);
    assert!(sessions.beat(5));
    assert!(sessions.items.is_empty(),"old snapshot survived a private restart");
    assert_eq!(sessions.unread().count(),1);
    sessions.scan = Scan(Vec::new);
    assert!(sessions.beat(5));
    assert_eq!(sessions.items[0].state,State::Live);
    assert_eq!(gates::suspend(&sessions.items[0]).state,gates::State::Dormant);
    sessions.scan = Scan(private);
    assert!(sessions.beat(5));
    assert!(sessions.items.is_empty());
}

#[test]
fn invalid_candidates() {
    let mut sessions = fresh();
    let valid = put("a",END);
    let link = put("z-link",END);
    fs::remove_file(&link).unwrap();
    symlink("../activity-a/activation.jsonl",&link).unwrap();
    let huge = put("z-huge","");
    File::options().write(true).open(&huge).unwrap().set_len((8<<20)+1).unwrap();
    let folder = put("z-folder","");
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    let pipe = put("z-pipe","");
    fs::remove_file(&pipe).unwrap();
    assert!(std::process::Command::new("/usr/bin/mkfifo").arg(&pipe).status().unwrap().success());
    for path in [&pipe,&folder,&huge,&link] {
        assert!(Session::load(path.parent().unwrap()).is_none());
    }
    assert_eq!(sessions::discover(true),[valid.parent().unwrap().to_owned()]);
    assert!(sessions.refresh(1));
    assert_eq!(sessions.items[0].id,"a");
    fs::remove_file(&valid).unwrap();
    fs::write("alternate",END).unwrap();
    symlink(std::env::current_dir().unwrap().join("alternate"),&valid).unwrap();
    assert!(sessions.beat(1));
    assert!(sessions.items.is_empty());
    fs::remove_file(&valid).unwrap();
    fs::write(&valid,format!("{END}{DORMANT}")).unwrap();
    assert!(sessions.refresh(1));
    assert_eq!(sessions.items[0].events.len(),1);
    File::options().append(true).open(&valid).unwrap().write_all(b"\n").unwrap();
    assert!(sessions.beat(1));
    assert_eq!(sessions.items[0].events.len(),2);
}
"""


class SessionCache(unittest.TestCase):
    def test_same_length(self):
        BrokerReader.run_case(self, "same_length", CASES)

    def test_reuse(self):
        BrokerReader.run_case(self, "reuse", CASES)

    def test_live_privacy(self):
        BrokerReader.run_case(self, "live_privacy", CASES)

    def test_invalid_candidates(self):
        BrokerReader.run_case(self, "invalid_candidates", CASES)
