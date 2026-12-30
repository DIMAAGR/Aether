"""T10. Independent literal bytes, fresh allocations and CLI field reuse."""
import json
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


def codec():
    source = (ROOT / "src/shared/codecs/json.rs").read_text()
    return function(source, "write_quoted") + "\n" + function(source.replace("pub fn quoted(", "fn quoted("), "quoted")


class Cost(unittest.TestCase):
    def test_shared_escape(self):
        apps = (ROOT / "src/interfaces/cli/apps.rs").read_text()
        lib = (ROOT / "src/lib.rs").read_text()
        alias = "pub(super) use aether::quoted_json as quoted;"
        export = "pub use shared::codecs::json::quoted as quoted_json;"
        # Exercise both implementations in Red, then the real aliases in Green.
        local = alias if alias in apps else function(apps, "quoted")
        facade = export if export in lib else ""
        original = (ROOT / "src/shared/codecs/json.rs").read_text()
        start = original.index("fn quoted(")
        declaration = original[original.rfind("\n", 0, start) + 1:original.index("\n}", start) + 2]
        declaration = function(original, "write_quoted") + "\n" + declaration
        controls = "".join(map(chr, range(32)))
        samples = [("", '""'), (controls, '"' + "".join(f"\\u{v:04x}" for v in range(32)) + '"')]
        for text in ['/"\\', 'ç😀e\u0301漢字\u2028\u2029', '\\u000a', '\x7f', '🚀"𝄞']:
            samples.append((text, json.dumps(text, ensure_ascii=False)))
        assertions = []
        for value, literal in samples:
            self.assertEqual(json.loads(literal), value)
            data = list(value.encode())
            expected = list(literal.encode())
            assertions.append(f"""
            let text = std::str::from_utf8(&{data}).unwrap();
            assert_eq!(apps::quoted(text).as_bytes(), &{expected});
            assert_eq!(shared::codecs::json::quoted(text).as_bytes(), &{expected});
            """)
        pilot("""
extern crate self as aether;
mod shared { pub(crate) mod codecs { pub(crate) mod json {
""" + declaration + "\n} } }\n" + facade + "\nmod apps {\n" + local + "\n}\nfn main() {\n"
              + "".join(assertions) + "\n}")
        self.assertTrue(alias in apps and export in lib, "missing shared JSON facade")
        self.assertNotIn("fn quoted(", apps)

    def test_control_cost(self):
        pilot(FRESH_COUNTER + codec() + r'''
fn main() {
    let controls: String = (0..32).map(char::from).collect();
    for text in ["ação", controls.as_str()] {
        FRESH.store(0, Relaxed);
        let output = std::hint::black_box(quoted(std::hint::black_box(text)));
        let calls = FRESH.load(Relaxed);
        println!("input={} bytes={} fresh={calls}", text.len(), output.len());
        assert_eq!(calls, 1, "only the output String");
    }
}
''')

    def test_package_once(self):
        apps = (ROOT / "src/interfaces/cli/apps.rs").read_text()
        methods = "\n".join(function(apps, name) for name in ("state", "origin", "json", "run"))
        pilot(r'''
extern crate self as aether;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static NAMES: AtomicUsize = AtomicUsize::new(0);
static PACKAGES: AtomicUsize = AtomicUsize::new(0);
mod exit { pub const OK:i32 = 0; pub const REJECTED:i32 = 1; }
fn usage_error(_: &str) -> i32 { 2 }
#[derive(Clone, Copy, PartialEq)]
enum Installation { Container, Installed, Incomplete, Absent }
#[derive(Clone, Copy)]
struct AdmittedApp;
impl AdmittedApp {
    fn fixture(self) -> Option<()> { None }
    fn stem(self) -> &'static str { "stem" }
    fn package(self) -> &'static str { "other" }
    fn version(self) -> u32 { 1 }
    fn target_sdk(self) -> u32 { 2 }
    fn digest(self) -> &'static str { "digest" }
    fn launcher(self) -> &'static str { "run" }
}
struct PendingApp { package: String, version:u32, target_sdk:u32, digest:String, launcher:String }
mod activity {
    use super::*;
    pub(super) fn list_apps() -> Result<Vec<(AdmittedApp, Installation)>, String> { Ok(vec![]) }
    pub(super) fn list_pending_apps() -> Result<Vec<PendingApp>, String> {
        Ok(vec![PendingApp { package: "p.pending".into(), version:1, target_sdk:2,
                             digest:"sha".into(), launcher:"run".into() }])
    }
    pub(super) fn container_states() -> Result<Vec<(String, Installation)>, String> {
        Ok(vec![("p.container".into(), Installation::Container)])
    }
}
mod apps {
    use super::*;
    macro_rules! println {
        ($($args:tt)*) => {
            assert_eq!(format!($($args)*),
                r#"{"name":"p.container","package":"p.container","state":"container-only"}"#)
        }
    }
    fn supersede(_: &mut Vec<PendingApp>, _: &[(String, Installation)]) {}
    fn table(_: &[(AdmittedApp, Installation)], _: &[PendingApp]) -> String { unreachable!() }
    fn quoted(s: &str) -> String {
        match s {
            "p.pending" => { PACKAGES.fetch_add(1, Relaxed); }
            "p.container" => { NAMES.fetch_add(1, Relaxed); }
            _ => ()
        }
        format!("\"{s}\"")
    }
''' + methods + r'''
    pub(super) fn check() {
        let rows = json(&[], &activity::list_pending_apps().unwrap());
        assert_eq!(rows, concat!(
            r#"{"name":"p.pending","package":"p.pending","version":1,"target_sdk":2,"#,
            r#""origin":"third-party","state":"installed-pending-admission","sha256":"sha","launcher":"run"}"#,
            "\n"
        ));
    }
}
fn main() {
    assert_eq!(apps::run(&["--json".to_owned()]), 0);
    assert_eq!((PACKAGES.load(Relaxed), NAMES.load(Relaxed)), (1, 1));
    apps::check();
}
''')
