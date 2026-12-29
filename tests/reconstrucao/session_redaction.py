"""R165-REDACT. Synthetic markers only, with inert export metadata."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def run(case):
    admin = ROOT / "interfaces/admin/src"
    sessions = (admin / "sessions/mod.rs").read_text()
    journal = (admin / "journal.rs").read_text()
    records = (admin / "records.rs").read_text()
    clean = journal[journal.index("pub fn clean("):journal.index("pub fn field(")]
    model = sessions[sessions.rindex("#[derive", 0, sessions.index("pub enum Level")):
                     sessions.index("/// Milliseconds since midnight")]
    # Count calls and fresh allocations inside the masker itself. Exclude
    # source, clean(), severity classification, paths and final export.
    start = model.index("{", model.index("fn redact(")) + 1
    model = model[:start] + " let _probe = Probe::start();" + model[start:]
    export = records.split("pub fn line(&self)", 1)[1].split("\n    }", 1)[0]
    pilot(FRESH_COUNTER + r"""
use std::path::{Path,PathBuf};
static CALLS:AtomicUsize=AtomicUsize::new(0);
static NEW:AtomicUsize=AtomicUsize::new(0);
struct Probe(usize);
impl Probe {
    fn start()->Self {
        CALLS.fetch_add(1,Relaxed);
        Self(FRESH.load(Relaxed))
    }
}
impl Drop for Probe {
    fn drop(&mut self) { NEW.fetch_add(FRESH.load(Relaxed)-self.0,Relaxed); }
}
struct Label;
impl Label { fn name(&self)->&str {"fixture"} }
struct Record<'a> { time:&'a str,severity:Label,source:Label,scope:&'a str,text:&'a str }
impl Record<'_> {
    pub fn line(&self)""" + export + r"""
    }
}
""" + clean + model + r"""
fn inspect(input:&str, expected:&str, level:Level)->Line {
    let l=line("demo",input,Path::new("sample.stderr"),17);
    assert_eq!(l.level,level);
    assert_eq!(l.number,17);
    assert_eq!(l.text,expected);
    let copy=Record {time:&l.time,severity:Label,source:Label,scope:&l.source,text:&l.text}.line();
    assert_eq!(copy,format!("{} fixture fixture demo {expected}",l.time));
    assert!(!copy.contains("FAKE_") && !l.tag.contains("FAKE_"));
    l
}
fn reset(){
    CALLS.store(0,Relaxed);
    NEW.store(0,Relaxed);
}
fn count()->(usize,usize) { (CALLS.load(Relaxed),NEW.load(Relaxed)) }
fn main(){
""" + case + "\n}")


class Redaction(unittest.TestCase):
    def test_multiple(self):
        run(r"""
    let masked="failed 🟠 PaSsWoRd=[redacted] token=[redacted] TOKEN=[redacted] secret=[redacted] 後";
    inspect("failed 🟠 PaSsWoRd=FAKE_A token=FAKE_B TOKEN=FAKE_C secret=FAKE_D 後",masked,Level::Error);
    inspect(masked,masked,Level::Error);
    inspect(r#"secret="FAKE_BEGIN FAKE_END" token='FAKE_SPACE FAKE_LAST' done"#,
            "secret=[redacted] token=[redacted] done",Level::Info);
    inspect("token='FAKE_OPEN FAKE_REST","token=[redacted]",Level::Info);
""")

    def test_threadtime(self):
        run(r"""
    let l=inspect("12-17 11:55:54.424 17 18 W demo: token=FAKE_ONE SECRET=FAKE_TWO ok",
                  "token=[redacted] SECRET=[redacted] ok",Level::Warn);
    assert_eq!((&*l.tag,&*l.time,&*l.pid,&*l.tid),("demo","11:55:54.424","17","18"));
    inspect("12-17 11:55:54.424 17 18 E Authorization: Basic FAKE_VAL done",
            "[redacted] done",Level::Error);
    inspect("demo AUTHORIZATION:   bEaReR FAKE_DEMO next token=FAKE_A",
            "demo AUTHORIZATION:   [redacted] next token=[redacted]",Level::Info);
    inspect("Authorization: FAKE_HEADER","Authorization: [redacted]",Level::Info);
    inspect("Authorization: custom FAKE_A FAKE_B","Authorization: [redacted]",Level::Info);
    inspect("Authorization: Bearer   ","Authorization: [redacted]",Level::Info);
    inspect("12-17 11:55:54.424 17 18 I token=FAKE_TAG: ok","ok",Level::Info);
""")

    def test_work(self):
        run(r"""
    reset();
    inspect("ação 🐚 read-only result", "ação 🐚 read-only result",Level::Info);
    let plain=count();
    reset();
    inspect("12-17 11:55:54.424 17 18 W app: info é", "info é",Level::Warn);
    let tagged=count();
    reset();
    inspect("request failed token=FAKE_ONLY next","request failed token=[redacted] next",Level::Error);
    let masked=count();
    println!("calls and fresh allocations plain={plain:?} tagged={tagged:?} masked={masked:?}");
    assert_eq!(plain,(1,0));
    assert_eq!(tagged,(1,0));
    assert!(masked.0==1 && masked.1<=1);
""")

    def test_header_boundary(self):
        run(r"""
    inspect("12-17 11:55:54.424 17 18 I app: Authorization:Bearer FAKE_NONE end",
            "Authorization:[redacted] end",Level::Info);
    inspect("12-17 11:55:54.424 17 18 I Proxy-Authorization: Basic FAKE_PROXY end",
            "[redacted] end",Level::Info);
    inspect("12-17 11:55:54.424 17 18 I prefix authorization: custom FAKE_LONG FAKE_OTHER",
            "[redacted]",Level::Info);
    inspect("12-17 11:55:54.424 17 18 I Authorization:Bearer FAKE_IN_TAG: ok",
            "ok",Level::Info);
""")

    def test_split_quote(self):
        run(r"""
    let l=inspect(r#"12-17 11:55:54.424 17 18 I token="FAKE_BEGIN: FAKE_END" suffix"#,
                  "[redacted]",Level::Info);
    assert_eq!(l.tag,"token=[redacted]");
    inspect(r#"12-17 11:55:54.424 17 18 I secret='FAKE_1: FAKE_2': more"#,
            "[redacted]",Level::Info);
    inspect(r#"12-17 11:55:54.424 17 18 I token="FAKE_COMPLETE": keep me"#,
            "keep me",Level::Info);
""")
