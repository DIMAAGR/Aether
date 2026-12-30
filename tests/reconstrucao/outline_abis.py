"""Count ABI projection allocations on a synthetic, already parsed ZIP index."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import PACKAGE, function


class OutlineAbis(unittest.TestCase):
    def test_distinct_names(self):
        inventory = (PACKAGE / "inspection/inventory.rs").read_text()
        outline = function(inventory, "outline")
        projection = outline[outline.index("    let mut abis"):outline.index("    Ok(Outline")]
        fields = outline.split("    Ok(Outline {")[1].split("})")[0]
        native = function((PACKAGE / "inventory.rs").read_text(), "native_abi")
        pilot(METER + r"""
mod model {
struct Entry { name: String }
struct Archive(Vec<Entry>);
impl Archive {
    fn entries(&self) -> &[Entry] { &self.0 }
}
struct Outline { sha256: String, manifest: (), abis: Vec<String> }
""" + native + r"""
fn summarize(archive: &Archive) -> Outline {
    let manifest = ();
    let digest = "";
""" + projection + "\n    Outline {" + fields + r"""
    }
}
pub fn run() {
    let mut archive = Archive(vec![]);
    for name in ["lib/x/not.so/a", "lib/name", "assets/x.so", "lib/x/y.txt"] {
        archive.0.push(Entry { name:name.to_owned() });
    }
    assert!(summarize(&archive).abis.is_empty());
    archive.0.push(Entry { name:"lib/x86/one.so".into() });
    let (one,cost) = super::measured(||summarize(&archive));
    assert_eq!(one.abis,["x86"]);
    for i in 0..96 {
        let abi = ["unknown", "x86", "arm64-v8a"][i%3];
        archive.0.push(Entry { name:format!("lib/{abi}/lib{i}.so") });
    }
    let (many,alloc) = super::measured(||summarize(&archive));
    drop(archive);
    assert_eq!(many.abis,["arm64-v8a","unknown","x86"]);
    println!("single={cost:?} repeated={alloc:?} capacity={}",many.abis.capacity());
    assert!(alloc.0 <= 5);
    assert!(many.abis.capacity() <= 4);
}
}
fn main() { model::run(); }
""")
