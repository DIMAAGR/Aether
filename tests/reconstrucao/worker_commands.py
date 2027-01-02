"""AET-248. What every hosted worker command shares has one owner."""
import re
import unittest

from .selecao import ROOT, function, pilot

ACTIVITY = ROOT / "src/core/app/activity"


def production():
    for path in sorted(ACTIVITY.rglob("*.rs")):
        yield path.relative_to(ACTIVITY).as_posix(), path.read_text().split("\n#[cfg(test)]\nmod ")[0]


def owners(pattern):
    return [(name, len(found)) for name, text in production() if (found := re.findall(pattern, text))]


class WorkerCommands(unittest.TestCase):
    def test_confinement(self):
        """The profile and the directory it names travel together."""
        source = (ACTIVITY / "app_worker.rs").read_text()
        pilot(r"""
use std::{cell::Cell,io,path::Path,process::Command};
thread_local!{static LOST:Cell<bool>=Cell::default();}
mod confinement{pub struct Profile(pub &'static str);impl Profile{pub fn text(&self)->&str{self.0}}}
mod platforms{pub mod memory{pub mod file{pub fn temporary_directory()->std::io::Result<&'static std::path::Path>{
    if crate::LOST.get(){return Err(std::io::ErrorKind::NotFound.into())}
    Ok(std::path::Path::new("/private/var/t"))
}}}}
""" + re.search(r"pub\(super\) (const CONFINEMENT:.*)", source)[1] + "\n" + function(source, "confine").replace("pub(super) ", "") + r"""
fn main(){
    let mut command=Command::new("x");
    command.env_clear().env("KEEP","1").env("TMPDIR","/old");
    confine(&mut command,&confinement::Profile("(deny)")).unwrap();
    let env:Vec<_>=command.get_envs().map(|(k,v)|(k.to_str().unwrap(),v.unwrap().to_str().unwrap())).collect();
    assert_eq!(env,[("AETHER_HOST_CONFINEMENT","(deny)"),("KEEP","1"),("TMPDIR","/private/var/t")]);
    // Without the directory, the worker never gets a profile that omits it.
    LOST.set(true);
    let mut command=Command::new("x");
    assert_eq!(confine(&mut command,&confinement::Profile("(deny)")).unwrap_err().kind(),io::ErrorKind::NotFound);
    assert_eq!(command.get_envs().count(),0);
}""")
        self.assertEqual(owners(r'"TMPDIR"'), [("app_worker.rs", 1)])
        self.assertEqual(owners(r"\.env\((?:\w+::)*CONFINEMENT"), [("app_worker.rs", 1)])

    def test_inheritance(self):
        """One loop copies an environment, and one lookup reads the pinned profile."""
        self.assertEqual(owners(r"command\.env\(key, value\)"), [("binder_domain/mod.rs", 1)])
        self.assertEqual(owners(r"PROFILE\s*\.lines\("), [("mod.rs", 1)])
        self.assertEqual(owners(r"\bprofile_path\("), [])
        self.assertEqual(sum(n for _, n in owners(r"PROFILE_PATHS\.(?:framework|archive|window)\(")), 8)

    def test_names(self):
        """Random private names of `visual` come from one draw."""
        found = [name for name, _ in owners(r"u128::from_ne_bytes\((?:nonce|id)\)") if name.startswith("visual/")]
        # The one in mod.rs belongs to a test that stands outside a module.
        self.assertEqual(found, ["visual/container/mod.rs", "visual/mod.rs"])

    def test_store(self):
        """The Store root is opened, and an object is named in it, by one owner."""
        profile = (ROOT / "src/core/constants/profile.rs").read_text()
        self.assertIn('const SHA256_STORE: &str = "essentials/android/store/sha256";', profile)
        store = r'\([^;]*(?:"essentials/android/store/sha256"|profile_paths::SHA256_STORE)'
        self.assertEqual(owners(r'private_files::open_directory_nofollow' + store), [("profile_inputs.rs", 1)])
        self.assertEqual(owners(r'directory' + store), [])
        self.assertEqual(owners(r"(?i)&(?:digest|pin|hash)\[\.\.2\]"), [("profile_inputs.rs", 1)])
        self.assertEqual(owners(r"profile_inputs::stored_blob\("),
                         [("system_fonts.rs", 1), ("system_profile/mod.rs", 1)])
        source = (ACTIVITY / "profile_inputs.rs").read_text()
        body = "\n".join(function(source, name) for name in ("blob_parts", "blob", "stored_blob"))
        pilot(r"""
mod platforms {
    pub mod runtime {
        pub fn root() -> std::path::PathBuf { "/private/root with spaces".into() }
    }
}
mod profile_paths { pub const SHA256_STORE: &str = "essentials/android/store/sha256"; }
mod cache {
    use crate::profile_paths;
""" + body + r"""
}
fn main() {
    for prefix in ["00", "9d", "ff"] {
        let digest = format!("{prefix}{}", "a".repeat(62));
        let key = format!("/{prefix}/{digest}");
        assert_eq!(cache::blob(&digest), key);
        assert_eq!(cache::stored_blob(&digest),
            std::path::PathBuf::from(format!("/private/root with spaces/essentials/android/store/sha256{key}")));
    }
}
""")
