"""Compare the compiled Core attributes to the pre-d762221c package declarations."""
import hashlib
import re
import unittest

from .selecao import PACKAGE, ROOT, pilot


MANIFEST = ROOT / "src/core/constants/android/manifest.rs"


class ManifestAttributes(unittest.TestCase):
    def check(self, name, count, digest):
        source = (PACKAGE / (name + ".rs")).read_text().split("#[cfg(test)]\nmod tests")[0]
        self.assertNotIn("fn attr(", source)
        blocks = re.findall(r"(?m)^.*?use crate::core::constants::android::manifest::([^;]+);",
                            source)
        names = [key for block in blocks for key in re.findall(r"\b[A-Z][A-Z_0-9]*\b", block)]
        names += re.findall(r"(?<!use )crate::core::constants::android::manifest::([A-Z_0-9]+)",
                            source)
        self.assertEqual(len(names), count)
        self.assertEqual(len(set(names)), count)
        fields = re.findall(r'\bconst\s+(\w+)\s*:\s*AndroidAttr\s*=\s*'
                            r'attr\(\s*"([^"]+)",\s*(0x[\da-f_]+)\s*,?\s*\)',
                            MANIFEST.read_text())
        used = [(key, text, int(value, 0)) for key, text, value in fields if key in names]
        self.assertEqual(sorted(key for key, _, _ in used), sorted(names))
        # Sorted XML name and decimal resource ID pairs from d762221c^, including
        # app_info's two inline attributes required and persistentWhenFeatureAvailable.
        pairs = sorted((text, value) for _, text, value in used)
        raw = "\n".join(f"{text} {value}" for text, value in pairs)
        self.assertEqual(hashlib.sha256(raw.encode()).hexdigest(), digest)
        checks = "\n".join(
            f'assert_eq!((manifest::{key}.name, manifest::{key}.id), ("{text}", {value}));'
            for key, text, value in used)
        pilot(f'#[path="{MANIFEST}"] mod manifest;\nfn main() {{ {checks} }}')

    def test_app(self):
        self.check("app_info", 81, "aa8432075f6bf7b10b07b4e214fd5e888957ca110b102bc042d233504112e242")

    def test_authenticator(self):
        self.check("authenticator", 6, "405690ef84171302103c9b0c862980e6b8eadd24489fbdf4e4f134a19cdc095a")
