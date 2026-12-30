"""AET-241. Count the allocations of the real session manifest writer."""
import unittest

from .properties_area import METER
from .selecao import ROOT, pilot


class RegimeManifest(unittest.TestCase):
    def test_manifest(self):
        core = ROOT / "src/core"
        source = (core / "app/activity/regime.rs").read_text()
        body = source[source.index("const APPSEARCH_MAINTENANCE"):].split("#[cfg(test)]")[0]
        pilot(METER + f"""
mod shared {{ pub mod codecs {{ #[path="{ROOT}/src/shared/codecs/json.rs"] pub mod json; }} }}
mod core {{ #[path="{core}/domain/regime.rs"] pub mod domain;
""" + r'''
mod activity {
    use crate::core::domain::Regime;
    type AdmittedApp = bool;
''' + body + r'''
}
pub fn run() {
    use crate::{core::domain::Regime, measured, shared};
    let (manifest, cost) = measured(|| Regime::QuickCore.manifest());
    println!("quickcore {cost:?}");
    assert_eq!(manifest, concat!(
        r#"{"regime":"quickcore","default_owner":"quickcore","transferred":[],"#,
        r#""eliminated":[],"unavailable":[],"partial":["com.android.server.am.ActivityManagerService","#,
        r#""com.android.server.wm.ActivityTaskManagerService","com.android.server.wm.WindowManagerService","#,
        r#""com.android.server.display.DisplayManagerService","com.android.server.pm.PackageManagerService","#,
        r#""com.android.server.pm.UserManagerService","com.android.server.input.InputManagerService"],"#,
        r#""facade_offers":[],"planned_default_owner":[],"reference_absent_components":[],"reasons":{},"#,
        r#""matrix":"tasks/evidencias/169/matriz-b2.tsv"}"#, "\n"));
    assert_eq!(cost, (1,0), "temporary allocations {cost:?}");
    let (many, cost) = measured(|| Regime::QuickCore.manifest_with_offers(
        (0..64).map(|_| "example.service")));
    assert_eq!(cost.0, 1);
    assert_eq!(many.matches("example.service").count(), 64);
    let offers = ["first", "second"];
    let text = Regime::QuickCore.manifest_with_offers(offers);
    let escaped = Regime::QuickCore.manifest_with_offers(["a\"b", "a\\b", "a\n"]);
    assert!(escaped.contains(r#""facade_offers":["a\"b","a\\b","a\u000a"]"#));
    assert!(text.contains(r#""facade_offers":["first","second"]"#));
    for omit in [true,false] {
        let text = Regime::Hybrid.visual_manifest(omit);
        assert_eq!(text.contains("disabled_by_visual_profile"), omit);
        assert!(text.contains("macos_clock_discipline"));
        assert!(text.contains("no_camera_provider"));
        assert!(shared::codecs::json::Json::parse(text.as_bytes()).is_some());
    }
}}
mod android { pub mod properties {
    pub fn omit_text_classifier(app: bool) -> bool { app }
}}
fn main() { core::run() }
''', features=("keystore",))
