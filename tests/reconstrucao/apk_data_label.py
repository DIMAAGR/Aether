"""Keep the installer and the package cache on the same admitted APK label."""
import unittest

from .constant_modules import pilot
from .selecao import ROOT


class ApkDataLabel(unittest.TestCase):
    def test_label(self):
        layout = (ROOT / "src/subsystems/android/installd/layout.rs").read_text()
        cache = (ROOT / "src/core/app/activity/package_cache/code.rs").read_text()
        for source in (layout, cache):
            with self.subTest(layout=source is layout):
                self.assertIn("use crate::core::constants::android::storage as storage_paths;", source)
                self.assertEqual(source.count("storage_paths::APK_DATA"), 1)
        row = layout[layout.index("const APP: Row"):].split(";", 1)[0] + ";"
        identity = cache[cache.index("let identity = |mode| Identity {"):].split(";", 1)[0] + ";"
        pilot(r"""
use crate::core::constants::android::identity::SYSTEM_UID as SYSTEM;
use crate::core::constants::android::storage as storage_paths;
type Row = (&'static str, u32, u32, u32, &'static str);
struct Identity { uid: u32, gid: u32, mode: u32, label: String }
""" + row + "\nfn main() {\n" + identity + r"""
    assert_eq!(APP, ("app", 1000, 1000, 0o771, "u:object_r:apk_data_file:s0"));
    for mode in [0o771, 0o755, 0o644] {
        let entry = identity(mode);
        assert_eq!((entry.uid, entry.gid, entry.mode, entry.label.as_str()),
                   (1000, 1000, mode, "u:object_r:apk_data_file:s0"));
    }
}
""")
