"""AET-249. Synthetic neighbor populations, with no guest or installed app."""
import hashlib
import unittest

from .neighbor_identity import exercise
from .selecao import ROOT, function, pilot

BASE = ROOT / "src/core/app/activity/visual/neighbors"


class NeighborOwners(unittest.TestCase):
    def test_exhaustion(self):
        exercise(r'''
        let s=Shared::default();
        for i in 0..UIDS {
            let mut k=s.own()?;
            let app=Arc::get_mut(&mut k).unwrap();
            app.package=format!("fixture.{i}");
            app.uid=FIRST_UID+i;
            s.state().known.insert(app.package.clone(),Some(k));
        }
        assert!(s.app(NAME).is_err(),"an occupied UID must not be reused");
        assert!(!s.state().known.contains_key(NAME));
        s.state().known.remove("fixture.995");
        let admitted=s.app(NAME)?.unwrap();
        assert_eq!(admitted.uid,FIRST_UID+995);
        counts();
        assert!(Arc::ptr_eq(&admitted,&s.app(NAME)?.unwrap()));
        assert_eq!(counts(),[0,0,0,0]);
        ''')

    def test_visits(self):
        source = BASE / "identity.rs"
        code = function((source if source.exists() else BASE.with_suffix(".rs")).read_text(),
                        "number").replace("pub(super) ", "")
        # Each occupied entry is inspected at most once, even across wrap.
        self.assertIn("known.values()", code)
        code = code.replace("known.values()", "known.values().inspect(|_| VISITS.set(VISITS.get()+1))")
        resolve = "number(name, &map)" + (".unwrap()" if "Result<" in code else "")
        pilot(r'''
use std::{cell::Cell,collections::BTreeMap,io,sync::Arc};
thread_local! {static VISITS:Cell<usize>=const{Cell::new(0)};}
struct Known{uid:u32}
const FIRST_UID:u32=10100;
const UIDS:u32=64;
''' + code + r'''
fn main(){
    let name="org.example.probe";
    let mut map=BTreeMap::new();
    let first=RESOLVE;
    assert!((FIRST_UID..FIRST_UID+UIDS).contains(&first));
    let free=FIRST_UID+(first-FIRST_UID+UIDS-1)%UIDS;
    for uid in FIRST_UID..FIRST_UID+UIDS {
        map.insert(uid.to_string(),(uid!=free).then(||Arc::new(Known{uid})));
    }
    VISITS.set(0);
    assert_eq!(RESOLVE,free);
    eprintln!("inspections={} records={}",VISITS.get(),map.len());
    assert!(VISITS.get()<=map.len(),"repeated scan of the same catalog");
}
'''.replace("RESOLVE", resolve))

    def test_owners(self):
        main = BASE / "mod.rs"
        self.assertTrue(main.is_file())
        text = main.read_text()
        frozen = text[text.index("#[cfg(test)]\nmod tests {"):]
        self.assertEqual(hashlib.sha256(frozen.encode()).hexdigest(),
                         "1ea09c38b3d6f433b8a610edd155fd7e72e487bd61e9df910d4b9f628be2c721")
        self.assertEqual(text.count("impl Others for Neighbors"), 1)
        for module, methods in {
            "identity": "number granted_by permissions holds recorded",
            "connection": "enter leave call receive greet greeting open_in_background attend",
            "discovery": "app sees own declared_authenticators owner_of",
            "changes": "follow_stages",
            "code": "serve open_neighbor_node parse_neighbor_code_path visible_neighbor",
        }.items():
            part = (BASE / f"{module}.rs").read_text()
            self.assertIn(f"mod {module};", text)
            for name in methods.split():
                self.assertEqual(part.count(f"fn {name}("), 1, name)
                # Others::sees takes a package name, while Shared::sees
                # compares a pair of admitted apps. Both must keep their owner.
                if name == "sees":
                    self.assertIn("fn sees(&self, own: &Known, other: &Known)", part)
                    self.assertIn("fn sees(&mut self, package: &str)", text)
                self.assertEqual(text.count(f"fn {name}("), int(name == "sees"), name)
