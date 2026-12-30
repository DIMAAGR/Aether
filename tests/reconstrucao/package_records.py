"""Validate the module split without importing APKs or running a verifier."""
from hashlib import sha256
import unittest

from .package_fronts import METHOD
from .selecao import PACKAGE, ROOT, pilot


class PackageRecords(unittest.TestCase):
    def owner(self, path):
        target = PACKAGE / path
        self.assertTrue(target.is_file(), f"owner missing: {path}")
        return target.read_text()

    def split(self, name, members, count, methods, tests, revised=None):
        self.assertFalse((PACKAGE / (name + ".rs")).exists(), f"still flat: {name}")
        original = self.owner(name + "/mod.rs")
        front, sep, tail = original.partition("#[cfg(test)]\nmod tests {")
        self.assertTrue(sep)
        self.assertEqual(sha256((sep + tail).encode()).hexdigest(), tests)
        sources = [front]
        for unit, expected in members.items():
            self.assertIn(f"mod {unit};", front)
            code = self.owner(name + "/" + unit + ".rs")
            names = {m[3] for m in METHOD.finditer(code)}
            self.assertTrue(set(expected) <= names, (unit, names))
            sources.append(code)
        # The verifier moved one directory deeper. test_paths checks the actual target.
        revised = revised or {}
        found = [m for code in sources for m in METHOD.finditer(code)]
        for method, digest in revised.items():
            (body,) = [m[2] for m in found if m[3] == method]
            self.assertEqual(sha256(body.encode()).hexdigest(), digest, method)
        bodies = sorted(m[2].replace("../../../../interfaces/cli/inspect/VerifyApk.java",
                                     "../../../interfaces/cli/inspect/VerifyApk.java")
                        for m in found if m[3] not in revised)
        self.assertEqual(len(bodies), count)
        self.assertEqual(sha256("\0".join(bodies).encode()).hexdigest(), methods)
        for code in sources:
            self.assertNotIn("crate::core", code)
        return front

    def test_settings(self):
        front = self.split("settings", {
            "identity": ("framework_time", "core_shell", "from_records", "recorded", "validate_code_path"),
            "listing": ("list", "package_list", "system_row", "system_se_info"),
            "restrictions": ("data_inodes", "state", "time", "user_state", "shell_installed"),
        }, 19, "d360b9be3aa2f1d2ddfa1e41a533a68ed2e0ff97acb292add70694331bece1a8",
           "3501642782f3ee1f2d9d7d2127ba7881248c64cca78e942852155f7885880411")
        for entry in ("pub(crate) mod initial;", "mod signing;", "pub(crate) fn on_component_use("):
            self.assertIn(entry, front)

    def test_initial(self):
        front = self.split("settings/initial", {
            "image": ("parse", "image_entry", "allocate", "image_permissions", "scan"),
            "libraries": ("guest_abi", "select_libraries"),
            "certificates": ("certificate_metadata", "check_external_certificate", "new", "authenticated"),
            "publication": ("files", "updated", "document", "fresh_document"),
        }, 33, "3152cc741e888073ff324ee803ecb4cf37c12c2c11ad33e14b1562508c316e1d",
           "3b86b9056bcbf5521eecc48f345a2c9c840aa7dae367186c81447f20d64d2dd8")
        # The standalone tests and comparison helpers predate the split.
        data = front.encode()
        for marker, size, digest in [
            (b"#[cfg(test)]\nfn app_abi", 410,
             "20193a081991d6c8992ec00bbeb5b9b01bf8f4239f2fc25185a0ada0b6148996"),
            (b"#[cfg(test)]\nfn copied_libraries", 1892,
             "946a1b4302301e045461e8f11f8d4fa68af50ec843e21ecaf8220b9b07496e98"),
            (b"// Reference captures supply", 258,
             "f8b4df0c32bd3b551880cf00cf56055bdb2aafa6bcab43eb985377119926bec6"),
            (b"#[cfg(test)]\npub(crate) fn compare_installation", 5094,
             "4e1f4929a2d0f4766ecf9c8aa4ae2753000d8e40d6aae04c2af3db9eb14ecb96"),
        ]:
            start = data.index(marker)
            self.assertEqual(sha256(data[start:start + size]).hexdigest(), digest)

    def test_signing(self):
        front = self.split("settings/signing", {
            "authentication": ("info", "check", "admitted", "authenticated", "verified_signing_info_from_file"),
            "metadata": ("take", "field", "metadata", "single", "for_device", "one", "proof_of_rotation"),
            "keys": ("install", "package", "signatures", "certificate", "finish"),
        }, 25, "c8b8cc9ef3d69e4776d44494eb10c808e73029008628e5d9d501764484be771c",
           "27a295dc395d7701ba5634281ae9541de2a411155849857fe54e6c22aa64ec40")
        self.assertIn("pub(super) struct Signing", front)
        self.assertIn("pub(super) struct Tables", front)
        self.assertIn("#[cfg(test)]\npub(super) fn compare_signing", front)

    def test_signature(self):
        # 27 original d4638b9f bodies, DIR4 and the shared admission predicate.
        front = self.split("signature", {
            "signers": ("from", "installed", "same", "allow", "may_update", "shares", "serves"),
            "verifier": ("who", "verifier", "drop", "diagnose_file", "verify_snapshot_cached",
                         "verify_bytes", "parse_verified"),
            "cache": ("cache_dir", "open_cache_dir", "format_cache_entry", "read_cached", "write_cached"),
        }, 27, "f135489d30bcb535f830262d25305b02f90e7040bc5d43e9196bd255657d33df",
           "0ac83bb483faee7a505eeff7c520f3ebe023a2fd36ad70ce029e5ee8d3d44f45",
           revised={
               "open_cache_dir": "5c04ffc07ec5aeb607f1dd9a6cf9d98202e99812cb63f006b5043a662a1016c1",
               "creation_is_explicit_and_private": "68ce8d7e130d1a939eab68604f9b40e1908f46a7b3bd2642a9c18e30cea0befc",
           })
        self.assertIn("use crate::subsystems::android::admission::hex as hex_digest;", front)
        self.assertNotIn("fn hex_digest(", self.owner("signature/verifier.rs"))

    def test_restrictions(self):
        body = self.owner("settings/restrictions.rs")
        functions = {m[3]: m[2] for m in METHOD.finditer(body)}
        pilot(r'''
use std::{collections::BTreeMap,io};
type Attributes<'a>=BTreeMap<&'a [u8],(u8,&'a [u8])>;
''' + functions["data_inodes"] + "\n" + functions["time"] + r'''
fn main(){
    let mut row=Attributes::new();
    assert_eq!(data_inodes(&row).unwrap(),None);
    let ce=1_i64.to_be_bytes();let de=257_i64.to_be_bytes();
    row.insert(b"ceDataInode",(8,&ce));
    assert_eq!(data_inodes(&row).unwrap_err().kind(),io::ErrorKind::InvalidData);
    let zero=0_i64.to_be_bytes();let negative=(-7_i64).to_be_bytes();
    for value in [(8,&ce[..]),(8,&zero[..]),(8,&negative[..]),(9,&de[..]),(8,&de[..7])]{
        row.insert(b"deDataInode",value);
        assert_eq!(data_inodes(&row).unwrap_err().kind(),io::ErrorKind::InvalidData);
    }
    row.insert(b"deDataInode",(8,&de));
    assert_eq!(data_inodes(&row).unwrap(),Some([1,257]));
    for value in [(9,&negative[..]),(9,&zero[..]),(8,&de[..]),(9,&de[..7])]{
        row.insert(b"ut",value);
        assert_eq!(time(&row,b"ut").unwrap_err().kind(),io::ErrorKind::InvalidData);
    }
    row.insert(b"ut",(9,&de));
    assert_eq!(time(&row,b"ut").unwrap(),257);
}
''')

    def test_paths(self):
        code = self.owner("signature/verifier.rs")
        edge = "../../../../interfaces/cli/inspect/VerifyApk.java"
        self.assertEqual(code.count(f'include_bytes!("{edge}")'), 1)
        java = (PACKAGE / "signature" / edge).resolve(strict=True)
        self.assertEqual(java, ROOT / "src/interfaces/cli/inspect/VerifyApk.java")
        for name in ("verify_file_with_digest", "verify_for_storage", "verify_for_storage_with_digest"):
            self.assertIn('#[cfg(feature = "keystore")]\npub(crate) fn ' + name + '(', code)
        cache = self.owner("signature/cache.rs")
        for guard in ("test", "not(test)"):
            self.assertIn("#[cfg(" + guard + ")]\n", cache)
        self.assertNotIn("Command::new(", cache)
        self.assertIn("pub fn verify_bytes(", code)
        self.assertIn("pub fn diagnose_file(", code)
