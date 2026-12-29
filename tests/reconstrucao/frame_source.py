"""AET-241. Private previews and actual Admin/Collector boundaries."""
import unittest

from .studio_sources import collector_source
from .broker_reader import BrokerReader
from .selecao import ROOT

STUDIO = ROOT / "interfaces/studio/src"
SETUP = r"""
use std::fs;
fn fixture() -> (Session, PathBuf) {
    assert!(Path::new("probe.rs").is_file());
    assert!(!Path::new(ROOT).exists());
    let path=Path::new(ROOT).join("activity-preview");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("activation.jsonl"),
        "{\"event\":\"session.readiness.withdrawn\",\"monotonic_ns\":10}\n").unwrap();
    (Session::load(&path).unwrap(), path.join("preview.stdout"))
}
"""
IMPORTS = r"""
use aether_admin::{journal::ROOT,sessions::{Frames,Session}};
use std::path::{Path,PathBuf};
"""

PRIVATE = r"""
#[test]
fn private_version() {
    use std::os::unix::fs::symlink;
    let (mut s, log)=fixture();
    let marker="presented=1 time=10\n";
    fs::write("foreign",marker).unwrap();
    symlink(fs::canonicalize("foreign").unwrap(), &log).unwrap();
    assert!(Frames::read(&s).times.is_empty(), "followed preview link");
    fs::remove_file(&log).unwrap();
    fs::write(&log,marker).unwrap();
    assert_eq!(Frames::read(&s).times,[10.]);
    let original=s.path.clone();
    s.path=Path::new(ROOT).join("activity-alias");
    symlink(fs::canonicalize(&original).unwrap(), &s.path).unwrap();
    assert!(Frames::read(&s).times.is_empty());
    s.path=PathBuf::from("outside");
    fs::create_dir(&s.path).unwrap();
    fs::write(s.path.join("preview.stdout"),marker).unwrap();
    assert!(Frames::read(&s).times.is_empty());
    s.path=original;
    // PROBE
}
"""

BOUNDED = r"""
#[test]
fn bounded_preview() {
    use std::io::Write;
    let (s, log)=fixture();
    fs::write(&log,"presented=1 time=10\n").unwrap();
    let mut file=fs::OpenOptions::new().append(true).open(&log).unwrap();
    file.set_len(32 << 20).unwrap();
    assert_eq!(Frames::read(&s).times,[10.]);
    file.write_all(b"x").unwrap();
    assert!(Frames::read(&s).times.is_empty(),"accepted oversized preview");
    fs::write(&log,format!("{}presented=1 time=2\npresented=2 time=4","\n".repeat(65535))).unwrap();
    assert_eq!(Frames::read(&s).times,[2.]);
    fs::write(&log,b"presented=1 time=7").unwrap();
    assert_eq!(Frames::read(&s).times,[7.]);
    fs::write(&log,b"presented=1 time=7\n\xff").unwrap();
    assert!(Frames::read(&s).times.is_empty());
}
"""

VALID = r"""
#[test]
fn valid_timing() {
    let f=Frames::parse("first_frame_ms=50.5\ndrawable dropped frame=1\npanel receipt=3 time=9\npresented=1 time=10.0\npresented=2 time=10.5\ndisplayed=2 mean_map_ms=0.1 mean_receipt_to_display_ms=34.5\n");
    assert_eq!(f.intervals(),[500.]);
    assert_eq!((f.dropped,f.first_frame_ms,f.receipt_ms),(1,Some(50.5),Some(34.5)));
    for bad in ["uptime=5","time=NaN","time=inf","time=-1","time=8","time=1e300","time=9 time=10"] {
        let s=format!("presented=1 time=9\npresented=2 {bad}\npresented=3 time=11");
        assert!(Frames::parse(&s).times.is_empty(),"invalid series {bad}");
    }
    for number in ["0","oops","4611686018427387904"] {
        assert!(Frames::parse(&format!("presented={number} time=7")).times.is_empty());
    }
    for bad in ["inf","-1","NaN"] {
        let f=Frames::parse(&format!("first_frame_ms={bad}\nwindow_prepare_ms={bad}\ndisplayed=1 mean_receipt_to_display_ms={bad}"));
        assert_eq!((f.first_frame_ms,f.window_prepare_ms,f.receipt_ms),(None,None,None));
    }
    assert_eq!(Frames::parse("presented=1 time=0\npresented=2 time=0").intervals(),[0.]);
}
"""

REFRESH = r"""
#[derive(Default)]
struct Studio {data:Data}
impl Studio {
    // FRAMES_OF
}
#[test]
fn collector_refresh() {
    use std::os::unix::fs::symlink;
    let (s,log)=fixture();
    let mut c=Collector::default();
    c.sessions.scan=sessions::Scan(Vec::new);
    let mut ui=Studio::default();
    let mut w=Want {page:Page::Performance,session:CHOICE,batch:None,threads:vec![],
        scope:Scope::Any,github:false,epoch:0,turn:1,held:vec![]};
    let update=|c:&mut Collector,ui:&mut Studio,w:&Want|{
        if let Some(update)=c.step(Feed::Sessions,w,false) {update(&mut ui.data);true} else {false}
    };
    fs::write(&log,"presented=1 time=3\n").unwrap();
    assert!(update(&mut c,&mut ui,&w));
    assert_eq!(ui.frames_of(&s).times,[3.]);
    let modified=fs::metadata(&log).unwrap().modified().unwrap();
    fs::write("new","presented=1 time=4\n").unwrap();
    fs::File::open("new").unwrap().set_modified(modified).unwrap();
    fs::rename("new",&log).unwrap();
    update(&mut c,&mut ui,&w);
    assert_eq!(ui.frames_of(&s).times,[4.],"journal unchanged, new preview");
    assert!(c.watched(&w).0.contains(&log));
    assert!(!update(&mut c,&mut ui,&w));
    fs::remove_file(&log).unwrap();
    assert!(update(&mut c,&mut ui,&w));
    assert!(ui.frames_of(&s).times.is_empty());
    fs::write(&log,"presented=1 time=7\n").unwrap();
    assert!(update(&mut c,&mut ui,&w));
    assert_eq!(ui.frames_of(&s).times,[7.]);
    let mut other=s.clone();
    other.path=PathBuf::from("outside");
    assert!(ui.frames_of(&other).times.is_empty());
    fs::remove_file(&log).unwrap();
    symlink("activation.jsonl",&log).unwrap();
    assert!(update(&mut c,&mut ui,&w));
    assert!(ui.frames_of(&s).times.is_empty());
    fs::remove_file(&log).unwrap();
    fs::write(&log,"presented=1 time=8\n").unwrap();
    w.turn+=1;
    assert!(update(&mut c,&mut ui,&w));
    assert_eq!(ui.frames_of(&s).times,[8.]);
    w.session=None; w.turn+=1;
    assert!(update(&mut c,&mut ui,&w));
    assert!(ui.frames_of(&s).times.is_empty());
    assert!(!c.watched(&w).0.contains(&log));
    w.page=Page::Qgk; w.turn+=1;
    c.step(Feed::Focus,&w,false).unwrap()(&mut ui.data);
    assert!(ui.data.frames.is_none());
    assert_eq!(ui.data.focus.presentation.as_ref().unwrap().presented,1);
    w.page=Page::Graphics; w.turn+=1;
    c.step(Feed::Focus,&w,false).unwrap()(&mut ui.data);
    let first=ui.frames_of(&s);
    assert_eq!(first.times,[8.]);
    assert!(c.step(Feed::Focus,&w,false).is_none());
    assert!(Arc::ptr_eq(&first,&ui.frames_of(&s)));
    fs::write(&log,"presented=1 time=9\npresented=2 time=10\n").unwrap();
    c.step(Feed::Focus,&w,false).unwrap()(&mut ui.data);
    assert_eq!(ui.frames_of(&s).times,[9.,10.]);
    assert_eq!(ui.data.focus.presentation.as_ref().unwrap().presented,2);
    fs::remove_file(&log).unwrap();
    symlink("activation.jsonl",&log).unwrap();
    c.step(Feed::Focus,&w,false).unwrap()(&mut ui.data);
    assert!(ui.data.frames.is_none() && ui.data.focus.presentation.is_none());
}
"""


class FrameSource(unittest.TestCase):
    def check(self, case, body):
        BrokerReader.run_case(self, case, IMPORTS + SETUP + body)

    def test_private_version(self):
        check = """
    let v=aether_admin::sessions::PreviewVersion::probe(&s).unwrap();
    fs::write("swap","presented=1 time=11\\n").unwrap();
    fs::rename("swap",&log).unwrap();
    assert!(v.read(&s).is_err());"""
        self.check("private_version", PRIVATE.replace("// PROBE", check))

    def test_bounded_preview(self):
        self.check("bounded_preview", BOUNDED)

    def test_valid_timing(self):
        self.check("valid_timing", VALID)

    def test_collector_refresh(self):
        collector = collector_source().split("#[cfg(test)]\nmod tests {", 1)[0]
        page = (STUDIO / "pages/performance/mod.rs").read_text()
        method = page[page.index("    pub fn frames_of("):page.index("    pub fn performance(")]
        choice = "Some(SessionChoice::FrameChart(None))"
        probe = REFRESH.replace("// FRAMES_OF", method).replace("CHOICE", choice)
        body = "#![allow(dead_code)]\n" + collector + "\nuse sessions::Frames;\n" + SETUP + probe
        BrokerReader.run_case(self, "collector_refresh", body)
        self.assertNotIn("Frames::read", method)
        self.assertNotIn("::probe(", method)
        self.assertIn("SessionChoice::FrameChart(self.view.startup.clone())",
                      (STUDIO / "studio/updates.rs").read_text())
        self.assertIn("focus.id != s.id || focus.path != s.path",
                      (STUDIO / "pages/graphics.rs").read_text())
        graphics = (STUDIO / "pages/graphics.rs").read_text()
        self.assertNotRegex(graphics, r"\.view\s*\.frames\b")
        self.assertEqual(graphics.count("self.frames_of("), 1)
        self.assertIn("self.frame_chart(&sample)", graphics)
        self.assertIn("self.window_story(&s, sample.times.first().copied(), cx)", graphics)
