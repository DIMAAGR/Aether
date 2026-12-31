"""Compare both Admin statistics using their real sorted-slice median."""
import unittest

from .selecao import ROOT, pilot


def definition(source, declaration):
    start = source.index(declaration)
    return source[start:source.index("\n}", start) + 2]


class AdminMedian(unittest.TestCase):
    def test_sorted_sample(self):
        admin = ROOT / "interfaces/admin/src"
        bench = (admin / "bench.rs").read_text()
        series = (admin / "series.rs").read_text()
        limit = next(line for line in bench.splitlines() if line.startswith("pub const ENOUGH:"))
        functions = bench[bench.index("pub struct Summary"):bench.index("/// What must match")]
        verdict = definition(bench, "pub enum Verdict")
        compare = definition(bench, "pub fn compare(")
        stats = definition(series, "pub fn stats(")
        fields = definition(series, "pub struct Stats")
        previous = definition(series, "fn middle(") if "fn middle(" in series else ""
        pilot("mod bench {\n" + limit + functions + verdict + compare + "}\nmod series {\n"
              + fields + previous + stats + r"""
}
fn main() {
    use bench::{summary, compare, Verdict};
    use series::stats;
    for sample in [&[][..], &[f64::NAN, f64::INFINITY, f64::NEG_INFINITY][..]] {
        assert!(summary(sample).is_none() && stats(sample).is_none());
    }
    for (input, med, last, mad) in [
        (&[4., 1., 2.][..], 2., 2., 1.),
        (&[9., 2., 8., 1., f64::NAN][..], 5., 1., 3.5),
        (&[7.][..], 7., 7., 0.),
    ] {
        let before: Vec<_> = input.iter().map(|x: &f64| x.to_bits()).collect();
        let b = summary(input).unwrap();
        let s = stats(input).unwrap();
        assert_eq!(input.iter().map(|x| x.to_bits()).collect::<Vec<_>>(), before);
        assert_eq!((b.n, b.min, b.median, b.p95), (s.n, s.best, s.median, s.p95));
        assert_eq!((s.median, s.last, s.spread), (med, last, mad));
        assert!(b.p99.is_none());
    }
    assert_eq!(bench::median(&[1., 9.]), 5.);
    let full: Vec<_> = (1..=100).map(f64::from).collect();
    let b = summary(&full).unwrap();
    assert_eq!((b.mean, b.max, b.p95, b.p99), (50.5, 100., 95., Some(99.)));
    assert_eq!(stats(&full).unwrap().p95, 95.);
    assert!(summary(&full[..99]).unwrap().p99.is_none());
    assert!(compare(&[0.; 5], &[2.; 5]).0.is_none());
    assert!(compare(&[-1.; 5], &[2.; 5]).0.is_none());
    assert!(matches!(compare(&[1.; 5], &[2.; 5]), (Some(1.), Verdict::Slower)));
}
""")
