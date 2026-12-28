"""Studio wiring of Admin's broker summary. No broker or power calls."""
import re
import unittest

from .inspector_cost import run
from .selecao import ROOT


PAGE = ROOT / "interfaces/studio/src/pages/qgk.rs"


class BrokerStudio(unittest.TestCase):
    def test_one_projection(self):
        run(r"""
    let broker=gates::SUSPEND_ID;
    st.view.gate=Some(broker.into());
    st.render(false,&mut ());
    check(0);
    assert_eq!(gates::SUSPEND_CALLS.load(Relaxed),0);
    st.inputs.gates.0="missing".into();
    for (mode,index,session) in [(1,1,"active"),(2,0,"older"),(3,0,"older")] {
        st.view.gates=mode;
        st.view.gate_session=Some(session.into());
        Arc::get_mut(&mut st.data.sessions).unwrap()[index].events.truncate(4000-mode);
        assert_eq!(st.render(mode==2,&mut ()),Output::List(session.into(),vec![],Some(broker)));
        assert_eq!(gates::SUSPEND_CALLS.load(Relaxed),mode);
        assert_eq!(gates::LAST_SIZE.load(Relaxed),4000-mode);
        check(mode);
    }
    let health="power.health.notifications";
    st.view.gate=Some(health.into());
    assert_eq!(st.render(false,&mut ()),Output::List("older".into(),vec![],Some(health)));
    assert_eq!(gates::SUSPEND_CALLS.load(Relaxed),3);
    check(4);
""")

    def test_last_report(self):
        source = PAGE.read_text()
        detail = source.split("fn gate_detail(", 1)[1].split("fn gate_side(", 1)[0]
        self.assertIn("suspend_detail(", detail)
        self.assertLess(detail.index("suspend_detail("), detail.index("gates::explain("))
        self.assertIn("if let Some(snapshot) = g.snapshot", detail)
        view = source.split("fn suspend_detail(", 1)[1].split("\n}", 1)[0]
        self.assertTrue({"state", "partial", "endpoints", "consumers", "resources",
                         "activations"} <= set(re.findall(r"\bsummary\.(\w+)", view)))
        self.assertTrue({"launch", "endpoint", "pid", "sequence", "generation", "monotonic_ns",
                         "consumers", "resources", "state", "closed", "complete",
                         "reason"} <= set(re.findall(r"\bendpoint\.(\w+)", view)))
        self.assertLess(view.index("State::NotObserved"), view.index("summary.consumers"))
        for message in ("Last report", "Incomplete", "Closed", "Partial", "Assertions"):
            self.assertIn(message, view)
        self.assertNotRegex(view, r"\.held\(|\.is_live\(|\.sum\(|\.sort|\.clone\(|\.marks\b|Step::")
        self.assertNotRegex(source, r"gates::suspend\(|\.events\b|\.workers\b")

    def test_navigation(self):
        source = PAGE.read_text()
        timeline = source.split("fn gate_timeline(", 1)[1].split("fn gate_graph(", 1)[0]
        self.assertIn("gates::SUSPEND_ID", timeline)
        self.assertIn("snapshot.state.name()", timeline)
        self.assertNotIn("monotonic_ns", timeline)
        side = source.split("fn gate_side(", 1)[1]
        self.assertIn("Scope::Session(s.id.clone())", side)
        self.assertIn("gates::SUSPEND_ID", side.split("let word =", 1)[1].split("else", 1)[0])
        self.assertIn("i.set(word, cx)", side)
        self.assertIn('unavailable("trim"', side)
        self.assertNotRegex(source, r"\b(?:request_trim|try_acquire|release_gate|trim_gate)\s*\(")
        self.assertEqual(source.count("gates::tree_with_suspend("), 1)
        self.assertEqual(source.count("self.gate_detail(g, s, suspend)"), 2)
        self.assertIn("uniform_list(", source)
        self.assertIn("range: std::ops::Range<usize>", source)
