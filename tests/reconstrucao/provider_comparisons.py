"""Count equality calls in the provider list, without timing the allocator."""
import unittest

from .component_projection import pilot, providers


class ProviderComparisons(unittest.TestCase):
    def test_duplicate_order(self):
        source = providers().replace("classes: &[String]", "classes: &[Counted]")
        pilot(source + r"""
static COMPARISONS: AtomicUsize = AtomicUsize::new(0);
struct Counted(String);
impl PartialEq for Counted {
    fn eq(&self, other:&Self) -> bool {
        COMPARISONS.fetch_add(1, Relaxed);
        self.0 == other.0
    }
}
fn main() {
    let names: Vec<_> = (0..32).map(|i| (format!(".P{i}"),format!("own.a{i}"))).collect();
    let refs: Vec<_> = names.iter().map(|(a,b)| (a.as_str(),b.as_str())).collect();
    let manifest = make(&refs);
    let mut classes: Vec<_> = provider_classes(&manifest).unwrap().into_iter().map(Counted).collect();
    assert_eq!(manifest.provider_infos(&classes, &(), 0).unwrap().len(), 32);
    let comparisons = COMPARISONS.load(Relaxed);
    println!("comparisons for 32 distinct classes: {comparisons}");
    for first in [30, 2, 0] {
        classes[31].0 = classes[first].0.clone();
        PROJECTED.store(0,Relaxed);
        let error = manifest.provider_infos(&classes, &(), 0).unwrap_err();
        assert_eq!(error.to_string(), "provider absent or declared twice");
        assert_eq!(PROJECTED.load(Relaxed), first);
    }
    assert!(comparisons <= 32 * 31 / 2);
}
""")
