use crate::{sources::Row, state::State, theme::*, widgets::*};
use ratatui::{prelude::*, widgets::*};
pub const TABS: [&str; 6] = ["Overview", "Tests", "Apps", "Performance", "Tasks", "Logs"];
pub fn draw(f: &mut Frame, s: &mut State) {
    let area = f.area();
    let w = area.width;
    f.render_widget(Block::default().bg(BG).fg(TEXT), area);
    let top = if area.height >= 12 && w >= 60 && !s.compact {
        3
    } else {
        1
    };
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(top),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let mut nav = vec![" ◆ Aether ".fg(CYAN).bold()];
    s.links.clear();
    let mut x = 10;
    for (i, t) in TABS.iter().enumerate() {
        let label = if w < 103 && i != s.tab {
            format!(" {} ", i + 1)
        } else {
            format!(" {} {t} ", i + 1)
        };
        let end = x + label.len() as u16;
        s.links.push((x, end));
        x = end;
        nav.push(if i == s.tab {
            label.fg(BG).bg(BLUE).bold()
        } else {
            label.fg(DIM)
        });
    }
    if w >= x + 20 {
        nav.push(format!("   {}", s.meta).fg(DIM))
    }
    f.render_widget(
        Paragraph::new(if w < x + 20 {
            let short = s
                .meta
                .split("  ")
                .next()
                .unwrap_or("")
                .replace(" (build ", " #")
                .replace(')', "");
            Line::from(format!(" ◆ Aether {short}  {} {}", s.tab + 1, TABS[s.tab]).fg(CYAN))
        } else {
            Line::from(nav)
        }),
        header,
    );
    let count = |k: &str| s.run.cases.iter().filter(|v| v["status"] == k).count();
    let n = s.run.cases.len();
    let done = n - count("PENDING") - count("RUNNING");
    if top == 3 {
        let a = Rect::new(0, header.y + 1, w, 1);
        let [bar, label] =
            Layout::horizontal([Constraint::Percentage(22), Constraint::Fill(1)]).areas(a);
        f.render_widget(
            LineGauge::default()
                .ratio(done as f64 / n.max(1) as f64)
                .label(format!(" {done}/{n} "))
                .filled_style(GREEN)
                .unfilled_style(LINE),
            bar,
        );
        f.render_widget(
            Paragraph::new(Line::from(vec![
                format!(" ✓ {} ", count("APPROVED")).fg(GREEN),
                format!("× {} ", count("FAILED")).fg(RED),
                format!("⊘ {} ", count("BLOCKED")).fg(GOLD),
                format!("▶ {} ", count("RUNNING")).fg(CYAN),
                format!(
                    "{} · {:.1}s · {} agentes  {}",
                    s.run.status(),
                    s.run.displayed_elapsed(),
                    s.active(),
                    s.run.name
                )
                .fg(DIM),
            ])),
            label,
        )
    }
    let rows = s.rows();
    if s.follow
        && s.tab == 1
        && !s.picker
        && !s.editing
        && s.focus == 0
        && s.overlay.is_empty()
        && let Some(index) = rows.iter().position(|r| r.state == "RUNNING")
    {
        s.pos = index;
    }
    if s.follow && s.tab == 5 && !s.picker {
        s.pos = rows.len().saturating_sub(1)
    }
    s.pos = s.pos.min(rows.len().saturating_sub(1));
    let blank = Row::new("Sem registros", "—", "h  selecionar campanha");
    let r = rows.get(s.pos).unwrap_or(&blank);
    if s.tab == 1 && !s.picker {
        s.details.select(&s.run.path(), r);
    }
    let cols = if w < 100 || s.compact || body.height < 6 {
        1
    } else if w < 140 {
        2
    } else {
        3
    };
    let mut parts = [Rect::default(); 3];
    match cols {
        3 => {
            parts = Layout::horizontal([
                Constraint::Percentage(41),
                Constraint::Percentage(34),
                Constraint::Fill(1),
            ])
            .areas(body)
        }
        2 => {
            let [a, b] =
                Layout::horizontal([Constraint::Percentage(52), Constraint::Fill(1)]).areas(body);
            parts[0] = a;
            parts[s.focus.max(1)] = b
        }
        _ => parts[s.focus] = body,
    }
    s.areas = parts;
    if parts[0].width > 0 {
        let title = if s.picker { "Campanhas" } else { TABS[s.tab] };
        let heading = if s.tab == 1 && !s.picker {
            let n = s.run.cases.len();
            let unit = if n == 1 { "caso" } else { "casos" };
            format!("{title}  {n} {unit}  {}", s.filter_name())
        } else {
            format!(
                "{title}  {} / {}  {}",
                if rows.is_empty() { 0 } else { s.pos + 1 },
                rows.len(),
                s.filter_name()
            )
        };
        let a = panel(f, parts[0], &heading, s.focus == 0);
        s.offset = s
            .offset
            .min(s.pos)
            .max((s.pos + 1).saturating_sub(a.height as usize));
        for (i, r) in rows
            .iter()
            .enumerate()
            .skip(s.offset)
            .take(a.height as usize)
        {
            row(
                f,
                Rect::new(a.x, a.y + (i - s.offset) as u16, a.width, 1),
                r,
                i == s.pos,
            )
        }
        if rows.is_empty() {
            f.render_widget(Paragraph::new(" Sem registros · h histórico").fg(DIM), a)
        }
    }
    if parts[1].width > 0 {
        let a = panel(f, parts[1], "Detalhes", s.focus == 1);
        let [detail, graph] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(if r.samples.len() > 1 && a.height > 10 {
                4
            } else {
                0
            }),
        ])
        .areas(a);
        if !s.details.items.is_empty() {
            s.details.draw(f, detail, r, s.focus == 1)
        } else {
            let progress = if s.tab == 4 && !s.picker {
                crate::sources::checklist(&crate::journal::read(&r.file))
            } else {
                String::new()
            };
            let text = format!(
                "{}\n{}\n\n{}{}\n{}",
                r.title,
                r.state,
                progress,
                r.detail,
                r.file.display()
            );
            f.render_widget(
                Paragraph::new(text)
                    .fg(TEXT)
                    .wrap(Wrap { trim: false })
                    .scroll((if s.focus == 1 { s.scroll } else { 0 }, 0)),
                detail,
            );
        }
        if graph.height > 0 {
            chart(f, graph, &r.samples)
        }
    }
    if parts[2].width > 0 {
        let a = panel(f, parts[2], "Atividade", s.focus == 2);
        let feed = s
            .run
            .feed
            .iter()
            .rev()
            .take(30)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!(
            "{}\n{}\n{}\n\n{}\n\n{}",
            s.meta, s.host, s.run.name, s.notice, feed
        );
        f.render_widget(
            Paragraph::new(text)
                .fg(DIM)
                .wrap(Wrap { trim: false })
                .scroll((if s.focus == 2 { s.scroll } else { 0 }, 0)),
            a,
        )
    }
    let hint = if s.editing || !s.query.is_empty() {
        format!(" /{}   Esc limpar", s.query)
    } else if s.pinned && !s.picker && s.notice.is_empty() {
        if let Some(latest) = s.names.first().filter(|name| **name != s.run.name) {
            format!(" Lote fixado · a acompanhar o mais recente  {latest}")
        } else {
            format!(" Lote fixado · a voltar ao vivo  {}", s.run.name)
        }
    } else if !s.notice.is_empty() {
        format!(" {}", s.notice)
    } else {
        format!(
            " ? ajuda  / buscar  h lotes  q sair  {}  {}  {}",
            if s.tab == 5 && s.follow {
                "FOLLOW"
            } else {
                "Tab painéis"
            },
            s.run.name,
            s.meta
        )
    };
    f.render_widget(Paragraph::new(hint).fg(CYAN).bg(LINE), footer);
    if !s.overlay.is_empty() {
        let a = body.inner(Margin::new(if w > 60 { 4 } else { 0 }, 0));
        f.render_widget(Clear, a);
        let inner = panel(f, a, "Aether  ·  Esc voltar", true);
        f.render_widget(
            Paragraph::new(s.overlay.as_str())
                .fg(TEXT)
                .wrap(Wrap { trim: false })
                .scroll((s.scroll, 0)),
            inner,
        )
    }
}
