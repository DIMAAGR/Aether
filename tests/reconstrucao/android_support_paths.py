"""Keep account and preference paths relative to the exact home supplied."""
import unittest

from .selecao import ROOT, function, pilot


ANDROID = ROOT / "src/subsystems/android"
PATHS = ROOT / "src/core/constants/paths.rs"


class AndroidSupportPaths(unittest.TestCase):
    def test_paths(self):
        bodies = []
        for path, name in [
            ("facades/accounts/vault/directory.rs", "accounts_dir"),
            ("package/microg/preference.rs", "settings_path"),
        ]:
            source = (ANDROID / path).read_text()
            body = function("fn " + name + source.split("fn " + name, 1)[1], name)
            self.assertIn("crate::core::constants::paths::APPLICATION_SUPPORT", body)
            bodies.append(body)
        pilot(f'''mod core {{ pub mod constants {{
    #[path="{PATHS}"] pub mod paths;
}} }}
use std::path::{{Path, PathBuf}};
use std::os::unix::ffi::OsStrExt;
''' + "\n".join(bodies) + r"""
fn main() {
    for home in [Path::new(""), Path::new("relative home"), Path::new("/tmp/a b/"),
                 Path::new(std::ffi::OsStr::from_bytes(b"/tmp/a\xff"))] {
        let expected = home.join("Library/Application Support/Aether");
        assert_eq!(accounts_dir(home).as_os_str(), expected.join("accounts").as_os_str());
        assert_eq!(settings_path(home).as_os_str(),
                   expected.join("microg-signature-compatibility").as_os_str());
    }
}
""")
