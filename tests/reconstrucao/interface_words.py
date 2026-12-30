"""AET-241. Fixed CLI clauses preserve operands and bound rejection work."""
import unittest

from .allocations import FRESH_COUNTER
from .cli_language import language
from .selecao import pilot


class InterfaceWords(unittest.TestCase):
    def test_rejected_clauses(self):
        pilot(FRESH_COUNTER + language() + r'''
fn main() {
    let mut costs = Vec::new();
    for verb in ["check", "verify", "uninstall", "inspect", "set", "enable", "disable"] {
        let mut args = words(&[verb, "App.APK", "with", "preview"]);
        args.extend((0..512).map(|_| "EXTRA".to_owned()));
        FRESH.store(0, Relaxed);
        let answer = natural::translate(&args);
        let cost = FRESH.load(Relaxed);
        assert!(answer.is_err(), "{verb}");
        costs.push(cost);
    }
    eprintln!("rejected clause allocations {costs:?}");
    assert!(costs.iter().all(|&count| count <= 3));
}
''')

    def test_operands_and_consent(self):
        pilot(language() + r'''
fn main() {
    for (args, expected) in [
        ("check X.ÁPK BEFORE INSTALL", "install --check X.ÁPK"),
        ("check POLICY FOR RUN OF Z.Apk", "policy run Z.Apk"),
        ("verify INSTALLATION OF My.App", "install --verify My.App"),
        ("uninstall X.Y with PREVIEW", "uninstall --preview X.Y"),
        ("inspect X.Apk with SIGNATURES", "inspect --signature X.Apk"),
        ("set WINDOW SHAPE TO WIDE", "display window 16:9"),
        ("enable MICROG", "microg enable"),
        ("enable MICROG COMPATIBILITY WITH ACCEPTED WARNING", "microg enable --accept-warning"),
        ("disable MICROG COMPATIBILITY", "microg disable"),
    ] {
        let t = translate(&args.split_whitespace().collect::<Vec<_>>()).unwrap();
        assert_eq!(t.argv, expected.split_whitespace().collect::<Vec<_>>(), "{args}");
    }
    assert!(translate(&["uninstall","X","with","YES"]).is_err());
    assert!(translate(&["enable","microg","with","warning"]).is_err());
    assert!(natural::translate(&words(&["inspect","X.Apk"])).unwrap().is_none());
}
''')
