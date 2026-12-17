use crate::{
    collect::Page,
    studio::Studio,
    theme::{MONO, t},
    ui::*,
};
use aether_admin::{
    board::normalize,
    library::{self, Block, Document, Inline, Mark},
};
use gpui::{
    AnyElement, App, Context, FontWeight, HighlightStyle, InteractiveText, ObjectFit, SharedString,
    StyledText, UnderlineStyle, Window, div, img, prelude::*, px,
};
use std::{path::PathBuf, sync::Arc};

type Key = (Option<String>, PathBuf);

impl Studio {
    /// Parses a document once, when it is chosen.
    pub fn read(&mut self, key: Key, cx: &mut Context<Self>) {
        let doc = Document {
            title: String::new(),
            section: "",
            path: key.1.clone(),
            anchor: key.0.clone(),
        };
        self.view.blocks = Arc::new(library::open(&doc));
        self.view.document = Some(key);
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    fn follow_link(&mut self, target: &str, cx: &mut Context<Self>) {
        if target.starts_with("https://") || target.starts_with("http://") {
            return cx.open_url(target);
        }
        let Some((_, base)) = self.view.document.clone() else {
            return;
        };
        let file = target.split('#').next().unwrap_or("");
        if file.is_empty() {
            return;
        }
        let path = normalize(&base.parent().unwrap_or(std::path::Path::new("")).join(file));
        // A link to one decision opens that decision.
        let anchor = target.split_once('#').and_then(|(_, a)| {
            let n = a.strip_prefix("adr-")?.split('-').next()?;
            let head = format!("ADR {n}");
            self.data
                .docs
                .iter()
                .find(|d| {
                    d.path == path && d.anchor.as_ref().is_some_and(|x| x.starts_with(&head))
                })?
                .anchor
                .clone()
        });
        if path.extension().is_some_and(|e| e == "md") && path.is_file() {
            self.read((anchor, path), cx);
        } else if path.is_file() {
            self.edit(path, cx);
        } else {
            cx.reveal_path(&std::env::current_dir().unwrap_or_default().join(path));
        }
    }

    fn inline(&self, id: String, text: &Inline, cx: &mut Context<Self>) -> AnyElement {
        let mut whole = String::new();
        let mut marks = Vec::new();
        let mut links: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        for (part, mark) in text {
            let from = whole.len();
            whole.push_str(part);
            let range = from..whole.len();
            let style = match mark {
                Mark::Plain => continue,
                Mark::Strong => HighlightStyle {
                    font_weight: Some(FontWeight::SEMIBOLD),
                    color: Some(t().text),
                    ..Default::default()
                },
                Mark::Code => HighlightStyle {
                    color: Some(t().violet),
                    background_color: Some(t().field),
                    ..Default::default()
                },
                Mark::Link(to) => {
                    links.push((range.clone(), to.clone()));
                    HighlightStyle {
                        color: Some(t().cyan),
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            color: Some(t().cyan.opacity(0.4)),
                            wavy: false,
                        }),
                        ..Default::default()
                    }
                }
            };
            marks.push((range, style));
        }
        let styled = StyledText::new(whole).with_highlights(marks);
        if links.is_empty() {
            return styled.into_any_element();
        }
        let this = cx.entity().downgrade();
        let ranges = links.iter().map(|l| l.0.clone()).collect();
        InteractiveText::new(SharedString::from(id), styled)
            .on_click(ranges, move |i, _: &mut Window, cx: &mut App| {
                let to = links[i].1.clone();
                let _ = this.update(cx, |this, cx| this.follow_link(&to, cx));
            })
            .into_any_element()
    }

    fn block(&self, i: usize, b: &Block, cx: &mut Context<Self>) -> AnyElement {
        let para = |d: gpui::Div| {
            d.text_size(px(13.5))
                .line_height(px(22.))
                .text_color(t().muted)
        };
        match b {
            Block::Heading(level, text) => strong(
                text.clone(),
                match level {
                    1 => 22.,
                    2 => 17.,
                    _ => 14.,
                },
            )
            .pt(px(if i == 0 {
                0.
            } else if *level < 3 {
                22.
            } else {
                12.
            }))
            .line_height(gpui::relative(1.35))
            .into_any_element(),
            Block::Text(x) => para(div())
                .child(self.inline(format!("text-{i}"), x, cx))
                .into_any_element(),
            Block::Item(depth, marker, x) => {
                let color = if marker == "✓" { t().green } else { t().sub };
                para(div().flex().gap(px(8.)))
                    .pl(px(4. + *depth as f32 * 18.))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(14.))
                            .text_color(color)
                            .child(marker.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.inline(format!("item-{i}"), x, cx)),
                    )
                    .into_any_element()
            }
            Block::Quote(x) => para(div())
                .px(px(16.))
                .py(px(10.))
                .border_l_2()
                .border_color(t().amber)
                .rounded(px(4.))
                .bg(t().field)
                .child(self.inline(format!("quote-{i}"), x, cx))
                .into_any_element(),
            Block::Code(x) => div()
                .named(("code", i))
                .p(px(14.))
                .rounded(px(6.))
                .bg(t().field)
                .overflow_x_scroll()
                .font_family(MONO)
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(t().text)
                .children(x.lines().map(|l| {
                    div().whitespace_nowrap().child(if l.is_empty() {
                        " ".to_string()
                    } else {
                        l.to_string()
                    })
                }))
                .into_any_element(),
            Block::Table(rows) => {
                let widest = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                // A column takes room by its longest word count, within limits.
                let weight: Vec<f32> = (0..widest)
                    .map(|c| {
                        rows.iter()
                            .filter_map(|r| r.get(c))
                            .map(|x| x.iter().map(|p| p.0.chars().count()).sum::<usize>())
                            .max()
                            .unwrap_or(1)
                            .clamp(8, 60) as f32
                    })
                    .collect();
                let all: f32 = weight.iter().sum();
                col()
                    .border_t_1()
                    .border_color(t().line)
                    .children(rows.iter().take(200).enumerate().map(|(r, cells)| {
                        div()
                            .flex()
                            .border_b_1()
                            .border_color(t().line)
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(if r == 0 { t().text } else { t().muted })
                            .children(cells.iter().enumerate().map(|(c, x)| {
                                div()
                                    .w(gpui::relative(weight[c] / all))
                                    .min_w_0()
                                    .py(px(7.))
                                    .pr(px(12.))
                                    .when(r == 0, |d| d.font_weight(FontWeight::MEDIUM))
                                    .child(self.inline(format!("cell-{i}-{r}-{c}"), x, cx))
                            }))
                    }))
                    .into_any_element()
            }
            Block::Image(alt, path) => {
                let full = std::env::current_dir().unwrap_or_default().join(path);
                col()
                    .gap(px(6.))
                    .child(
                        img(full)
                            .max_w_full()
                            .max_h(px(420.))
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(small(alt.clone()))
                    .into_any_element()
            }
            Block::Rule => rule().my(px(8.)).into_any_element(),
        }
    }

    pub fn documentation(&mut self, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let docs = self.data.docs.clone();
        if self.view.document.is_none() {
            let first = docs
                .iter()
                .find(|d| d.path.ends_with("qgk.md"))
                .or(docs.first())
                .map(|d| (d.anchor.clone(), d.path.clone()));
            match first {
                Some(k) => self.read(k, cx),
                None => return body("Reading the index").into_any_element(),
            }
        }
        let needle = self.inputs.docs.read(cx).text().to_lowercase();
        let current = self.view.document.clone().unwrap_or_default();
        let mut index = col().child(field(&self.inputs.docs, 262.).max_w_full());
        let mut sections: Vec<&str> = docs.iter().map(|d| d.section).collect();
        sections.dedup();
        for s in sections {
            let of: Vec<_> = docs
                .iter()
                .filter(|d| d.section == s && d.title.to_lowercase().contains(&needle))
                .collect();
            if of.is_empty() {
                continue;
            }
            let holds = of
                .iter()
                .any(|d| (&d.anchor, &d.path) == (&current.0, &current.1));
            let open = !needle.is_empty() || self.view.open.contains(&format!("docs:{s}")) || holds;
            let limit = if open { 200 } else { 5 };
            let total = of.len();
            index = index.child(
                label(if total > 5 {
                    format!("{s} · {total}")
                } else {
                    s.into()
                })
                .pt(px(20.))
                .pb(px(6.)),
            );
            for (i, d) in of.into_iter().take(limit).enumerate() {
                let k: Key = (d.anchor.clone(), d.path.clone());
                let on = k == current;
                index = index.child(
                    row()
                        .named(SharedString::from(format!("doc-{s}-{i}")))
                        .h(px(28.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .text_size(px(12.5))
                        .text_color(if on { t().text } else { t().muted })
                        .when(on, |d| d.bg(t().raised))
                        .hover(|s| s.text_color(t().text))
                        .cursor_pointer()
                        .child(div().min_w_0().truncate().child(d.title.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| this.read(k.clone(), cx))),
                );
            }
            if total > limit {
                let key = format!("docs:{s}");
                index = index.child(
                    div()
                        .named(SharedString::from(key.clone()))
                        .px(px(8.))
                        .py(px(4.))
                        .cursor_pointer()
                        .text_size(px(11.))
                        .text_color(t().cyan)
                        .child(format!("{} more", total - limit))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.view.open.insert(key.clone());
                            cx.notify();
                        })),
                );
            }
        }
        let blocks = self.view.blocks.clone();
        let file = current.1.clone();
        let page =
            col()
                .gap(px(12.))
                .child(
                    row()
                        .gap(px(12.))
                        .child(
                            mono(current.1.display().to_string())
                                .min_w_0()
                                .truncate()
                                .text_color(t().sub),
                        )
                        .child(link("edit", "Open in editor").on_click(
                            cx.listener(move |this, _, _, cx| this.edit(file.clone(), cx)),
                        )),
                )
                .when(blocks.is_empty(), |d| {
                    d.child(empty(
                        "Nothing to show",
                        "The file is empty, or it is outside this checkout.",
                    ))
                })
                .children(
                    blocks
                        .iter()
                        .take(900)
                        .enumerate()
                        .map(|(i, b)| self.block(i, b, cx)),
                );
        if narrow {
            return col()
                .gap(px(28.))
                .child(page)
                .child(index)
                .into_any_element();
        }
        let heads: Vec<_> = blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Block::Heading(l, x) if *l < 4 => Some((i, *l, x.clone())),
                _ => None,
            })
            .take(28)
            .collect();
        let inspector = current.1.ends_with("qgk.md");
        let side = col()
            .child(label("On this page").pb(px(6.)))
            .children(heads.into_iter().map(|(_, level, text)| {
                div()
                    .py(px(4.))
                    .pl(px(f32::from(level.saturating_sub(1)) * 12.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(if level == 1 { t().cyan } else { t().muted })
                    .child(text)
            }))
            .when(inspector, |d| {
                d.child(label("Related").pt(px(18.)).pb(px(6.))).child(
                    link("to-qgk", "QGK Inspector")
                        .on_click(cx.listener(|this, _, _, cx| this.go(Page::Qgk, cx))),
                )
            })
            .child(
                small(format!(
                    "Rendered from the repository at {}.",
                    self.data.build.revision
                ))
                .pt(px(20.)),
            );
        div()
            .flex()
            .gap(px(32.))
            .child(div().flex_none().w(px(262.)).child(index))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(32.))
                    .border_l_1()
                    .border_color(t().line)
                    .child(page),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(230.))
                    .pl(px(24.))
                    .border_l_1()
                    .border_color(t().line)
                    .child(side),
            )
            .into_any_element()
    }
}
