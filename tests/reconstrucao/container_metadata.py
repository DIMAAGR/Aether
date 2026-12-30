"""Exercise the descriptor readers with synthetic receipts and launcher hints."""

import unittest

from .allocations import FRESH_COUNTER
from .container_source import BASE
from .selecao import pilot


class ContainerMetadata(unittest.TestCase):
    def test_readers(self):
        location = (BASE / "location.rs").read_text()
        def reader(name):
            start = location.index(f"fn {name}(")
            return location[start:location.index("\n}", start) + 2]

        pilot(r'''
use std::io;
mod android { pub mod package { pub mod authority {
    #[derive(Default, Debug, PartialEq)]
    pub struct InstallSource {
        pub initiating_package: u8, pub originating_package: u8,
        pub installing_package: u8, pub update_owner_package: u8, pub package_source: u8,
    }
}}}
use android::package::authority::InstallSource;
struct Source { initiating: u8, originating: u8, installing: u8, update_owner: u8, package_source: u8 }
struct Details { install_source: Option<Source> }
struct Receipt { details: Option<Details> }
fn located(name: &str) -> io::Result<u32> {
    if name == "absent" { Err(io::ErrorKind::NotFound.into()) } else { Ok(17) }
}
fn receipt(dir: &u32, name: &str) -> io::Result<Receipt> {
    assert_eq!(*dir, 17);
    if name == "bad" { return Err(io::ErrorKind::InvalidData.into()); }
    assert_ne!(name, "absent");
    Ok(Receipt { details: (name != "legacy").then(|| Details {
        install_source: (name == "ok").then(|| Source {
            initiating: 1, originating: 2, installing: 3, update_owner: 4, package_source: 5
        })
    }) })
}
type AdmittedApp = &'static [u8];
fn checked_directory(app: AdmittedApp) -> io::Result<AdmittedApp> {
    if app == b"unavailable.app" { Err(io::ErrorKind::PermissionDenied.into()) } else { Ok(app) }
}
mod files {
    pub fn read_object(dir: &&[u8], key: &[u8], size: usize) -> std::io::Result<(Vec<u8>, ())> {
        assert_eq!(key, b"launcher-name");
        assert_eq!(size, 255);
        if dir.is_empty() { return Err(std::io::ErrorKind::NotFound.into()); }
        Ok((dir.to_vec(), ()))
    }
}
''' + reader("install_source") + "\n" + reader("launcher_name") + r'''
fn main() {
    for pkg in ["absent", "bad", "legacy", "empty"] {
        assert_eq!(install_source(pkg), InstallSource::default());
    }
    assert_eq!(install_source("ok"), InstallSource {
        initiating_package: 1, originating_package: 2, installing_package: 3,
        update_owner_package: 4, package_source: 5
    });
    for hint in [b"".as_slice(), b"unavailable.app", b".hidden.app", b"x/y.app",
                 b"bad\xff.app", b"app.txt"] {
        assert_eq!(launcher_name(hint), None);
    }
    assert_eq!(launcher_name(b"A B.app").as_deref(), Some("A B.app"));
}
''')

    def test_borrow_package(self):
        source = (BASE / "mod.rs").read_text()
        start = source.index("    let name =", source.index("fn install_received("))
        selection = source[start:source.index(";", start) + 1]
        pilot(FRESH_COUNTER + r'''
struct Inventory { manifest: Manifest }
struct Manifest { package: String }
fn main() {
    let inventory = Inventory { manifest: Manifest { package: String::from("org.example.app") } };
    let before = FRESH.load(Relaxed);
''' + selection + r'''
    assert_eq!(name, "org.example.app");
    assert_eq!(FRESH.load(Relaxed), before);
    assert_eq!(name.as_ptr(), inventory.manifest.package.as_ptr());
}
''')
