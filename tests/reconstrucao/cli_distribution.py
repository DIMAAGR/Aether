"""Exercise distribution defaults without starting a guest or linking the runtime."""
import unittest

from .selecao import ROOT, function, pilot


class CliDistribution(unittest.TestCase):
    def test_launch_regime(self):
        cli = ROOT / "src/interfaces/cli"
        visual = ROOT / "src/core/app/activity/visual"
        launch = (cli / "launch.rs").read_text()
        rules = (cli / "natural/validation.rs").read_text()
        hold = next(line for line in rules.splitlines() if "const HOLD_SECONDS:" in line)
        source = """
extern crate self as aether;
mod core {
    #[path = "@REGIME@"]
    pub mod regime;
}
pub mod activity {
    pub use crate::core::regime::Regime;
    @LOGS@
    @ENV@
}
mod cli {
    use std::ops::RangeInclusive;
    @HOLD@
    @LAUNCH@
    @PARSER@
    @DEFAULT@
}

fn main() {
    use activity::Regime::{Hybrid, QuickCore, SystemServer};
    let selected = |args: &[&str]| {
        let words: Vec<_> = args.iter().map(|s| s.to_string()).collect();
        cli::parse_launch(&words).map(|request| request.regime)
    };
    assert_eq!(selected(&["sample"]), Some(@EXPECTED@));
    for (word, regime) in [("systemserver", SystemServer), ("hybrid", Hybrid),
                           ("quickcore", QuickCore)] {
        assert_eq!(selected(&["sample", "--regime", word]), Some(regime));
        assert_eq!(selected(&["--regime", word, "sample"]), Some(regime));
    }
    assert_eq!(selected(&["sample", "--regime", "unknown"]), None);
    assert_eq!(selected(&["sample", "--regime"]), None);
    assert_eq!(selected(&["sample", "--regime", "hybrid", "--regime", "quickcore"]), None);
}
"""
        for token, path, declaration in [
            ("@LOGS@", visual / "mod.rs", "pub enum LaunchLogs {"),
            ("@ENV@", visual / "environment.rs", "pub enum Environment<'a> {"),
            ("@LAUNCH@", cli / "launch.rs", "pub(super) struct Launch<'a> {"),
        ]:
            text = path.read_text()
            source = source.replace(token, text[text.index(declaration):].split("\n}", 1)[0] + "\n}")
        source = source.replace("@REGIME@", str(ROOT / "src/core/domain/regime.rs"))
        source = source.replace("@HOLD@", hold)
        source = source.replace("@PARSER@", function(launch, "parse_launch"))
        source = source.replace("@DEFAULT@", function(launch, "default_launch_regime"))
        for features, expected in [((), "SystemServer"), (("bundled-runtime",), "QuickCore")]:
            with self.subTest(features=features):
                pilot(source.replace("@EXPECTED@", expected), features=features)
