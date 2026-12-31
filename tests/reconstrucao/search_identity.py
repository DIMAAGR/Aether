"""Check the application UID gate before the package ownership lookup."""
import unittest

from .constant_modules import pilot
from .package_fronts import METHOD
from .selecao import PACKAGE


class SearchIdentity(unittest.TestCase):
    def test_range(self):
        root = PACKAGE / "authority"
        source = (root / "components.rs").read_text()
        (method,) = [m[2] for m in METHOD.finditer(source) if m[3] == "own_searchability"]
        self.assertIn("!APPLICATION_UIDS.contains(&uid)", method)
        binding = "use crate::core::constants::android::identity::{APPLICATION_UIDS, FIRST_APPLICATION_UID};"
        self.assertIn(binding, (root / "mod.rs").read_text())
        pilot(binding + r"""
use std::{cell::Cell, io};
use crate::core::constants::android::{binder, identity, permission, storage};
#[derive(Debug, PartialEq)]
enum SearchLookup { Unknown, Found }
struct Search;
impl Search {
    fn lookup(&self, _: &Manifest, _: &str) -> SearchLookup { SearchLookup::Found }
}
struct Declared { search: Option<Search> }
struct Manifest { declared: Declared }
struct Installed { manifest: Manifest }
struct PackageAuthority(Cell<u32>);
impl PackageAuthority {
    fn own(&self, _: u32, name: &str) -> Result<Installed, ()> {
        self.0.set(self.0.get()+1);
        if name != "dev.own" { return Err(()); }
        Ok(Installed { manifest: Manifest { declared: Declared { search: None } } })
    }
""" + method + r"""
}
fn main() {
    assert_eq!(FIRST_APPLICATION_UID, 10_000);
    assert_eq!(identity::LAST_APPLICATION_UID, 19_999);
    assert_eq!(APPLICATION_UIDS, 10_000..=19_999);
    assert_eq!(binder::TYPE_HANDLE, 0x7368_2a85);
    assert_eq!(permission::INTERACT_ACROSS_USERS, "android.permission.INTERACT_ACROSS_USERS");
    assert_eq!(storage::SYSTEM_DATA_DIR, "/data/system");
    let authority = PackageAuthority(Cell::new(0));
    for uid in [0, 9_999, 20_000, 110_000, u32::MAX] {
        assert_eq!(authority.own_searchability(uid, "dev.own", "Main").unwrap_err().kind(),
                   io::ErrorKind::PermissionDenied);
    }
    assert_eq!(authority.0.get(), 0);
    for uid in [10_000, 19_999] {
        assert_eq!(authority.own_searchability(uid, "dev.own", "Main").unwrap(), SearchLookup::Unknown);
        assert_eq!(authority.own_searchability(uid, "dev.other", "Main").unwrap_err().kind(),
                   io::ErrorKind::PermissionDenied);
    }
    assert_eq!(authority.0.get(), 4);
}
""")
