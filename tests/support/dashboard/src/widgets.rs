use crate::{sources::Row, theme::*};
use ratatui::{prelude::*, widgets::*};
use unicode_width::UnicodeWidthStr;
pub fn panel(f: &mut Frame, area: Rect, name: &str, focus: bool) -> Rect {
    let b = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if focus { BLUE } else { LINE })
        .title(format!(" {name} ").fg(if focus { CYAN } else { TEXT }))
        .bg(PANEL);
    let inner = b.inner(area);
    f.render_widget(b, area);
    inner
}
pub fn row(f: &mut Frame, area: Rect, item: &Row, selected: bool) {
    let n = if area.width < 28 {
        0
    } else {
        (item.state.width() as u16).min(area.width / 2)
    };
    let [title, status_area] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(n)]).split(area)[..]
    else {
        return;
    };
    let bg = if selected { LINE } else { PANEL };
    let color = if item.group {
        BLUE
    } else if selected {
        CYAN
    } else {
        TEXT
    };
    f.render_widget(
        Paragraph::new(format!(
            "{} {}",
            if selected { "›" } else { " " },
            item.title
        ))
        .fg(color)
        .bg(bg),
        title,
    );
    f.render_widget(
        Paragraph::new(item.state.as_str())
            .right_aligned()
            .fg(status(&item.state))
            .bg(bg),
        status_area,
    )
}
pub fn chart(f: &mut Frame, a: Rect, values: &[f64]) {
    let samples: Vec<_> = values.iter().map(|v| (v * 1000.) as u64).collect();
    f.render_widget(
        Sparkline::default()
            .data(&samples)
            .style(Style::new().fg(CYAN)),
        a,
    )
}
