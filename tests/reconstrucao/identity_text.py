"""R247-IDT. One rule for digest text and one for the package name of a container."""
import re
import unittest

from .manifest_cost import receipt
from .shared_hex import hex_functions
from .selecao import PACKAGE, ROOT, function, pilot

SRC = ROOT / "src"
ADMISSION = PACKAGE.parent / "admission/digest.rs"
IDENTITY = SRC / "core/foundation/identity.rs"
CONTAINER = SRC / "subsystems/environment/manifest.rs"
NIBBLE = re.compile(r"b'a'\s*\.\.=\s*b'f'")


def production(path):
    return path.read_text().split("\n#[cfg(test)]")[0]


def reader(body):
    """The real container manifest reader with the real admission rules."""
    env = CONTAINER.parent
    codec = (SRC / "shared/codecs/json.rs").read_text().split("#[cfg(test)]")[0]
    codec = codec.replace('#[cfg(any(test, feature = "keystore"))]', "")
    admission = production(ADMISSION) + "\n" + hex_functions()
    names = [n for n in ("java_name", "package_name", "split_name", "split_file", "hex_text", "hex")
             if f"fn {n}(" in admission]
    container = (env / "container.rs").read_text()
    errors = container[container.index("#[derive(Clone, Copy, Debug, PartialEq, Eq)]"):
                       container.index("impl fmt::Display for Failure")]
    rules = "\n".join(function(admission, n) for n in names).replace("pub(super)", "pub(crate)")
    pilot("mod shared{pub mod codecs{pub mod json{\n" + codec.replace('#[cfg(feature = "keystore")]', "")
          + "\n}}}\nmod subsystems{pub mod android{pub mod admission{\n" + rules
          + "\n}}}\nmod container{\n" + errors + "\n}\nmod manifest{\n"
          + production(CONTAINER).replace('#[cfg(feature = "keystore")]', "")
          + "\n}\nuse manifest::*;use subsystems::android::admission::*;\n" + body)


class IdentityText(unittest.TestCase):
    def test_container_consumers(self):
        app = SRC / "core/app"
        visual = app / "activity/visual"
        for name, count in {"container/location": 4, "container/removal": 1,
                            "container/publication": 1, "administration": 1,
                            "pending": 1, "installation_identity": 1}.items():
            source = production(visual / (name + ".rs"))
            self.assertEqual(source.count("container_package("), count, name)
            self.assertNotRegex(source, r"len\(\)\s*(?:<=|>)\s*230\b")
        self.assertIn("manifest.package.len() > crate::environment::PACKAGE_LIMIT",
                      production(app / "admission_check.rs"))
        checked = function((visual / "administration.rs").read_text(), "checked")
        pending = function((visual / "pending.rs").read_text(), "pending_package")
        reader("use std::io::{self, ErrorKind};\nmod environment {pub use crate::manifest::*;}\n"
               + "mod admission_check {pub fn reserved_install_package(p:&str)->bool{p==\"org.reserved\"}}\n"
               + checked.replace("pub(super) ", "") + "\n" + pending + r"""
fn main(){
    let at = format!("a.{}", "b".repeat(228));
    let over = format!("{at}b");
    for name in [at.as_str(), &over, "", "single", "a..b", "org.reserved"] {
        let ok = name == at || name == "org.reserved";
        assert_eq!(checked(name).is_ok(),ok);
        assert_eq!(pending_package(name), ok && name != "org.reserved");
        if !ok {assert_eq!(checked(name).unwrap_err().kind(),ErrorKind::InvalidInput);}
    }
}
""")

    def test_one_digest_rule(self):
        units = {path: len(NIBBLE.findall(production(path))) for path in (
            ADMISSION, IDENTITY, CONTAINER, PACKAGE / "signature/verifier.rs",
            SRC / "core/services/configuration.rs",
            SRC / "core/app/activity/visual/installation_identity.rs")}
        self.assertEqual(sum(units.values()), 0, units)
        self.assertEqual(len(NIBBLE.findall(hex_functions())), 1)
        reader(r"""
fn main(){
    let good="0123456789abcdef".repeat(4);
    let changed=|at:usize,c:&str|{let mut s=good.clone();s.replace_range(at..at+1,c);s};
    let mut table=vec![(good.clone(),true),("a".repeat(64),true),("9".repeat(64),true),
        (String::new(),false),("a".repeat(63),false),("a".repeat(65),false),("a".repeat(32),false),
        (good.to_uppercase(),false),("é".repeat(32),false)];
    for bad in ["A","F","g","G","/",":","`"," ","\n","\0"]{
        for at in [0,31,63]{table.push((changed(at,bad),false))}
    }
    for (text,valid) in table{assert_eq!(hex(&text),valid,"{text:?}");}
    for length in [0,31,32,33]{assert_eq!(hex_text(&"b".repeat(length),32),length==32);}
    assert!(!hex_text(&"B".repeat(32),32));
}
""")

    def test_container_package_boundary(self):
        at = "a." + "b" * 228
        over = at + "b"
        whole = {n: receipt(1).replace("com.test", n) for n in (at, over, "single", "a..b")}
        source = {n: receipt(2, install_source=dict(initiating=n, originating=None, installing=None,
                                                    update_owner=None, package_source=0))
                  for n in (at, over, "single", "a..b")}
        cases = ",".join(f'(r#"{n}"#,r####"{whole[n]}"####,r####"{source[n]}"####)' for n in whole)
        reader("fn main(){\nlet over=" + f'"{over}";' + "for (name,whole,source) in [" + cases + r"""]{
        let valid=container_package(name);
        assert_eq!(valid,name.len()==PACKAGE_LIMIT,"{name}");
        assert_eq!(Manifest::parse(whole.as_bytes()).is_ok(),valid,"{name}");
        let read=Manifest::parse(source.as_bytes());
        assert_eq!(read.is_ok(),valid,"{name}");
    }
    assert_eq!((PACKAGE_LIMIT,over.len()),(230,231));
    // The Android rule alone still accepts the longer name.
    assert!(subsystems::android::admission::package_name(over));
}
""")


if __name__ == "__main__":
    unittest.main()
