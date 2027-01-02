"""AET-247/249. Common owners, with the original tests in their original modules."""
import hashlib
import re
import unittest

from .selecao import ROOT


ANDROID = ROOT / "src/subsystems/android"


class VariantOwners(unittest.TestCase):
    def check_units(self, name, children, size, digest):
        path = ANDROID / name
        front = path.with_suffix(".rs").read_text()
        self.assertFalse((path / "mod.rs").exists())
        tests = re.search(r"#\[cfg\(test\)\]\n(?:pub\(super\) )?mod tests \{", front)
        self.assertIsNotNone(tests)
        # Only the prefix shared by both original fixtures is a portable oracle.
        frozen = front[tests.start():].encode()[:size]
        self.assertEqual(hashlib.sha256(frozen).hexdigest(), digest)
        clean = front[:tests.start()]
        for child, methods in children.items():
            self.assertTrue(f"mod {child};" in clean, (name, child))
            source = (path / (child + ".rs")).read_text()
            self.assertNotIn("#[test]", source)
            for method in methods.split():
                symbol = r"\bfn " + method + r"\b"
                self.assertRegex(source, symbol)
                self.assertNotRegex(clean, symbol)
        return clean

    def test_others(self):
        self.check_units("package/authority/others", {
            "admission": "unknown admit everyone seen other",
            "listing": "installed_list",
        }, 12185, "7cb4ccc84ce4289f5e8ab659db8e4e18f99e7550828551ff469a2e863e7c52d0")

    def test_microg(self):
        front = self.check_units("package/microg", {
            "preference": "settings_path load_enabled save_enabled",
        }, 3811, "7d036f0ee7f7ec9c24aec283aae0e8c778ab642763f6ef0d3e4416967eb77de3")
        self.assertIn("pub use preference::", front)
        self.assertIn("fn is_play_store(", front)

    def test_app_info(self):
        front = self.check_units("package/app_info", {
            "identity": "code_path base64_url default_se_info",
            "attributes": "class_name component_process sdk_level valid_process_name",
            "declarations": "parse_declarations parse_with_libraries parse_declarations_with_libraries",
            "projection": "application image_info target_sdk split_names install",
        }, 17651, "e9e1e015a072328708fcdf97a9c54cdb38cc5b8b209b058bd7128621d9b85803")
        self.assertIn('#[path = "launcher.rs"]\nmod launcher;', front)

    def test_launcher(self):
        front = self.check_units("package/launcher", {
            "eligibility": "check_activity check_asked check_attributes label",
        }, 4757, "b3704721561d6e358c05934b906d8b58f1c286c354cf2fdc229b369f192e9d83")
        self.assertIn('#[path = "launcher/eligibility.rs"]\nmod eligibility;', front)
        self.assertIn("fn check_alias(", front)
        self.assertIn("fn project(", front)

    def test_manifest(self):
        front = self.check_units("package/manifest", {
            "libraries": "library_name requested_java_libraries provided_java_library_names",
            "filters": "accepted accepts",
            "parser": "parse parse_platform parse_as with_provider alias_pair",
            "product": "review_product_apk",
        }, 62664, "7be0475c3bdeefef89e975e0af5ad0e949e517561fc0e06d8fe14a698b143220")
        self.assertIn('#[cfg(all(test, feature = "keystore"))]\nmod product;', front)
        self.assertIn("fn resolve_components(", front)

    def test_session_text(self):
        front = (ANDROID / "activity/authority/package_installer.rs").read_text()
        protocol = (ANDROID / "activity/authority/package_installer/protocol.rs").read_text()
        body = front.split("    fn write_info(", 1)[1].split("\n    }", 1)[0]
        self.assertEqual(body.count("reply.nullable_string("), 5)
        self.assertIn("reply.nullable_string(None);", body)
        # Require the original field order, null host path and all non-text markers.
        original = body.replace("reply.nullable_string(", "write_nullable_string(reply, ")
        self.assertEqual(hashlib.sha256(original.encode()).hexdigest(),
                         "9430386b1061e76c22ed58c69b3c6ca8461c124d5d143c81a8592529007a3ecb")
        self.assertIn("#[cfg(test)]\npub(super) fn write_nullable_string(", protocol)
        self.assertEqual(front.count("write_nullable_string("), 9)

    def test_installer(self):
        front = self.check_units("activity/authority/package_installer", {
            "eligibility": "silent_update_eligible",
            "protocol": "status_fill_intent question_fill_intent read_preapproval_details",
            "staging": "validate_split_name validate_split_set write_source_metadata",
            "installer": "package_installer_call answer_installer",
        }, 5546, "96a4a01170f0468824c9b5f8edb01acc12872335a6205ff82c565a0b5cf1bd2b")
        protocol = (ANDROID / "activity/authority/package_installer/protocol.rs").read_text()
        uri = protocol.split("pub(super) struct PlainUri {", 1)[1].split("\n}", 1)[0]
        self.assertIn("pub(super) text: String,", uri)
        self.assertNotRegex(uri, r"pub\S* (class|kind):")
        self.assertIn("mod completion;", front)
        self.assertIn("fn answer_session(", front)
        self.assertIn("fn commit_session(", front)
