"""AET-245. Exercise the launch projections without starting Studio or a job."""
import unittest

from .selecao import ROOT, pilot

PAGES = ROOT / "interfaces/studio/src/pages"
OLD = PAGES / "launches.rs"
VIEW = PAGES / "launches"


def between(source, start, end):
    at = source.index(start)
    return source[at:source.index(end, at)]


def admin():
    """Instrument only a temporary copy. The expected values use Admin too."""
    src = (ROOT / "interfaces/admin/src/bench.rs").read_text()
    regimes = (ROOT / "interfaces/admin/src/sessions/mod.rs").read_text()
    functions = (
        between(src, "pub const PHASES", "/// Samples of one request")
        + between(src, "#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Summary", "/// Samples taken under")
        + between(src, "#[derive(Clone, Copy, Debug, PartialEq)]\npub enum Verdict", "#[cfg(test)]")
    )
    for name, index in (("values", 0), ("phase", 1), ("summary", 2), ("compare", 3)):
        pos = functions.index("{", functions.index(f"pub fn {name}(")) + 1
        functions = functions[:pos] + f"hit({index});" + functions[pos:]
    return (
        between(regimes, "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]\npub enum Regime",
                "    pub fn parse(name:") + "}\n"
        + r"""
use std::cell::Cell;
use std::collections::BTreeMap;
thread_local! { static COST:Cell<[usize;4]>=const { Cell::new([0;4]) }; }
fn hit(i:usize) { let mut n=COST.get(); n[i]+=1; COST.set(n); }
mod bench { use super::*;
""" + functions + r"""
}
use bench::{Group, Summary, Verdict, PHASES};
fn group(regime:Option<Regime>, count:u64, ms:u64)->Group {
    let mut invalid=BTreeMap::new();
    invalid.insert("refused".to_owned(), 1);
    Group {
        key:bench::Key { app:"fixture".into(), regime, version:"build".into(),
                         pressure:"normal".into(), power:"ac".into() },
        at:3, invalid,
        launches:(0..count).rev().map(|i| bench::Launch {
            startup_ns:(ms+i)*1_000_000, shutdown_ns:0,
            phases_ns:std::array::from_fn(|j| (i+j as u64)*100_000),
            memory:Default::default(), processes:vec![],
        }).collect()
    }
}
"""
    )


def projection(source):
    # Isolate data expressions from the widgets. In the old page the bar
    # and table independently evaluated each phase of the very same group.
    head = between(source, "fn launch_results(", "let compare = col()")
    if OLD.exists():
        core = head[head.index("let latest:"):]
        strip = between(source, "let s = g.startup()?;", "Some(\n                    div()")
        phases = between(source, "let list: Vec<f64> =", "let sum:")
        assert "g.phase(n)" in between(source, "fn phase_table(", "fn launch_history(")
        return "fn project(groups:&[Group])->Projection {\n" + core + """
        let rows=latest.into_iter().filter_map(|(n,g)| {
        """ + strip + phases + """
            let medians:[Option<f64>;9]=std::array::from_fn(|n|g.phase(n).map(|s|s.median));
            assert_eq!(list,medians.map(|v|v.unwrap_or(0.)));
            Some((n,values,s,medians))
        }).collect();
        (rows,top,same)
    }
    """
    core = head[head.index("let latest = latest("):]
    assert ".phase(" not in source[source.index("impl Studio {"):]
    assert "item.phases[n]" in source and "&item.phases" in source
    return between(source, "struct Latest", "impl Studio {") + """
    fn project(groups:&[Group])->Projection {
    """ + core + """
        let rows=latest.into_iter().map(|x|(x.index,x.values,x.summary,x.phases)).collect();
        (rows,top,same)
    }
    """


def reference(source):
    detail = source[source.index("fn group_compare("):]
    choose = between(detail, "let n = self.view", "let file = self")
    before = between(detail, "let old = base.map(", "col()") if OLD.exists() else ""
    branch = between(detail, ".children(base", "let (text, color)").removeprefix(".children(")
    return r"""
struct View { bench_group:Option<usize>, bench_against:Option<usize> }
struct Studio { view:View }
impl Studio {
    fn compare(&self,groups:&[Group])->Option<(Option<f64>,Verdict)> {
""" + choose + before + branch + """
            (change, verdict)
        })
    }
}
"""


class LaunchesSplit(unittest.TestCase):
    def test_projection(self):
        source = (OLD if OLD.exists() else VIEW / "comparison.rs").read_text()
        pilot(admin() + projection(source) + r"""
type Projection=(Vec<(usize,Vec<f64>,Summary,[Option<f64>;9])>,f64,bool);
fn main(){
    use Regime::*;
    assert_eq!(project(&[]),(vec![],0.,true));
    let mut groups=vec![group(None,1,999),group(Some(Hybrid),0,500),
                        group(Some(QuickCore),1,4),group(Some(SystemServer),100,10),
                        group(Some(Hybrid),99,20),group(Some(QuickCore),20,600)];
    let expected=|groups:&[Group]| [3,4,2].map(|index|{
        let g=&groups[index];
        (index,g.values(|l|l.startup_ns as f64 / 1e6),g.startup().unwrap(),
         std::array::from_fn(|n|g.phase(n).map(|s|s.median)))
    });
    let oracle=expected(&groups);
    COST.take();
    let (rows,top,same)=project(&groups);
    let counts=COST.take();
    assert_eq!(rows,oracle);
    assert_eq!(rows[0].2.p99,Some(108.));
    assert_eq!(rows[1].2.p99,None);
    assert!(same);
    assert_eq!(top,118.*1.04);
    groups[4].key.pressure="high".into();
    assert!(!project(&groups).2);
    assert_eq!(counts,[30,27,30,0]);
}
""")

    def test_reference(self):
        source = (OLD if OLD.exists() else VIEW / "comparison.rs").read_text()
        pilot(admin() + reference(source) + r"""
fn main(){
    let groups=[group(None,5,100),group(None,5,10),group(None,4,10),group(None,5,10)];
    let mut idle=Vec::new();
    for (i,b) in [(0,None),(1,Some(1)),(1,Some(9)),(9,Some(3))] {
        let s=Studio{view:View{bench_group:Some(i),bench_against:b}};
        COST.take();
        assert_eq!(s.compare(&groups),None);
        idle.push(COST.take());
    }
    for (i,b,v) in [(0,1,Verdict::Slower),(1,0,Verdict::Faster),
                    (1,2,Verdict::TooFew),(1,3,Verdict::Same)] {
        let s=Studio{view:View{bench_group:Some(i),bench_against:Some(b)}};
        let old=groups[b].values(|l|l.startup_ns as f64/1e6);
        let new=groups[i].values(|l|l.startup_ns as f64/1e6);
        let expected=bench::compare(&old,&new);
        assert_eq!(expected.1,v);
        COST.take();
        assert_eq!(s.compare(&groups),Some(expected));
        assert_eq!(COST.take(),[2,0,0,1]);
    }
    assert_eq!(idle,[[0;4];4]);
}
""")

    def test_routes(self):
        facade = (OLD if OLD.exists() else VIEW / "mod.rs").read_text()
        self.assertIn("self.launches(narrow, cx)", (PAGES / "benchmarks.rs").read_text())
        self.assertIn("known && launches > 0 && !busy", facade)
        self.assertLess(facade.index("this.confirm("), facade.index("s.measure("))
        self.assertLess(facade.index("if groups.is_empty()"), facade.index("self.launch_results("))
        self.assertFalse(OLD.exists())
        self.assertIn("mod comparison;", facade)
        view = (VIEW / "comparison.rs").read_text()
        self.assertIn("pub(super) fn launch_results(", view)
        self.assertIn("if narrow", view)
        for name in ("phase_table", "launch_history", "group_list", "group_compare"):
            self.assertEqual(view.count(f"self.{name}("), 1)
        for effect in (".measure(", ".import_bench(", ".confirm("):
            self.assertNotIn(effect, view)
