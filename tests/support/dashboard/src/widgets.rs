use crate::{
    rows::stage,
    sources::{Row, Visual},
    theme::*,
};
use aether_admin::{format, gates::Step, timeline};
use ratatui::{prelude::*, widgets::*};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn panel(f: &mut Frame, area: Rect, name: &str, focus: bool) -> Rect {
    let (name, note) = name.split_once("  ").unwrap_or((name, ""));
    let mut title = vec![
        format!(" {name} ")
            .fg(if focus { CYAN } else { TEXT })
            .bold(),
    ];
    if !note.is_empty() {
        title.push(format!("{} ", note.trim()).fg(DIM));
    }
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if focus { CYAN } else { LINE })
        .title(Line::from(title))
        .bg(PANEL);
    let inner = b.inner(area);
    f.render_widget(b, area);
    inner
}
pub fn row(f: &mut Frame, area: Rect, item: &Row, selected: bool) {
    let n = if area.width < 28 {
        0
    } else {
        (item.state.width() as u16 + 1).min(area.width / 2)
    };
    let [title, status_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(n)]).split(area)[..]
    else {
        return;
    };
    let bg = if selected { RAISED } else { PANEL };
    let text = clip(&item.title, title.width.saturating_sub(2) as usize);
    let mut style = Style::new().fg(if selected { CYAN } else { TEXT });
    if item.group {
        style = style.bold();
    } else if item.state == "liberado" || item.state == "PENDING" {
        style = style.fg(if selected { CYAN } else { DIM });
    }
    f.render_widget(
        Paragraph::new(Line::from(vec![
            if selected { "▌" } else { " " }.fg(CYAN),
            Span::styled(text, style),
        ]))
        .bg(bg),
        title,
    );
    f.render_widget(
        Paragraph::new(format!("{} ", item.state))
            .right_aligned()
            .fg(status(&item.state))
            .bg(bg),
        status_area,
    )
}

/// Cuts by display width and says so.
pub fn clip(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.into();
    }
    let mut out = String::new();
    for c in text.chars() {
        if out.width() + c.width().unwrap_or(0) + 1 > width {
            break;
        }
        out.push(c)
    }
    out + "…"
}

/// Text of the details. `label  value` pairs align, marks take their color.
pub fn prose(title: &str, state: &str, detail: &str) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(
            title
                .trim()
                .trim_start_matches(['▾', '▸', ' '])
                .to_string()
                .fg(TEXT)
                .bold(),
        ),
        Line::from(state.to_string().fg(status(state))),
        Line::default(),
    ];
    let mark = |l: &str| match l.chars().next() {
        Some('✓') => Some(GREEN),
        Some('×') => Some(RED),
        Some('⚠' | '◐') => Some(GOLD),
        Some('○') => Some(DIM),
        _ => None,
    };
    for l in detail.lines() {
        let line = if let Some(color) = mark(l) {
            let (head, rest) = l.split_at(l.chars().next().map_or(0, char::len_utf8));
            Line::from(vec![
                head.to_string().fg(color),
                rest.to_string().fg(if color == DIM { DIM } else { TEXT }),
            ])
        } else if let Some((label, value)) = l
            .split_once("  ")
            .filter(|(k, v)| !k.is_empty() && k.width() < 34 && !v.starts_with(' '))
        {
            let pad = 20usize.saturating_sub(label.width()).max(1);
            Line::from(vec![
                format!("{label}{}", " ".repeat(pad)).fg(DIM),
                value.to_string().fg(TEXT),
            ])
        } else {
            Line::from(l.to_string().fg(TEXT))
        };
        lines.push(line);
    }
    lines
}

pub fn bar(width: usize, part: f64) -> (String, String) {
    let cells = part.clamp(0., 1.) * width as f64;
    let full = cells as usize;
    let half = cells - full as f64 >= 0.5 && full < width;
    let head = format!("{}{}", "━".repeat(full), if half { "╸" } else { "" });
    let used = full + usize::from(half);
    (head, "━".repeat(width - used))
}

/// Lines a visual takes at this width.
pub fn height(v: &Visual) -> u16 {
    match v {
        Visual::None => 0,
        Visual::Progress(_, total) => u16::from(*total > 0) * 2,
        Visual::Life(_) => 4,
        Visual::Stages(s) => s.len() as u16 + 2,
        Visual::Bars(b) => b.len() as u16 + 1,
    }
}
pub fn visual(f: &mut Frame, a: Rect, v: &Visual) {
    let width = a.width as usize;
    let lines = match v {
        Visual::None => return,
        Visual::Progress(done, total) => {
            let label = format!(" {done}/{total}");
            let room = width.saturating_sub(label.width());
            let (on, off) = bar(room, *done as f64 / (*total).max(1) as f64);
            vec![Line::from(vec![on.fg(GREEN), off.fg(LINE), label.fg(DIM)])]
        }
        Visual::Life(at) => life(at, width),
        Visual::Stages(list) => stages(list, width),
        Visual::Bars(list) => list
            .iter()
            .map(|(label, part, value, color)| {
                let room = width.saturating_sub(label.width() + value.width() + 2);
                let (on, off) = bar(room, *part);
                Line::from(vec![
                    format!("{label} ").fg(DIM),
                    on.fg(*color),
                    off.fg(LINE),
                    format!(" {value}").fg(TEXT),
                ])
            })
            .collect(),
    };
    f.render_widget(Paragraph::new(lines), a)
}
/// Six steps on one rail. A step without an event stays hollow.
fn life(at: &[Option<f64>; 6], width: usize) -> Vec<Line<'static>> {
    let cell = (width / 6).max(8);
    let mut rail = vec![];
    let mut names = vec![];
    let mut times = vec![];
    for (i, step) in Step::ALL.iter().enumerate() {
        let color = match (at[i], step) {
            (None, _) => LINE,
            (_, Step::In | Step::Await | Step::Couple) => CYAN,
            (_, Step::Execute) => GREEN,
            _ => GOLD,
        };
        let next = at.get(i + 1).copied().flatten().is_some();
        rail.push(if at[i].is_some() { "●" } else { "○" }.fg(color));
        rail.push(if i == 5 {
            "".into()
        } else if next && at[i].is_some() {
            "━".repeat(cell - 1).fg(color)
        } else {
            "┄".repeat(cell - 1).fg(LINE)
        });
        let fit = |s: String| format!("{:<cell$}", s.chars().take(cell - 1).collect::<String>());
        names.push(fit(step.name().into()).fg(if at[i].is_some() { TEXT } else { FAINT }));
        times.push(fit(at[i].map_or("—".into(), format::millis)).fg(DIM));
    }
    vec![Line::from(rail), Line::from(names), Line::from(times)]
}
fn stages(list: &[timeline::Stage], width: usize) -> Vec<Line<'static>> {
    let total = timeline::total(list).max(1.);
    let label = 24.min(width / 2);
    let room = width.saturating_sub(label + 9).max(4);
    let mut lines: Vec<_> = list
        .iter()
        .map(|s| {
            let from = ((s.start / total * room as f64) as usize).min(room - 1);
            let len = ((s.length() / total * room as f64).round() as usize).clamp(1, room - from);
            let name = format!("{}{}", if s.nested { "· " } else { "" }, stage(s.name));
            let name: String = name.chars().take(label - 1).collect();
            let color = if s.critical {
                GOLD
            } else if s.nested {
                PURPLE
            } else {
                CYAN
            };
            Line::from(vec![
                format!("{name:<label$}").fg(if s.critical { TEXT } else { DIM }),
                " ".repeat(from).into(),
                "━".repeat(len).fg(color),
                " ".repeat(room - from - len).into(),
                format!("{:>8}", format::millis(s.length())).fg(DIM),
            ])
        })
        .collect();
    lines.push(Line::from("caminho crítico em âmbar".fg(FAINT)));
    lines
}

/// Line over time with its range. Falls back to bars in a short panel.
pub fn chart(f: &mut Frame, a: Rect, values: &[f64], unit: &str) {
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(0., f64::max);
    let show = |v| format::value(v, unit);
    if a.height < 6 {
        let [top, plot] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(a);
        f.render_widget(
            Paragraph::new(format!(
                "{} a {} · {} amostras",
                show(low),
                show(high),
                values.len()
            ))
            .fg(DIM),
            top,
        );
        let keep = values.len().saturating_sub(plot.width as usize);
        let data: Vec<_> = values[keep..]
            .iter()
            .map(|v| (v.max(0.) * 1000.) as u64)
            .collect();
        f.render_widget(
            Sparkline::default()
                .data(&data)
                .style(Style::new().fg(CYAN)),
            plot,
        );
        return;
    }
    let points: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, v)| (i as f64, *v))
        .collect();
    let pad = ((high - low) * 0.1).max(high.abs() * 0.01).max(1e-6);
    let bounds = [(low - pad).max(0.), high + pad];
    let end = (values.len().max(2) - 1) as f64;
    f.render_widget(
        Chart::new(vec![
            Dataset::default()
                .marker(symbols::Marker::Braille)
                .graph_type(GraphType::Line)
                .style(CYAN)
                .data(&points),
        ])
        .style(Style::new().bg(PANEL))
        .x_axis(
            Axis::default()
                .bounds([0., end])
                .style(LINE)
                .labels(["1".fg(DIM), values.len().to_string().fg(DIM)]),
        )
        .y_axis(
            Axis::default()
                .bounds(bounds)
                .style(LINE)
                .labels([show(low).fg(DIM), show(high).fg(DIM)]),
        ),
        a,
    )
}
