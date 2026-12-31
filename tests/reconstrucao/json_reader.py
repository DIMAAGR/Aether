"""AET-246. Exercise the same JSON and policy readers, without a real policy file."""
import re
import unittest

from .constant_modules import UNIT_CONTRACT
from .shared_hex import hex_functions
from .selecao import ROOT, pilot
from .wire_text import HARNESS


def run(check):
    json = (ROOT / "src/shared/codecs/json.rs").read_text().split("#[cfg(test)]\nmod tests")[0]
    config = ROOT / "src/core/services/configuration.rs"
    activity = config.with_suffix("") / "activity.rs"
    policy = config.read_text().replace("pub(in crate::core) mod activity;",
                                      f'#[path="{activity}"] pub(in crate::core) mod activity;')
    identity = (ROOT / "src/core/foundation/identity.rs").read_text()
    # Count the actual equality and ordering operations, including the adjacent
    # check after sorting. Fail closed if the probe no longer sees a comparison.
    json = json.replace("*known == name", "{ crate::tick(); *known == name }")
    json = json.replace("names.sort_unstable();",
                        "names.sort_unstable_by(|a,b| { crate::tick(); a.cmp(b) });")
    json = json.replace("pair[0] != pair[1]", "{ crate::tick(); pair[0] != pair[1] }")
    json = json.replace("u32::from_str_radix(digits, 16)",
                        "{ crate::tick(); u32::from_str_radix(digits, 16) }")
    json = json.replace("b.is_ascii_hexdigit()", "{ crate::tick(); b.is_ascii_hexdigit() }")
    json = json.replace("char::from(digit).to_digit(16)",
                        "{ crate::tick(); char::from(digit).to_digit(16) }")
    policy, count = re.subn(r"items\s*\.into_iter\(\)", r"\g<0>.inspect(|_| { crate::VISITS.fetch_add(1, crate::Relaxed); })", policy)
    assert count == 1
    policy = policy.replace('#[cfg(feature = "keystore")]', "")
    pilot(HARNESS.split("const VALUES:")[0].replace("use wire::{Reader, Writer};", "") + r"""
static VISITS: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
fn tick() { COUNT.fetch_add(1, Relaxed); }
fn reset() -> usize { COUNT.swap(0, Relaxed) }
mod shared {
pub mod algorithms { pub mod digest {
""" + hex_functions() + """
}}
pub mod codecs { pub mod json {
""" + json + """
}}}
mod core {
""" + UNIT_CONTRACT + """
pub mod foundation { pub mod identity {
""" + identity + """
} }
pub mod services { pub mod configuration {
""" + policy + """
}}
pub fn check() {
use super::{measured, reset, shared::codecs::json::Json};
use services::configuration::Declaration;
""" + check + """
}}
fn main() { core::check() }
""")


class JsonReader(unittest.TestCase):
    def test_keys(self):
        run(r'''
let (_, small) = measured(|| Json::parse(br#"{"b":true,"a":null}"#).unwrap());
assert_eq!(small, (3,0));
for n in [2, 16, 17, 512] {
    let names: Vec<_> = (0..n).map(|i| format!("k{:03}", (i*173)%n)).collect();
    let body = names.iter().map(|s| format!(r#""{s}":true"#)).collect::<Vec<_>>().join(",");
    reset();
    let (obj,cost) = measured(|| Json::parse(format!("{{{body}}}").as_bytes()).unwrap());
    let comparisons = reset();
    let Json::Object(fields) = obj else { panic!() };
    assert!(fields.iter().map(|x| &x.0).eq(&names));
    assert!(Json::parse(format!(r#"{{{body},"\u006b000":false}}"#).as_bytes()).is_none());
    assert!(Json::parse(format!(r#"{{"k000":{{{body}}}}}"#).as_bytes()).is_some());
    eprintln!("n={n} comparisons={comparisons} cost={cost:?}");
    assert!(comparisons >= n-1 && comparisons < 16_384);
}
''')

    def test_strings(self):
        run(r'''
let text = "😀éí".repeat(1024);
let doc = format!("\"{text}\"");
let (value,cost) = measured(|| Json::parse(doc.as_bytes()).unwrap());
assert_eq!(value.text(), Some(text.as_str()));
assert_eq!(Json::parse(br#""\/\b\f\r\n\t\"\\\u0000""#).unwrap().text(),
           Some("/\x08\x0c\r\n\t\"\\\0"));
for bad in [&b"\"\x1f\""[..], b"\"\xff\"", b"\"x", b"\"\\q\"", b"\"x\"z"] {
    assert!(Json::parse(bad).is_none());
}
eprintln!("literal bytes={} cost={cost:?}",text.len());
assert_eq!(cost,(1,0));
''')

    def test_unicode(self):
        run(r'''
for bad in [r#""\u+041""#,r#""\u00z0""#,r#""\uDC00""#,r#""\uD800\u0123""#,
            r#""\uD800""#,r#""\u012""#,r#""\u0á1""#] {
    assert!(Json::parse(bad.as_bytes()).is_none(),"{bad}");
}
reset();
let parsed = Json::parse(r#""a\u00e9\uD83D\uDE00終""#.as_bytes()).unwrap();
assert_eq!(parsed.text(),Some("aé😀終"));
let operations=reset();
eprintln!("hex checks plus standalone conversions={operations}");
assert_eq!(operations,12);
''')

    def test_policy(self):
        run(r'''
let key = "a".repeat(64);
let good = format!(r#"{{"schema":"1.0","automation":{{"environments":["ci"],"signers":["{key}"]}},"tools":{{"dev":["{key}"]}}}}"#);
let grants = Declaration::parse(good.as_bytes()).unwrap();
assert!(grants.tool("dev",&key) && grants.automation(Some("ci"),&key));
assert!(!grants.tool("ci",&key) && !grants.automation(None,&key));
assert!(!grants.tool("dev",&key.to_uppercase()));
for bad in ["A".repeat(64), "a".repeat(63), "g".repeat(64)] {
    let tail = format!(r#","{key}""#).repeat(127);
    let doc = format!(r#"{{"schema":"1.0","tools":{{"dev":["{bad}"{tail}]}}}}"#);
    assert!(doc.len()<Declaration::LIMIT);
    crate::VISITS.store(0, crate::Relaxed);
    assert!(Declaration::parse(doc.as_bytes()).is_none());
    let visits=crate::VISITS.swap(0, crate::Relaxed);
    eprintln!("visited={visits}");
    assert_eq!(visits,1);
}
''')
