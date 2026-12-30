"""Exercise generation metadata using the production receipt writer and reader."""
import unittest

from .container_source import BASE
from .manifest_cost import manifest_support
from .selecao import pilot


class PublicationRecord(unittest.TestCase):
    def test_shared_writer(self):
        text = (BASE / "publication.rs").read_text()
        self.assertEqual(text.count("Manifest::installed("), 1)
        for caller in ("write_update", "publish_with_options"):
            body = text.split(f"fn {caller}(", 1)[1].split("\n}", 1)[0]
            self.assertEqual(body.count("apks.record("), 1, caller)
        def method(name):
            begin = text.index(f"    fn {name}(")
            return text[begin:text.index("\n    }", begin) + 6]

        pilot(manifest_support() + r'''
use std::io::{self, ErrorKind};
type Lineage = Vec<(String, u32)>;
struct Info { package: String, version_name: Option<String>, version_code: Option<i64> }
struct Inventory { manifest: Info, sha256: String }
impl Inventory { fn abis(&self) -> Vec<&str> { vec!["x86_64"] } }
struct Split { name: String, digest: String }
struct Part { split: Split, abis: Vec<String> }
struct Apks<'a> { inventory: &'a Inventory, splits: &'a [Part] }
impl Apks<'_> {
''' + "\n".join(method(n) for n in ("listed", "abis", "record")) + r'''
}
fn main() {
    let mut inventory = Inventory { manifest: Info {
        package: "com.test".into(), version_name: None, version_code: None,
    }, sha256: "a".repeat(64) };
    let first = Apks { inventory: &inventory, splits: &[] };
    let instance = "b".repeat(32);
    let wire = first.record(FIRST_BASE, instance.clone(), 1, 42, (vec![], vec![]), None).unwrap();
    let initial = Manifest::parse(wire.as_bytes()).unwrap();
    assert_eq!(initial.base, FIRST_BASE);
    assert_eq!(initial.sha256, inventory.sha256);
    let old = initial.details.unwrap();
    assert_eq!((&old.instance, old.generation, old.installed_at), (&instance, 1, 42));
    assert_eq!(old.version_code, 0);
    assert!(old.install_source.is_none() && old.splits.is_empty());
    assert_eq!(first.record(FIRST_BASE, instance.clone(), 0, 42, (vec![],vec![]), None)
        .unwrap_err().kind(), ErrorKind::InvalidInput);
    inventory.manifest.version_code = Some(7);
    inventory.manifest.version_name = Some("β".into());
    let mut parts: Vec<_> = ["zeta", "alpha"].into_iter().map(|name| Part {
        split: Split { name: name.into(), digest: "c".repeat(64) },
        abis: vec!["arm64-v8a".into(), "x86_64".into()],
    }).collect();
    let unordered = Apks { inventory: &inventory, splits: &parts };
    assert_eq!(unordered.record("package/2/base.apk", instance.clone(), 2, 42,
                                (vec![], vec![]), None).unwrap_err().kind(),
               ErrorKind::InvalidInput);
    parts.swap(0, 1);
    let next = Apks { inventory: &inventory, splits: &parts };
    let source = ManifestInstallSource {
        initiating: None, originating: None, installing: Some("com.store".into()),
        update_owner: Some("com.store".into()), package_source: 1,
    };
    let identity = (vec!["d".repeat(64)], vec![("e".repeat(64),1)]);
    let wire = next.record("package/2/base.apk", old.instance, 2, old.installed_at,
                           identity.clone(), Some(source.clone())).unwrap();
    let updated = Manifest::parse(wire.as_bytes()).unwrap();
    assert_eq!(updated.base, "package/2/base.apk");
    assert_eq!(updated.package, "com.test");
    let d = updated.details.unwrap();
    assert_eq!((d.instance, d.generation, d.installed_at), (instance, 2, 42));
    assert_eq!((d.version_code, d.version_name.as_deref()), (7, Some("β")));
    assert_eq!((d.signers, d.lineage), identity);
    assert_eq!(d.install_source, Some(source));
    assert_eq!(d.abis, ["arm64-v8a", "x86_64"]);
    assert_eq!(d.splits, next.listed());
}
''')
