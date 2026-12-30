"""AET-247. Keep publication and silent admission subordinate to the facade."""
from hashlib import sha256
import unittest

from .container_source import BASE, FACADE
from .selecao import pilot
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
        self.assertEqual(sha256((BASE / "transaction.rs").read_bytes()).hexdigest(),
                         "7191a4324f8b93095f8c241c1794610be0d13cbcb99ea59299d15c6f9e42bed0")
        for fn in ("install_received", "install_confirmed", "install_with_options"):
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

    def owns(self, module, names):
        path = BASE / (module + ".rs")
        self.assertTrue(path.is_file(), module)
        text = path.read_text()
        parent = FACADE.read_text()
        for name in names.split():
            self.assertEqual(text.count(f"fn {name}(") + text.count(f"fn {name}<"), 1, name)
            self.assertFalse(f"fn {name}(" in parent or f"fn {name}<" in parent, name)
