"""The Inspector consumes a receipt without acquiring the provider."""
import unittest
from pathlib import Path

from tools.architecture.focused import select, valid_name

ROOT = Path(__file__).resolve().parents[2]


class Trace(unittest.TestCase):
    def test_isolated_inspector_target(self):
        for target, name, case in [
            ("lib:admin", "bench::tests::reconstrucao::groups_keep_first_seen_order_on_ties_and_latest_timestamp", "R241-GROUP1"),
            ("test:admin_bench", "repeated_conditions_are_copied_once_per_group", "R241-GROUP2"),
            ("lib:admin", "journal::reconstrucao::updates_keep_order_and_move_owned_fields_even_at_capacity", "R241-JOURNAL1"),
        ]:
            self.assertTrue(valid_name(target, name, "-"))
            self.assertFalse(valid_name(target, name + "_other", "-"))
            self.assertFalse(valid_name(target, name, "keystore"))
            self.assertFalse(valid_name(target, "tests::legacy", "-"))
            self.assertEqual(select(ROOT / "tests/reconstrucao/cases.tsv", case), (target, name, "-"))
        target = "test:admin"
        self.assertTrue(valid_name(target, "owner_reports_dormancy_use_release_and_reacquisition", "-"))
        self.assertFalse(valid_name(target, "tests::legacy", "-"))
        self.assertFalse(valid_name(target, "owner_any::test", "-"))
        self.assertFalse(valid_name(target, "owner_any", "keystore"))
        self.assertEqual(select(ROOT / "tests/reconstrucao/cases.tsv", "R165-ADM1")[0], target)

    def test_worker_scope(self):
        grants = (ROOT / "src/core/app/activity/binder_domain/grants.rs").read_text()
        hosted = (ROOT / "src/hosted.rs").read_text()
        start = grants.index("pub(super) fn configure(")
        selection = grants[start:grants.index("fn internal_vold(", start)]
        self.assertIn('"health" =>', selection)
        branch = selection.split('"health" =>', 1)[1].split("\n            }", 1)[0]
        keys = (ROOT / "src/core/constants/environment/mod.rs").read_text()
        self.assertIn('const TEST_ACTIVATION_TRACE: &str = "AETHER_TEST_ACTIVATION_TRACE";', keys)
        self.assertIn("env_keys::TEST_ACTIVATION_TRACE", branch)
        self.assertIn("gate_trace::destination", branch)
        self.assertEqual(grants.count("gate_trace::destination"), 1)
        self.assertIn("traced_health(", hosted)
        self.assertIn("m03::health(rest)", hosted)

    def test_bounded_writer(self):
        from .allocations import FRESH_COUNTER
        from .selecao import function
        from .constant_modules import pilot
        src = (ROOT / "src/core/app/activity/gate_trace.rs").read_text()
        pilot(FRESH_COUNTER + r"""
use std::io::{self,Write};
struct Observation { consumers:usize, generation:u64, resources:usize }
""" + function(src, "append").replace("pub(super) fn", "fn") + "\n" + function(src, "emit") + r"""
fn main(){
    let mut storage=[0u8;384];
    let mut out=&mut storage[..];
    FRESH.store(0,Relaxed);
    emit(&mut out,Observation{consumers:usize::MAX,generation:u64::MAX,resources:1},u64::MAX,i32::MAX).unwrap();
    let cost=FRESH.load(Relaxed);
    let used=384-out.len();
    let row=std::str::from_utf8(&storage[..used]).unwrap();
    assert!(row.contains(&format!("\"consumers\":{},",usize::MAX)));
    assert!(row.ends_with("}\n"));
    eprintln!("bytes={used} fresh={cost}");
    assert_eq!(cost,0);
}
""")
