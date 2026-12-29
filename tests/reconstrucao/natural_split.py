"""R252-NATX. Count the two independent result strings, not unrelated formatting."""
import unittest

from .allocations import FRESH_COUNTER
from .cli_language import CLI, language
from .selecao import ROOT, pilot


def spoken():
    """The language with the zoom levels of the Core, its only owner."""
    owner = (ROOT / "src/core/app/display.rs").read_text()
    levels = next(line for line in owner.splitlines() if line.startswith("pub const ZOOM_LEVELS"))
    return language() + "\nextern crate self as aether;\npub mod display{" + levels + "}\n"


def project(cases):
    # A nonpower-of-two byte count distinguishes this fixture from Vec backing stores.
    marker = "FRESH.fetch_add(1, Relaxed);"
    if FRESH_COUNTER.count(marker) != 1:
        raise AssertionError("allocation counter changed")
    counter = FRESH_COUNTER.replace(marker, "if layout.size()==4093 {" + marker + "}")
    pilot(counter + spoken() + r'''
fn verify(prefix:&[&str], canonical:&[&str], field:&str) {
    let value="á".repeat(2046)+"!";
    let mut argv=words(prefix);
    argv.push(value.clone());
    FRESH.store(0,Relaxed);
    let mut t=natural::translate(&argv).unwrap().unwrap();
    let allocations=FRESH.load(Relaxed);
    drop(argv);
    let (tail,start)=t.argv.split_last().unwrap();
    assert_eq!(start,canonical);
    assert_eq!(tail,&value);
    assert_eq!(t.details.last(),Some(&(field,value.clone())));
    assert_eq!(t.notes.len(),0);
    assert_eq!(t.equivalent_command(),format!("aether {} {value}",canonical.join(" ")));
    t.argv.last_mut().unwrap().clear();
    assert_eq!(t.details.last().unwrap().1,value);
    assert_eq!(allocations,2);
}
fn main(){
''' + cases + '\n}')


class NaturalSplit(unittest.TestCase):
    def test_environment(self):
        project(r'''
    verify(&["run","demo","in","environment"],&["run","demo","--env"],"Environment");
    verify(&["run","demo","on","quickcore","--env"],
           &["run","demo","--regime","quickcore","--env"],"Environment");
    assert!(translate(&["run","demo","in","environment","bad\nvalue"]).is_err());
    assert!(translate(&["run","demo","in","environment","one","--ephemeral"]).is_err());
''')

    def test_export(self):
        project(r'''
    for (topic,flag) in [("benchmark","--bench"),("profiling","--profile")]{
        verify(&["run","demo","with",topic,"and","export","as","json","to"],
               &["run","demo",flag,"--json","--out"],"Output path");
    }
    assert!(translate(&["run","demo","with","benchmark","and","profiling"]).is_err());
    assert!(translate(&["run","demo","with","benchmark","and","export","as","html"]).is_err());
    // A with-clause accepts "and export", not a trailing literal --out.
    assert!(translate(&["run","demo","with","profiling","--out","two words"]).is_err());
    for args in [
        &["run","demo","on","quickcore","--profile","--out","two words"][..],
        &["run","demo","with","profiling","and","export","as","json","to","two words"],
    ] {
        let t=translate(args).unwrap();
        assert!(t.equivalent_command().ends_with("--out \"two words\""));
    }
''')

    def test_routes(self):
        pilot(spoken() + r'''
fn main(){
    assert!(natural::translate(&words(&["run","demo","--regime","quickcore"])).unwrap().is_none());
    let consent=translate(&["allow","camera","for","demo"]).unwrap();
    assert_eq!(consent.argv,["permission","allow","demo","android.permission.CAMERA"]);
    let reset=translate(&["reset","environment","demo"]).unwrap();
    assert_eq!(reset.argv,["env","reset","demo"]);
    assert!(translate(&["reset","environment","demo","yes"]).unwrap_err().contains("confirmation"));
    assert!(translate(&["deny","camera","for","demo","forget"]).is_err());
    let t=translate(&["benchmark","demo","on","quickcore","3","times"]).unwrap();
    assert_eq!(t.argv,["run","demo","--regime","quickcore","--bench","--repeat","3"]);
    let p=natural::parse_profile_command(&words(&["demo","memory"])).unwrap();
    assert_eq!(p.argv,["run","demo","--profile","--focus","memory"]);
}
''')
        folder = CLI / "natural/parser"
        self.assertFalse(folder.with_suffix(".rs").exists())
        for unit, methods in [
            ("mod", ("translate", "consume_duration", "parse_test")),
            ("launch", ("parse_run_like", "parse_with_clause", "parse_profile_command", "parse_benchmark")),
            ("permissions", ("parse_allow_deny_reset", "parse_set", "parse_toggle", "parse_remove")),
        ]:
            src = (folder / f"{unit}.rs").read_text()
            for method in methods:
                self.assertIn(f"fn {method}(", src)
