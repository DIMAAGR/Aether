//! Compare borrowed journals. Retention is historical, never a request to a live gate.
use super::*;
use aether_admin::{gates, timeline};

impl Studio {
    pub(super) fn compare(&mut self, s: &Session, cx: &mut Context<Self>) -> AnyElement {
        let other = self
            .view
            .against
            .as_ref()
            .and_then(|id| self.data.session(id))
            .or_else(|| {
                let same =
                    |o: &&Session| o.id != s.id && o.package == s.package && !o.package.is_empty();
                let all = &self.data.sessions;
                all.iter()
                    .filter(same)
                    .find(|o| o.regime == s.regime)
                    .or_else(|| all.iter().find(same))
            });
        let Some(o) = other else {
            return empty(
                "Nothing to compare with",
                "Two recorded sessions of the same app are needed.",
            )
            .into_any_element();
        };
        let now = timeline::stages(s, None);
        let before = timeline::stages(o, None);
        let (a, b) = (s.totals(), o.totals());
        let mut rows: Vec<(String, f64, f64, &str, bool)> = Vec::new();
        for x in &now {
            if let Some(y) = before.iter().find(|y| y.name == x.name) {
                rows.push((x.name.into(), y.length(), x.length(), "ms", false));
            }
        }
        // Both sides need samples. A missing one is not a zero.
        if let (Some(a), Some(b)) = (a, b) {
            rows.extend([
                ("Processor time".into(), b.cpu_ms, a.cpu_ms, "ms", true),
                (
                    "Physical footprint".into(),
                    b.footprint as f64,
                    a.footprint as f64,
                    "bytes",
                    true,
                ),
                (
                    "Threads".into(),
                    f64::from(b.threads),
                    f64::from(a.threads),
                    "",
                    true,
                ),
                (
                    "Unix system calls".into(),
                    b.unix_calls as f64,
                    a.unix_calls as f64,
                    "",
                    true,
                ),
                (
                    "Interrupt wakeups".into(),
                    b.interrupt_wakeups as f64,
                    a.interrupt_wakeups as f64,
                    "",
                    true,
                ),
            ]);
        }
        let released = |x: &Session| {
            gates::tree(x)
                .iter()
                .filter_map(|g| g.retention())
                .reduce(f64::max)
        };
        if let (Some(x), Some(y)) = (released(o), released(s)) {
            rows.push(("Longest release".into(), x, y, "ms", true));
        }
        let regimes = (o.regime != s.regime).then(|| {
            notice(
                "These sessions ran under different regimes, so the stages are not the same work.",
            )
        });
        let cell = |text: String, color| {
            mono(text)
                .flex_none()
                .w(px(110.))
                .text_right()
                .text_size(px(12.))
                .text_color(color)
        };
        let mut against =
            self.session_choices(Some(&o.id), |this, id, _| this.view.against = Some(id));
        against.retain(|c| !c.0.contains(s.short()));
        col()
            .max_w(px(820.))
            .child(
                row()
                    .gap(px(10.))
                    .pb(px(16.))
                    .child(self.dropdown(picker("against", format!("{} · {}", o.app(), o.short())).font_family(MONO).text_size(px(12.)), against, cx))
                    .child(icon("arrow-right", 11., t().sub))
                    .child(self.session_picker("compared", s, cx))
                    .child(grow())
                    .when(s.package != o.package, |d| d.child(notice("Different apps. The stages are not the same work."))),
            )
            .child(
                row()
                    .h(px(30.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(label("Measure").flex_1())
                    .child(label(o.short().to_string()).w(px(110.)).text_right())
                    .child(label(s.short().to_string()).w(px(110.)).text_right())
                    .child(label("Change").w(px(110.)).text_right()),
            )
            .children(regimes.map(|n| n.py(px(8.))))
            .when(rows.is_empty(), |d| {
                d.child(body("Neither side published stages or samples that can be compared.").py(px(12.)))
            })
            .children(rows.into_iter().map(|(name, x, y, unit, main)| {
                let change = if x > 0. { (y - x) / x * 100. } else { 0. };
                let color = if change > 10. { t().red } else if change < -10. { t().green } else { t().muted };
                row()
                    .h(tall(30.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(grow().truncate().pl(px(if main { 0. } else { 16. })).text_color(if main { t().text } else { t().muted }).child(name))
                    .child(cell(format::value(x, unit), t().muted))
                    .child(cell(format::value(y, unit), t().text))
                    .child(cell(format!("{change:+.0}%"), color))
            }))
            .child(small("One sample on each side. A difference here asks for a benchmark. It is not a result.").pt(px(14.)))
            .into_any_element()
    }
}
