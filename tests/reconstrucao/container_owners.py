"""AET-247. Keep publication and silent admission subordinate to the facade."""
from hashlib import sha256
import unittest

from .container_source import BASE, FACADE
from .selecao import function, pilot
from .update_identity import decision

class ContainerOwners(unittest.TestCase):
    def test_owners(self):
        self.assertFalse(BASE.with_suffix(".rs").exists())
        parent = FACADE.read_text()
        tail = parent[parent.index("#[cfg(test)]\nmod tests {"):]
        control = parent[parent.index("#[cfg(test)]\nfn publish("):parent.index("fn installed_signers(")]
        self.assertEqual(sha256(tail.encode()).hexdigest(),
                         "ebd3c71e43a7063ea67157427ffda34638082d6373e70c9cd1777c389d11141b")
        self.assertEqual(sha256(control.encode()).hexdigest(),
                         "fcf238d11ef7f17df7c8171d53e9a48b17de7f58a6078d89d6dff8b5e6bca56c")
        # RCV1-2 changed recovery. RCV3 isolates concurrent fixture roots.
        # All other bytes, including the four original staging tests, stay
        # pinned to the corresponding regions of 722fc880.
        transaction = (BASE / "transaction.rs").read_bytes()
        start = transaction.index(b"pub(super) fn recover(")
        end = transaction.index(b"\n}", start) + 2
        fixture = transaction.index(b"    fn fixture(")
        probe = transaction.index(b"    fn concurrent_fixtures_have_distinct_roots(")
        resume = transaction.index(b"\n    }", probe) + 6
        kept = transaction[:start] + transaction[end:fixture] + transaction[resume:]
        self.assertEqual(sha256(kept).hexdigest(),
                         "356cc0c83c1603a3b7c11537934053107d535d3e3ac91b9d6bf74aff68dd5d4a")
        self.assertEqual(sha256(transaction[fixture:resume]).hexdigest(),
                         "9ca60681b7a1ddbe6c590887fa0248e05d3dfd22e4e3a27c0cfef821f1d32504")
        self.assertEqual(sha256(transaction[start:end]).hexdigest(),
                         "9092dfa7b94446a485485719179b32375d102eb19773aace6de068377d20f0f1")
        for fn in ("invalid", "random", "install_received", "install_confirmed", "install_with_options"):
            self.assertEqual(parent.count(f"fn {fn}("), 1)
        for module in ("approval", "publication", "removal", "location", "inventory", "transaction"):
            self.assertEqual(parent.count(f"mod {module};"), 1, module)

    def test_admission(self):
        pilot(decision() + r'''
fn main(){
    for mode in ["same-signer","same-older","same-unsigned"] {
        assert!(matches!(invoke(mode), Ok(Outcome::Incompatible(_))),"{mode} {:?}",trace());
        stopped();
    }
    ok(invoke("same-ok"));
    assert_eq!(count("remember"),1);
    assert_eq!(count("publish"),0);
    assert_eq!(count("unlock"),1);
}
''')
        self.owns("approval", "preview_install existing_for_preview silent_update_from_store")
        self.owns("publication", "write_update update_in_place publish_with_options publish_silent")

    def test_readers(self):
        self.owns("inventory", "list_containers installed_now container_states verify_admitted read_admitted")
        self.owns("location", "root locate share hold_current remember from_path install_source launcher_name")
        self.owns("removal", "remove uninstall storage_of forget_storage")

    def test_base_fixture(self):
        location = (BASE / "location.rs").read_text()
        facade = FACADE.read_text()
        inventory = (BASE / "inventory.rs").read_text()
        self.assertNotIn("#[cfg(test)]\npub(super) fn base(", location)
        self.assertNotIn("#[cfg(test)]\nuse location::base;", facade)
        self.assertIn("use location::base;", facade)
        self.assertEqual(location.count("fn base("), 1)
        production, fixtures = facade.split("#[cfg(test)]\nmod tests {", 1)
        self.assertNotIn("base(", production)
        self.assertEqual(fixtures.count("base(&"), 3)
        pilot(r'''
mod location {
    use std::{fs::File, io};
    pub(super) struct Manifest(pub bool);
    fn base_with_digest(_: &File, manifest: &Manifest) -> io::Result<(Vec<u8>, String)> {
        if !manifest.0 { return Err(io::ErrorKind::InvalidData.into()); }
        Ok((b"apk".to_vec(), "digest".into()))
    }
''' + function(location, "base") + r'''
}
use location::{base, Manifest};
use std::{fs::File, io};
#[derive(Clone, Copy)]
struct AdmittedApp(bool);
impl AdmittedApp {
    fn package(self) -> bool { self.0 }
}
fn with_receipt<T>(ok: bool, read: impl FnOnce(&File, &Manifest) -> io::Result<T>)
    -> io::Result<((), T)> {
    Ok(((), read(&File::open(".")?, &Manifest(ok))?))
}
fn validate_admitted(_: &Manifest, app: AdmittedApp) -> io::Result<()> {
    if app.0 { Ok(()) } else { Err(io::ErrorKind::PermissionDenied.into()) }
}
''' + function(inventory, "read_admitted") + "\n" + function(
            inventory.replace("pub(in super::super) fn admitted_bytes(", "fn admitted_bytes("),
            "admitted_bytes",
        ) + r'''
fn main() -> std::io::Result<()> {
    assert_eq!(admitted_bytes(AdmittedApp(true))?, b"apk");
    assert_eq!(admitted_bytes(AdmittedApp(false)).unwrap_err().kind(),
               io::ErrorKind::PermissionDenied);
    let dir = std::fs::File::open(".")?;
    assert_eq!(location::base(&dir, &location::Manifest(true))?, b"apk");
    assert_eq!(location::base(&dir, &location::Manifest(false)).unwrap_err().kind(),
               std::io::ErrorKind::InvalidData);
    Ok(())
}
''')

    def owns(self, module, names):
        path = BASE / (module + ".rs")
        self.assertTrue(path.is_file(), module)
        text = path.read_text()
        parent = FACADE.read_text()
        for name in names.split():
            self.assertEqual(text.count(f"fn {name}(") + text.count(f"fn {name}<"), 1, name)
            self.assertFalse(f"fn {name}(" in parent or f"fn {name}<" in parent, name)
