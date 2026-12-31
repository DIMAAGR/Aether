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
        revised = revised or {}
        found = [m for code in sources for m in METHOD.finditer(code)]
        for method, digest in revised.items():
            (body,) = [m[2] for m in found if m[3] == method]
            if name == "signature" and method == "verifier":
                # Require the new call and compare everything else to the original digest.
                opened = "crate::platforms::private_files::open_directory_nofollow(&scratch.0)?"
                self.assertEqual(body.count(opened), 1)
                body = body.replace(opened, """File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(&scratch.0)?""", 1)
            self.assertEqual(sha256(body.encode()).hexdigest(), digest, method)
        bodies = sorted(m[2] for m in found if m[3] not in revised)
        self.assertEqual(len(bodies), count)
        self.assertEqual(sha256("\0".join(bodies).encode()).hexdigest(), methods)
        # Only the reviewed imports of constants belong in these package modules.
        expected = {
            ("settings", "mod"): ["android::identity::SHELL_PACKAGE"],
            ("settings", "identity"): ["android::apk::{ARM64_ABI, FRAMEWORK_RES_APK}"],
            ("settings", "listing"): ["android::storage as storage_paths"],
            ("settings/initial", "image"): [
                "android::apk::{ARM64_ABI, FRAMEWORK_RES_APK}",
                "android::identity::{ FUSED_LOCATION_PACKAGE, SETTINGS_PACKAGE, SHELL_PACKAGE, "
                "SHELL_SHARED_USER, SYSTEM_SHARED_USER, }",
                "android::identity::{SHELL_UID, SYSTEM_UID}",
                "profile as profile_paths",
            ],
            ("settings/initial", "libraries"): ["android::apk::ARM64_ABI"],
            ("settings/initial", "publication"): [
                "android::identity::{SHELL_SHARED_USER, SYSTEM_SHARED_USER}",
                "android::identity::{SHELL_UID, SYSTEM_UID}",
            ],
            ("settings/signing", "authentication"): ["units::MIB"],
            ("signature", "mod"): ["units::KIB"],
            ("signature", "verifier"): ["units::MIB"],
        }
        for unit, code in zip(["mod", *members], sources, strict=True):
            remaining = " ".join(code.split())
            for item in expected.get((name, unit), []):
                statement = f"use crate::core::constants::{item};"
                self.assertEqual(remaining.count(statement), 1, unit)
                remaining = remaining.replace(statement, "")
            self.assertNotIn("crate::core", remaining)
        return front

    def test_settings(self):
        front = self.split("settings", {
            "identity": ("framework_time", "core_shell", "from_records", "recorded", "validate_code_path"),
            "listing": ("list", "package_list", "system_row", "system_se_info"),
            "restrictions": ("data_inodes", "state", "time", "user_state", "shell_installed"),
        }, 16, "b2e3fc818cdbe91b17fd4a26db1caf5b6ab7b959c6ba62bb53266985417ed21a",
           "3501642782f3ee1f2d9d7d2127ba7881248c64cca78e942852155f7885880411",
           revised={
               "framework_time": "0169746a07efe4a6b93bdaed3b45df9289cbf57d3f7320fa3275980256e5a0e1",
               "from_records": "04ff4843541a6e6be4858014af62dc689673a1a834cda698d4ef3f3bc784e5fb",
               "system_row": "46c492ba5327d1a2426cb4601c9fe95d4bb6e9b84dce76935527ef134a3aae82",
           })
        for entry in ("pub(crate) mod initial;", "mod signing;", "pub(crate) fn on_component_use("):
            self.assertIn(entry, front)

    def test_initial(self):
        front = self.split("settings/initial", {
            "image": ("parse", "image_entry", "allocate", "image_permissions", "scan"),
            "libraries": ("guest_abi", "select_libraries"),
            "certificates": ("certificate_metadata", "check_external_certificate", "new", "authenticated"),
            "publication": ("files", "updated", "document", "fresh_document"),
        }, 28, "44b50d54e753b64e265f96877620853d154463b0469d40ad69922fcb719f5f6c",
           "3b86b9056bcbf5521eecc48f345a2c9c840aa7dae367186c81447f20d64d2dd8",
           revised={
               "parse": "47d46fd31c3b62bb91edc7481fc2e0a98cc7083ce075e3d358a94f07d12ef6aa",
               "image_entry": "f7e2d4051e3e1df56e0ae4beb23f246fd447a28cfaf9e8c444d1d622fb61f8be",
               "allocate": "3a13b8c61b7b9b1659d16d688f845c2f4dbd510cd1ff33fb03753b744ab28444",
               "guest_abi": "6f8a09635683a88288cbdf65397624232d7e76716f96cea17df0b0a1d68d258f",
               "document": "09d44b7b424637e56e529e92c84900aff3967f4161d483abc730c47585b62437",
           })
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
        }, 24, "c969ea73d7bd7e090a0dd9420e61c9d34eb03bbbffb7586af40239192927d6d0",
           "27a295dc395d7701ba5634281ae9541de2a411155849857fe54e6c22aa64ec40",
           revised={
               "verified_signing_info_from_file": "b3718066af5b56965ea978c2d5f3efad31d76d5e23360a549842bf15bd669267",
           })
        self.assertIn("pub(super) struct Signing", front)
        self.assertIn("pub(super) struct Tables", front)
        self.assertIn("#[cfg(test)]\npub(super) fn compare_signing", front)

    def test_signature(self):
        # e14fcdaa's 24 unchanged bodies minus only the unused verify_for_storage.
        front = self.split("signature", {
            "signers": ("from", "installed", "same", "allow", "may_update", "shares", "serves"),
            "verifier": ("who", "verifier", "drop", "diagnose_file", "verify_snapshot_cached",
                         "verify_bytes", "parse_verified"),
            "cache": ("cache_dir", "open_cache_dir", "format_cache_entry", "read_cached", "write_cached"),
        }, 23, "f864203690b58c172c446e788564e4faf5101fb2193db7d703cdd6385a636374",
           "0ac83bb483faee7a505eeff7c520f3ebe023a2fd36ad70ce029e5ee8d3d44f45",
           revised={
               "open_cache_dir": "5c04ffc07ec5aeb607f1dd9a6cf9d98202e99812cb63f006b5043a662a1016c1",
               "creation_is_explicit_and_private": "68ce8d7e130d1a939eab68604f9b40e1908f46a7b3bd2642a9c18e30cea0befc",
               # Both reads now use the host path opener. test_paths pins the Java source.
               "verifier": "9a566823f1759ded7a0e88ac67089bfbccf614fc33c22837a59ae31cde1bcf29",
               "diagnose_file": "277fd4529c435f9a8ba44150674743ec01c8850f86970cfbbd3c0d8dd509f3fe",
               "verify_file_with_digest": "f4f376647fd674cebd78c3ea77a50637b6abc8f8f33c5c4a387d8d5073457934",
           })
        self.assertIn("use crate::subsystems::android::admission::hex as hex_digest;", front)
        self.assertIn("const CACHE_ENTRY_LIMIT: usize = 16 * KIB as usize;", front)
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
        edge = "VerifyApk.java"
        self.assertEqual(code.count(f'include_bytes!("{edge}")'), 1)
        java = (PACKAGE / "signature" / edge).resolve(strict=True)
        self.assertEqual(java, ROOT / "src/subsystems/android/package/signature/VerifyApk.java")
        self.assertEqual(sha256(java.read_bytes()).hexdigest(),
                         "fb7ef8cd54f707e4ab60c35608e754a9e9ebe2665dc83c9232d2fbb6b98fd3c7")
        for name in ("verify_file_with_digest", "verify_for_storage_with_digest"):
            self.assertIn('#[cfg(feature = "keystore")]\npub(crate) fn ' + name + '(', code)
        facade = self.owner("signature/mod.rs")
        for source in (code, facade):
            self.assertNotRegex(source, r"\bverify_for_storage\b")
        self.assertIn('#[cfg(feature = "keystore")]\npub(crate) use verifier::'
                      '{verify_file_with_digest, verify_for_storage_with_digest};', facade)
        for path, args in (
            ("core/app/activity/visual/container/approval.rs", "&bytes, &inventory.sha256"),
            ("core/app/activity/visual/launch.rs", "bytes, digest"),
            ("subsystems/android/activity/authority/package_installer/staging.rs", "bytes, digest"),
        ):
            source = (ROOT / "src" / path).read_text()
            self.assertEqual(source.count(f"signature::verify_for_storage_with_digest({args})"), 1, path)
            self.assertNotRegex(source, r"\bverify_for_storage\b")
        cache = self.owner("signature/cache.rs")
        for guard in ("test", "not(test)"):
            self.assertIn("#[cfg(" + guard + ")]\n", cache)
        self.assertNotIn("Command::new(", cache)
        self.assertIn("pub fn verify_bytes(", code)
        self.assertIn("pub fn diagnose_file(", code)
