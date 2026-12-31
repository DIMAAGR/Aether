"""Separate the Android double policy from host parsing and locale handling."""
import unittest

from .selecao import ROOT, function, pilot


class PropertyDouble(unittest.TestCase):
    def test_policy(self):
        service = (ROOT / "src/subsystems/android/properties/service.rs").read_text()
        double = function(service, "double")
        self.assertIn("crate::platforms::locale::parse_c_double(value)", double)
        self.assertNotIn("strtod_l", service)
        validators = service[service.index("fn valid_type("):service.index("fn double(")]
        # The host pilot covers numeric conversion. Feed each possible outcome
        # to the production validator without reimplementing a C parser.
        pilot(r"""
mod platforms {
    pub mod locale {
        pub fn parse_c_double(value: &str) -> Option<f64> {
            match value {
                " finite" => Some(1.5),
                "nan" => Some(f64::NAN),
                "+inf" => Some(f64::INFINITY),
                "-inf" => Some(f64::NEG_INFINITY),
                "rejected" => None,
                _ => panic!("unexpected parser input"),
            }
        }
    }
}
mod service {
""" + validators + double + r"""
pub fn check() {
    assert!(valid_type("double", ""));
    assert!(valid_type("double", " finite"));
    assert!(valid_type("double", "nan"));
    for value in ["+inf", "-inf", "rejected"] {
        assert!(!valid_type("double", value));
    }
    assert!(valid_type("string", "unchanged"));
}
}
fn main() { service::check(); }
""")
