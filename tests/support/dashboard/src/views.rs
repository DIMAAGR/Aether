use crate::{
    rows,
    sources::{Row, Visual, ago},
    state::*,
    theme::*,
    widgets::*,
};
use aether_admin::format;
use ratatui::{prelude::*, widgets::*};
use unicode_width::UnicodeWidthStr;
pub const TABS: [&str; 7] = [
    "Overview",
    "Tests",
    "Apps",
    "Performance",
    "Tasks",
    "Logs",
    "Runtime",
];
/// Cards of the Overview take the rows only a tall terminal can spare.
const CARDS: u16 = 5;

pub fn draw(f: &mut Frame, s: &mut State) {
    let area = f.area();
    let w = area.width;
    f.render_widget(Block::default().bg(BG).fg(TEXT), area);
    let top = if area.height >= 12 && w >= 60 && !s.compact {
        3
    } else {
        1
    };
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(top),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);
    header(f, s, head);
    if top == 3 {
        progress(f, s, Rect::new(0, head.y + 1, w, 1));
    }
    let rows = s.rows();
    if s.follow
        && s.tab == TESTS
        && !s.picker
        && !s.editing
        && s.focus == 0
        && s.overlay.is_empty()
        && let Some(index) = rows.iter().position(|r| r.state == "RUNNING")
    {
        s.pos = index;
    }
    if s.follow && s.tab == LOGS && !s.picker && !s.causes() {
        s.pos = rows.len().saturating_sub(1)
    }
    s.pos = s.pos.min(rows.len().saturating_sub(1));
    let r = &s
        .current(&rows)
        .unwrap_or_else(|| Row::new("Sem registros", "—", empty(s)));
    if s.tab == TESTS && !s.picker {
        s.details.select(&s.run.path(), r);
    }
    s.cards.clear();
    let mut body = body;
    if s.tab == OVERVIEW && !s.picker && !s.compact && body.height >= 20 && w >= 100 {
        let [top, rest] =
            Layout::vertical([Constraint::Length(CARDS), Constraint::Fill(1)]).areas(body);
        cards(f, s, top);
        body = rest;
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
            // Lines of a log need the width more than the history does.
            let split = match s.tab {
                LOGS if !s.picker => [56, 26],
                OVERVIEW => [36, 30],
                _ => [40, 36],
            };
            parts = Layout::horizontal([
                Constraint::Percentage(split[0]),
                Constraint::Percentage(split[1]),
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
        list(f, s, parts[0], &rows);
    }
    if parts[1].width > 0 {
        details(f, s, parts[1], r);
    }
    if parts[2].width > 0 {
        side(f, s, parts[2], r, &rows);
    }
    footer(f, s, foot, r);
    if !s.overlay.is_empty() {
        let lines = s.overlay.lines().count() as u16;
        let longest = s.overlay.lines().map(UnicodeWidthStr::width).max();
        let a = center(
            body,
            longest.unwrap_or(0) as u16 + 4,
            lines.saturating_add(2),
        );
        f.render_widget(Clear, a);
        let inner = panel(f, a, "Aether  Esc voltar", true).inner(Margin::new(1, 0));
        f.render_widget(
            Paragraph::new(s.overlay.as_str())
                .fg(TEXT)
                .wrap(Wrap { trim: false })
                .scroll((s.scroll, 0)),
            inner,
        )
    }
    palette(f, s, area);
}
/// Wide enough for the content, never wider than the screen.
fn center(area: Rect, width: u16, height: u16) -> Rect {
    let (width, height) = (width.max(40).min(area.width), height.min(area.height));
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 3,
        width,
        height,
    )
}

fn empty(s: &State) -> &'static str {
    match s.tab {
        _ if s.picker => "Nenhum lote local. Rode aether test",
        TASKS_TAB => "tasks/README.md não foi lido nesta pasta",
        LOGS if s.causes() && s.filter == 0 && s.query.is_empty() => {
            "Nenhuma falha nos registros das últimas sessões"
        }
        RUNTIME => "Nenhuma sessão registrada. Abra um app com aether run",
        _ if s.filter != 0 || !s.query.is_empty() => "Nada corresponde ao filtro. Esc limpa",
        _ => "h  selecionar campanha",
    }
}

fn header(f: &mut Frame, s: &mut State, area: Rect) {
    let w = area.width;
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
            label.fg(BG).bg(CYAN).bold()
        } else {
            label.fg(DIM)
        });
    }
    if w >= x + 20 {
        nav.push(format!("   {}", s.meta).fg(FAINT))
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
        area,
    );
}

fn counts(s: &State) -> [usize; 4] {
    ["APPROVED", "FAILED", "BLOCKED", "RUNNING"]
        .map(|k| s.run.cases.iter().filter(|v| v["status"] == k).count())
}
fn progress(f: &mut Frame, s: &State, a: Rect) {
    let [good, bad, blocked, running] = counts(s);
    let (n, done) = (s.run.cases.len(), s.settled());
    let [meter, label] =
        Layout::horizontal([Constraint::Percentage(22), Constraint::Fill(1)]).areas(a);
    let text = format!(" {done}/{n} ");
    let room = (meter.width as usize).saturating_sub(text.len() + 1);
    let (on, off) = bar(room, done as f64 / n.max(1) as f64);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            " ".into(),
            on.fg(if bad > 0 { RED } else { GREEN }),
            off.fg(LINE),
            text.fg(TEXT),
        ])),
        meter,
    );
    let mut all = vec![
        format!(" ✓ {good} ").fg(GREEN),
        format!("× {bad} ").fg(if bad > 0 { RED } else { FAINT }),
        format!("⊘ {blocked} ").fg(if blocked > 0 { GOLD } else { FAINT }),
        format!("▶ {running} ").fg(if running > 0 { CYAN } else { FAINT }),
        format!(
            "{} · {} · {} agentes  {}",
            s.run.status(),
            format::seconds(s.run.displayed_elapsed()),
            s.active(),
            s.run.name
        )
        .fg(DIM),
    ];
    let live = s.sessions.live().count();
    if live > 0 {
        all.insert(0, format!(" ● {live} ao vivo ").fg(GREEN));
    }
    f.render_widget(Paragraph::new(Line::from(all)), label)
}

/// Runtime, tests, project and startup at a glance. Each opens its tab.
fn cards(f: &mut Frame, s: &mut State, area: Rect) {
    let parts: [Rect; 4] = Layout::horizontal([Constraint::Fill(1); 4]).areas(area);
    for (a, (name, tab)) in parts.into_iter().zip([
        ("Runtime", RUNTIME),
        ("Testes", TESTS),
        ("Projeto", TASKS_TAB),
        ("Início até o app", PERFORMANCE),
    ]) {
        s.cards.push((a, tab));
        let a = panel(f, a, name, false).inner(Margin::new(1, 0));
        let width = a.width as usize;
        let lines = match tab {
            RUNTIME => runtime_card(s),
            TESTS => {
                let [good, bad, blocked, _] = counts(s);
                let (on, off) = bar(width, s.settled() as f64 / s.run.cases.len().max(1) as f64);
                vec![
                    Line::from(vec![
                        good.to_string().fg(GREEN).bold(),
                        " aprovados  ".fg(DIM),
                        bad.to_string().fg(if bad > 0 { RED } else { TEXT }).bold(),
                        " falhas  ".fg(DIM),
                        blocked
                            .to_string()
                            .fg(if blocked > 0 { GOLD } else { TEXT })
                            .bold(),
                        " bloqueados".fg(DIM),
                    ]),
                    Line::from(vec![on.fg(if bad > 0 { RED } else { GREEN }), off.fg(LINE)]),
                    trend(s),
                ]
            }
            TASKS_TAB => project_card(s, width),
            _ => {
                let best = s
                    .series
                    .iter()
                    .find(|x| x.id == "local-codec/startup-time-to-application");
                match best.and_then(|x| Some((x, x.stats()?))) {
                    Some((x, t)) => {
                        let mut line = vec![format::value(t.median, x.unit).fg(TEXT).bold()];
                        if let Some(v) = x.versus() {
                            line.push(format!("  {:+.1}%", v * 100.).fg(if v <= 0. {
                                GREEN
                            } else {
                                GOLD
                            }));
                        }
                        vec![
                            Line::from(line),
                            Line::from(
                                format!("p95 {} · n={}", format::value(t.p95, x.unit), t.n).fg(DIM),
                            ),
                            Line::from(format!("série {}", x.group()).fg(FAINT)),
                        ]
                    }
                    None => vec![Line::from("Sem série registrada".fg(DIM))],
                }
            }
        };
        f.render_widget(Paragraph::new(lines), a);
    }
}
fn runtime_card(s: &State) -> Vec<Line<'static>> {
    if let Some(x) = s.sessions.live().next() {
        let mut lines = vec![Line::from(vec![
            "● ".fg(GREEN),
            rows::name(x).fg(TEXT).bold(),
            format!("  {}", format::seconds(x.elapsed() / 1000.)).fg(DIM),
        ])];
        if let Some(l) = s.meter.usage.get(&x.id) {
            lines.push(Line::from(
                format!(
                    "{} · {} processos · {} threads",
                    format::bytes(l.footprint()),
                    l.processes.len(),
                    l.threads()
                )
                .fg(TEXT),
            ));
            lines.push(Line::from(
                format!(
                    "CPU {}",
                    l.now().map_or("medindo".into(), |c| format!("{c:.0}%"))
                )
                .fg(DIM),
            ));
        }
        return lines;
    }
    let mut lines = vec![match s.sessions.unread().next() {
        Some(r) if r.private => {
            Line::from(vec!["● ".fg(GREEN), "Sessão privada ativa".fg(TEXT).bold()])
        }
        Some(r) => Line::from(vec![
            "● ".fg(GREEN),
            format!("Abrindo {}", r.title()).fg(TEXT).bold(),
        ]),
        None => Line::from(vec!["○ ".fg(FAINT), "Nenhuma sessão ativa".fg(TEXT)]),
    }];
    if let Some(x) = s.sessions.items.first() {
        lines.push(Line::from(
            format!("Última {} · {}", rows::name(x), ago(x.started)).fg(DIM),
        ));
        lines.push(Line::from(
            format!(
                "{} em {}",
                rows::life(x),
                format::seconds(x.duration / 1000.)
            )
            .fg(FAINT),
        ));
    }
    lines
}
/// Recent batches, oldest first. Height is the share that passed.
fn trend(s: &State) -> Line<'static> {
    let mut line: Vec<Span> = s
        .past
        .batches
        .iter()
        .filter(|b| b.total > 0)
        .take(16)
        .map(|b| {
            if b.get("FAILED") > 0 {
                "▃".fg(RED)
            } else {
                "█".fg(GREEN)
            }
        })
        .collect();
    line.reverse();
    if line.is_empty() {
        return Line::from("Sem histórico local".fg(FAINT));
    }
    line.push(" últimos lotes".fg(FAINT));
    Line::from(line)
}
fn project_card(s: &State, width: usize) -> Vec<Line<'static>> {
    let Some(m) = s.board.current() else {
        return vec![Line::from("Quadro não lido nesta pasta".fg(DIM))];
    };
    let (done, total) = s.board.progress(m);
    let (on, off) = bar(width, done as f64 / total.max(1) as f64);
    let active = s
        .board
        .tasks
        .iter()
        .filter(|t| t.stage == aether_admin::board::Stage::Active)
        .count();
    vec![
        Line::from(vec![
            m.code.clone().fg(TEXT).bold(),
            format!("  {done} de {total} tarefas").fg(DIM),
        ]),
        Line::from(vec![on.fg(CYAN), off.fg(LINE)]),
        Line::from(format!("{active} em andamento · {} agentes", s.active()).fg(DIM)),
    ]
}

fn list(f: &mut Frame, s: &mut State, area: Rect, rows: &[Row]) {
    let title = if s.picker { "Campanhas" } else { TABS[s.tab] };
    let mut note = if s.tab == TESTS && !s.picker {
        let n = s.run.cases.len();
        format!("{n} {}", if n == 1 { "caso" } else { "casos" })
    } else {
        let at = if rows.is_empty() { 0 } else { s.pos + 1 };
        format!("{at} / {}", rows.len())
    };
    if s.filter != 0 {
        note += &format!(" · {}", s.filter_name())
    }
    if s.causes() && s.tab == LOGS && !s.picker {
        note += " · falhas por causa";
    }
    if matches!(s.tab, TESTS | TASKS_TAB) && !s.picker {
        note += match s.grouping() {
            Grouping::Owner => "",
            Grouping::State => " · por estado",
            Grouping::List => " · lista",
        }
    }
    let a = panel(f, area, &format!("{title}  {note}"), s.focus == 0);
    let height = a.height as usize;
    s.offset = s
        .offset
        .min(s.pos)
        .min(rows.len().saturating_sub(height))
        .max((s.pos + 1).saturating_sub(height));
    for (i, r) in rows.iter().enumerate().skip(s.offset).take(height) {
        row(
            f,
            Rect::new(a.x, a.y + (i - s.offset) as u16, a.width, 1),
            r,
            i == s.pos,
        )
    }
    if rows.is_empty() {
        f.render_widget(
            Paragraph::new(format!(" {}", empty(s)))
                .fg(DIM)
                .wrap(Wrap { trim: false }),
            a,
        )
    } else if rows.len() > height {
        let mut at = ScrollbarState::new(rows.len() - height).position(s.offset);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(None)
                .thumb_style(FAINT),
            area.inner(Margin::new(0, 1)),
            &mut at,
        );
    }
}

fn details(f: &mut Frame, s: &mut State, area: Rect, r: &Row) {
    let a = panel(f, area, "Detalhes", s.focus == 1).inner(Margin::new(1, 0));
    if !s.details.items.is_empty() {
        return s.details.draw(f, a, r, s.focus == 1);
    }
    let subtasks = (s.tab == TASKS_TAB && !s.picker)
        .then(|| s.subtasks.get(&r.key))
        .flatten();
    let checks = subtasks.map_or(String::new(), crate::sources::checklist);
    let wide = match (&r.visual, checks.is_empty()) {
        (v, true) => height(v),
        _ => 2,
    };
    let top = if a.height > wide + 6 { wide } else { 0 };
    let chart_height = match a.height {
        _ if r.samples.len() < 2 => 0,
        0..=10 => 0,
        11..=24 => 4,
        _ => 9,
    };
    let [shape, text, graph] = Layout::vertical([
        Constraint::Length(top),
        Constraint::Fill(1),
        Constraint::Length(chart_height),
    ])
    .areas(a);
    if top > 0 {
        match subtasks.map(|d| d.tally(None)).filter(|t| t.total() > 0) {
            Some(t) => visual(f, shape, &Visual::Progress(t.done, t.total())),
            None => visual(f, shape, &r.visual),
        }
    }
    let file = r.file.display().to_string();
    let mut detail = format!("{checks}{}", r.detail.trim_end());
    if !detail.contains(&file) {
        detail += &format!("\n\n{file}")
    }
    f.render_widget(
        Paragraph::new(prose(&r.title, &r.state, &detail))
            .wrap(Wrap { trim: false })
            .scroll((if s.focus == 1 { s.scroll } else { 0 }, 0)),
        text,
    );
    if graph.height > 0 {
        chart(f, graph, &r.samples, r.unit)
    }
}

/// What the tab needs beside its list.
fn side(f: &mut Frame, s: &State, area: Rect, r: &Row, rows: &[Row]) {
    let scroll = (if s.focus == 2 { s.scroll } else { 0 }, 0);
    let name = match s.tab {
        _ if s.picker => "Atividade",
        TASKS_TAB => "Publicações",
        LOGS => "Resumo",
        RUNTIME => "Recursos",
        _ => "Atividade",
    };
    let a = panel(f, area, name, s.focus == 2).inner(Margin::new(1, 0));
    let width = a.width as usize;
    let mut lines = vec![];
    if !s.notice.is_empty() {
        lines.push(Line::from(s.notice.clone().fg(CYAN)));
        lines.push(Line::default());
    }
    let mut wrap = false;
    match s.tab {
        OVERVIEW if !s.picker => {
            lines.extend(s.host.lines().map(|l| Line::from(l.to_string().fg(DIM))));
            lines.push(Line::default());
            for (at, color, text) in crate::rows::activity(s) {
                lines.push(Line::from(vec![
                    "● ".fg(color),
                    format!("{:<7}", ago(at).trim_start_matches("há ")).fg(FAINT),
                    clip(&text, width.saturating_sub(9)).fg(TEXT),
                ]));
            }
        }
        TASKS_TAB if !s.picker => {
            wrap = true;
            if s.agents.is_empty() {
                lines.push(Line::from("Nenhuma publicação de aether task".fg(DIM)));
            }
            for v in s.latest().into_iter().take(24) {
                lines.push(Line::from(vec![
                    "● ".fg(status(crate::sources::presence(v))),
                    crate::journal::field(v, "task").fg(TEXT).bold(),
                ]));
                lines.push(Line::from(crate::sources::agent(v).fg(DIM)));
                lines.push(Line::default());
            }
        }
        LOGS if !s.picker => lines.extend(summary(rows, width)),
        RUNTIME if !s.picker => lines.extend(resources(s, r, width)),
        _ => {
            wrap = true;
            lines.push(Line::from(s.run.name.clone().fg(DIM)));
            lines.push(Line::default());
            for entry in s.run.feed.iter().rev().take(60) {
                let state = entry.rsplit("  ").next().unwrap_or("");
                let rest = entry.strip_suffix(state).unwrap_or(entry);
                lines.push(Line::from(vec![
                    match state {
                        "APPROVED" => "✓ ",
                        "FAILED" => "× ",
                        "BLOCKED" => "⊘ ",
                        "RUNNING" => "▶ ",
                        _ => "· ",
                    }
                    .fg(status(state)),
                    rest.trim_end().to_string().fg(DIM),
                ]));
            }
        }
    }
    let mut text = Paragraph::new(lines);
    if wrap {
        text = text.wrap(Wrap { trim: false })
    }
    f.render_widget(text.scroll(scroll), a)
}
fn meter(label: &str, value: String, part: f64, color: Color, width: usize) -> [Line<'static>; 2] {
    let gap = width.saturating_sub(label.chars().count() + value.chars().count());
    let (on, off) = bar(width, part);
    [
        Line::from(vec![
            label.to_string().fg(TEXT),
            " ".repeat(gap).into(),
            value.fg(DIM),
        ]),
        Line::from(vec![on.fg(color), off.fg(LINE)]),
    ]
}
/// Records by severity and by origin.
fn summary(all: &[Row], width: usize) -> Vec<Line<'static>> {
    let total = all.len().max(1) as f64;
    let mut lines = vec![];
    for (name, color) in [("ERROR", RED), ("WARN", GOLD), ("INFO", CYAN)] {
        let n = all
            .iter()
            .filter(|r| !r.group && (r.state == name || r.tags.contains(&name)))
            .count();
        lines.extend(meter(name, n.to_string(), n as f64 / total, color, width));
    }
    lines.push(Line::default());
    for name in ["executor", "runtime", "app", "admin"] {
        let n = all.iter().filter(|r| r.tags.contains(&name)).count();
        if n > 0 {
            lines.extend(meter(name, n.to_string(), n as f64 / total, PURPLE, width));
        }
    }
    lines
}
/// Memory and CPU of the session under the cursor, largest first.
fn resources(s: &State, r: &Row, width: usize) -> Vec<Line<'static>> {
    let Some(x) = s.sessions.items.iter().find(|x| r.key.contains(&x.id)) else {
        return vec![Line::from("Nenhuma sessão selecionada".fg(DIM))];
    };
    let live = s.meter.usage.get(&x.id).filter(|l| !l.processes.is_empty());
    let mut all: Vec<(String, u64, f64)> = match live {
        Some(l) => l
            .processes
            .iter()
            .map(|p| {
                (
                    p.name.clone(),
                    p.usage.footprint,
                    p.cpu.unwrap_or(0.).into(),
                )
            })
            .collect(),
        None => x
            .workers
            .iter()
            .filter_map(|w| {
                let s = w.last.as_ref()?;
                Some((w.name.clone(), s.footprint, s.cpu_ms))
            })
            .collect(),
    };
    if all.is_empty() {
        return vec![
            Line::from("Sem amostras".fg(TEXT)),
            Line::from("Este regime ainda não as publica".fg(DIM)),
            Line::from("Isso não significa consumo zero".fg(DIM)),
        ];
    }
    let mut lines = vec![Line::from(
        if live.is_some() {
            "agora"
        } else {
            "última amostra de cada processo"
        }
        .fg(FAINT),
    )];
    all.sort_by_key(|p| std::cmp::Reverse(p.1));
    let memory: u64 = all.iter().map(|p| p.1).sum();
    lines.push(Line::from(vec![
        "Memória  ".fg(TEXT).bold(),
        format::bytes(memory).fg(CYAN),
    ]));
    let top = all.first().map_or(1, |p| p.1.max(1)) as f64;
    for (name, bytes, _) in all.iter().take(8) {
        lines.extend(meter(
            name,
            format::bytes(*bytes),
            *bytes as f64 / top,
            CYAN,
            width,
        ));
    }
    all.sort_by(|a, b| b.2.total_cmp(&a.2));
    let show = |v: f64| {
        if live.is_some() {
            format!("{v:.1}%")
        } else {
            format::millis(v)
        }
    };
    lines.push(Line::default());
    lines.push(Line::from(vec![
        "CPU  ".fg(TEXT).bold(),
        show(all.iter().map(|p| p.2).sum()).fg(GREEN),
    ]));
    let top = all.first().map_or(1., |p| p.2.max(1e-6));
    for (name, _, cpu) in all.iter().take(8) {
        lines.extend(meter(name, show(*cpu), cpu / top, GREEN, width));
    }
    lines
}

/// Keys that do something on the selected row come first.
fn footer(f: &mut Frame, s: &State, area: Rect, r: &Row) {
    let text = if s.editing || !s.query.is_empty() {
        Line::from(format!(" /{}   Esc limpar", s.query).fg(CYAN))
    } else if s.pinned && !s.picker && s.notice.is_empty() {
        Line::from(
            if let Some(latest) = s.names.first().filter(|name| **name != s.run.name) {
                format!(" Lote fixado · a acompanhar o mais recente  {latest}")
            } else {
                format!(" Lote fixado · a voltar ao vivo  {}", s.run.name)
            }
            .fg(CYAN),
        )
    } else if !s.notice.is_empty() {
        Line::from(format!(" {}", s.notice).fg(CYAN))
    } else {
        let mut keys: Vec<(&str, &str)> = vec![];
        if s.picker {
            keys.extend([("↵", "anexar"), ("a", "ao vivo"), ("Esc", "voltar")]);
        } else {
            if r.group {
                keys.push(("espaço", "abrir ou fechar"));
            }
            if !r.app.is_empty() {
                keys.push(("x", "abrir app"));
            }
            if matches!(s.tab, OVERVIEW..=APPS) && !r.group && crate::journal::id(&r.key) {
                keys.extend([("r", "repetir"), ("l", "log")]);
            }
            if s.tab == LOGS && !s.causes() {
                keys.push(("espaço", if s.follow { "pausar" } else { "FOLLOW" }));
            }
            if matches!(s.tab, TESTS | TASKS_TAB) {
                keys.push(("g", "agrupar"));
            }
            if s.tab == LOGS {
                keys.push(("g", if s.causes() { "registros" } else { "falhas" }));
                if s.causes() && !r.group {
                    keys.push(("l", "log"));
                }
            }
            keys.extend([("f", "filtrar"), ("/", "buscar"), ("h", "lotes")]);
        }
        keys.extend([("^P", "paleta"), ("?", "ajuda"), ("q", "sair")]);
        let mut spans = vec![" ".into()];
        for (key, label) in keys {
            spans.push(key.to_string().fg(CYAN).bold());
            spans.push(format!(" {label}   ").fg(DIM));
        }
        Line::from(spans)
    };
    f.render_widget(Paragraph::new(text).bg(RAISED), area);
}

fn palette(f: &mut Frame, s: &State, area: Rect) {
    let Some(p) = &s.palette else { return };
    let found = p.found();
    let a = center(area, 72, 18);
    f.render_widget(Clear, a);
    let a = panel(f, a, "Ir para  ↵ escolher · Esc fechar", true);
    let [query, body] = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(a);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            " › ".fg(CYAN),
            p.query.clone().fg(TEXT),
            "▏".fg(CYAN),
        ])),
        query,
    );
    let room = body.height as usize;
    let from = (p.pos + 1).saturating_sub(room);
    for (i, item) in found.iter().enumerate().skip(from).take(room) {
        row(
            f,
            Rect::new(body.x, body.y + (i - from) as u16, body.width, 1),
            &Row::new(&item.label, &item.hint, ""),
            i == p.pos,
        );
    }
    if found.is_empty() {
        f.render_widget(Paragraph::new(" Nada encontrado").fg(DIM), body);
    }
}
