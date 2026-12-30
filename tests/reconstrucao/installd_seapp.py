"""Count allocations when parsing seapp_contexts, outside label lookup."""
import unittest

from .constant_modules import pilot
from .properties_area import METER
from .selecao import ROOT


class InstalldSeapp(unittest.TestCase):
    def test_session(self):
        source = ROOT / "src/subsystems/android/installd/seapp.rs"
        table = ROOT / "tests/fixtures/installd/plat_seapp_contexts"
        pilot(METER + f'#[path="{source}"] mod seapp;\n'
              + f'const TABLE: &str = include_str!("{table}");\n' + r"""
use seapp::SeappContexts;

fn main() {
    let (session, cost) = measured(|| SeappContexts::parse(TABLE).unwrap());
    println!("session allocations={}", cost.0);
    for uid in [1000, 2000, 10042, 20001, 90001, 110257] {
        for info in ["platform", "default:targetSdkVersion=35:complete", "default:privapp"] {
            session.data_label(uid, info, "dev.fixture").unwrap();
        }
    }
    for (flag, info) in [("TrUe", "default:privapp"), ("fALse", "default")] {
        let text = format!("user=_app isprivapp={flag} type=fixture");
        let mixed = format!("USER=_app iSpRiVaPp={flag} TYPE=fixture");
        let (plain, first) = measured(|| SeappContexts::parse(&text).unwrap());
        let (upper, second) = measured(|| SeappContexts::parse(&mixed).unwrap());
        for rows in [plain, upper] {
            assert_eq!(rows.data_label(10042,info,"dev.fixture").unwrap(),
                       "u:object_r:fixture:s0");
        }
        // Each entry owns its user and type and the table owns its vector.
        assert!(first.0 <= 3, "lowercase keys and boolean: {first:?}");
        assert!(second.0 <= 6, "three mixed-case keys: {second:?}");
    }
    for (input, reason) in [
        ("user=_app isPrivApp=no", "seapp_contexts line 1"),
        ("# comment\nuser=_app user=_app", "seapp_contexts line 2"),
        ("user=a type=x\nuser=a type=y", "duplicate seapp_contexts line 2"),
        ("user=_app name=dev.test type=app", "seapp_contexts line 1"),
        ("user=_app nonAsciiÉ=true", "seapp_contexts line 1"),
    ] {
        assert_eq!(SeappContexts::parse(input).err().unwrap().to_string(), reason);
    }
}
""")
