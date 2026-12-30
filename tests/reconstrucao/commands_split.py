"""R252-CMDX. The installation parser may own accepted fields only."""
import hashlib
import re
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

CLI = ROOT / "src/interfaces/cli"


def exercise(body):
    files = [CLI / file for file in ("mod.rs", "launch.rs", "commands.rs")]
    sources = [p.read_text() for p in files if p.is_file()]
    method, = (function(s, "parse_install_options") for s in sources
               if "fn parse_install_options(" in s)
    rules = (CLI / "natural/validation.rs").read_text()
    sources_rule, = re.findall(r"^pub\(crate\) (const PACKAGE_SOURCES: .*;)$", rules, re.M)
    pilot(FRESH_COUNTER + r'''
mod aether {pub mod activity {
    #[derive(Default)]
    pub struct InstallOptions{
        pub allow_update:bool,pub confirmed:Option<String>,pub install_source:Option<ManifestInstallSource>
    }
    pub struct ManifestInstallSource{
        pub initiating:Option<String>,pub installing:Option<String>,pub update_owner:Option<String>,
        pub originating:Option<String>,pub package_source:i32
    }
}}
fn args(words:&[&str])->Vec<String>{words.iter().map(|s|s.to_string()).collect()}
fn reject(words:&[&str]){
    let v=args(words);
    FRESH.store(0,Relaxed);
    let result=parse_install_options(&v);
    let cost=FRESH.load(Relaxed);
    assert!(result.is_none());
    assert_eq!(cost,0);
}
use std::ops::RangeInclusive;
''' + sources_rule + "\n" + method.replace("pub(super) fn", "fn") + "\nfn main(){\n" + body + "\n}")


class CommandsSplit(unittest.TestCase):
    def test_digest(self):
        exercise(r'''
    let input=args(&["--confirmed","--flag","--update","α.apk"]);
    FRESH.store(0,Relaxed);
    let (path,options)=parse_install_options(&input).unwrap();
    assert_eq!(FRESH.load(Relaxed),1);
    assert_eq!(path,"α.apk");
    drop(input);
    assert_eq!(options.confirmed.as_deref(),Some("--flag"));
    assert!(options.allow_update && options.install_source.is_none());
    reject(&["--confirmed","one","--confirmed","two","a.apk"]);
    reject(&["--confirmed","one","a.apk","b.apk"]);
    reject(&["--confirmed","one","--update"]);
    reject(&["a.apk","--confirmed"]);
''')

    def test_installer(self):
        exercise(r'''
    for source in ["0","5"]{
        let input=args(&["--installer","store","--yes","--package-source",source,"a.apk"]);
        FRESH.store(0,Relaxed);
        let (_,options)=parse_install_options(&input).unwrap();
        assert_eq!(FRESH.load(Relaxed),3);
        drop(input);
        let s=options.install_source.unwrap();
        assert_eq!(s.package_source,source.parse::<i32>().unwrap());
        assert_eq!(s.initiating.as_deref(),Some("store"));
        assert_eq!(s.installing.as_deref(),Some("store"));
        assert_eq!(s.update_owner.as_deref(),Some("store"));
        assert!(s.originating.is_none());
    }
    let input=args(&["--installer","store","--yes","a.apk"]);
    assert_eq!(parse_install_options(&input).unwrap().1.install_source.unwrap().package_source,2);
    reject(&["--installer","store","a.apk"]);
    reject(&["--installer","store","--yes","--package-source","6","a.apk"]);
    reject(&["--installer","store","--yes","--package-source","-1","a.apk"]);
    reject(&["--installer","store","--yes","--installer","two","a.apk"]);
    reject(&["--yes","--package-source","2","--package-source","3","a.apk"]);
''')

    def test_routes(self):
        root = (CLI / "mod.rs").read_text()
        frozen = re.findall(r'^#\[cfg\(all\(test, feature = "keystore"\)\)\]\n#\[test\]\nfn .*?^}\n',
                            root, flags=re.M | re.S)
        self.assertEqual(len(frozen), 3)
        self.assertEqual(hashlib.sha256("".join(frozen).encode()).hexdigest(),
                         "72e3183f354f45fef4b83270c3ce3d5ae77e39eed4ff1fb47fee082cf284807c")
        for unit, names in [
            ("launch", ("visual", "strip_bench_export", "parse_launch", "default_launch_regime")),
            ("commands", ("accounts_command", "display_command", "microg_command")),
        ]:
            self.assertIn(f'mod {unit};', root)
            source = (CLI / f"{unit}.rs").read_text()
            for name in names:
                self.assertIn(f"fn {name}(", source)
                self.assertNotIn(f"fn {name}(", root)
        self.assertLess(root.index('Some("profile-next")'), root.index("match natural::translate"))
        self.assertIn("entry, translated", root)
