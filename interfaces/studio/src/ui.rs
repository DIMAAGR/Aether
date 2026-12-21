//! Visual vocabulary shared by every page.
use crate::{
    input::TextInput,
    theme::{MONO, t},
};
use gpui::{
    AnyElement, AnyView, App, Div, ElementId, Entity, Hsla, InteractiveElement, PathBuilder,
    Pixels, SharedString, Stateful, Window, canvas, div, linear_color_stop, linear_gradient, point,
    prelude::*, px, relative, rgb, svg,
};
use std::sync::atomic::{AtomicBool, Ordering};

static ROOMY: AtomicBool = AtomicBool::new(false);
pub fn set_roomy(on: bool) {
    ROOMY.store(on, Ordering::Relaxed);
}
/// Row height under the chosen density.
pub fn tall(base: f32) -> Pixels {
    px(base
        + if ROOMY.load(Ordering::Relaxed) {
            8.
        } else {
            0.
        })
}

pub fn row() -> Div {
    div().flex().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
/// Puts small text on the baseline of a bigger one. The layout engine only
/// aligns the boxes, whose height is 1.618 times the size of the text.
pub trait Under: Styled + Sized {
    fn under(self, big: f32, small: f32) -> Self {
        self.pb(px((big - small) * 0.46))
    }
}
impl Under for Div {}

/// An element the headless tests can find by the name it already has.
pub trait Named: InteractiveElement + Sized {
    fn named(self, id: impl Into<ElementId>) -> Stateful<Self> {
        let id = id.into();
        self.debug_selector(|| id.to_string()).id(id)
    }
}
impl Named for Div {}

pub fn icon(name: &str, size: f32, color: Hsla) -> AnyElement {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(color)
        .into_any_element()
}
pub fn mono(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(11.))
        .child(text.into())
}
/// Section heading in small capitals.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.))
        .text_color(t().sub)
        .child(text.into().to_uppercase())
}
pub fn strong(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(size))
        .text_color(t().text)
        .child(text.into())
}
pub fn small(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(t().sub)
        .child(text.into())
}
pub fn body(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(21.))
        .text_color(t().muted)
        .child(text.into())
}
pub fn dot(color: Hsla, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(color)
}
pub fn rule() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(t().line)
}
pub fn grow() -> Div {
    div().flex_1().min_w_0()
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(320.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(t().raised)
            .border_1()
            .border_color(t().line)
            .font_family(crate::theme::SANS)
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(t().text)
            .child(self.0.clone())
    }
}
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    Plain,
    Primary,
    Quiet,
}
pub fn button(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    look: Look,
) -> Stateful<Div> {
    let (bg, fg) = match look {
        Look::Plain => (t().raised, t().text),
        Look::Primary => (t().cyan, t().on_cyan),
        Look::Quiet => (gpui::transparent_black(), t().muted),
    };
    row()
        .named(id.into())
        .flex_none()
        .gap(px(6.))
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.opacity(0.85))
        .active(|s| s.opacity(0.7))
        .child(text.into())
}
/// Button with an icon before its text.
pub fn marked(
    id: &'static str,
    name: &str,
    text: impl Into<SharedString>,
    look: Look,
) -> Stateful<Div> {
    let color = if look == Look::Primary {
        t().on_cyan
    } else {
        t().text
    };
    let mut b = button(id, "", look);
    b = b
        .gap(px(0.))
        .child(div().mr(px(7.)).child(icon(name, 11., color)));
    b.child(text.into())
}
/// A control without a contract yet. It keeps its place and says why.
pub fn unavailable(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    reason: &'static str,
) -> Stateful<Div> {
    row()
        .named(id.into())
        .flex_none()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(t().line)
        .text_size(px(13.))
        .text_color(t().sub)
        .whitespace_nowrap()
        .cursor_not_allowed()
        .tooltip(tip(reason))
        .child(text.into())
}
pub fn link(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    row()
        .named(id.into())
        .flex_none()
        .gap(px(4.))
        .text_size(px(12.))
        .text_color(t().cyan)
        .cursor_pointer()
        .hover(|s| s.opacity(0.8))
        .child(text.into())
        .child(icon("arrow-right", 9., t().cyan))
}
/// Container of a segmented control.
pub fn segments() -> Div {
    row()
        .flex_none()
        .h(px(32.))
        .p(px(2.))
        .rounded(px(6.))
        .bg(t().field)
}
pub fn segment(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    row()
        .named(id.into())
        .h_full()
        .px(px(12.))
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(if on { t().text } else { t().muted })
        .when(on, |d| d.bg(t().raised))
        .cursor_pointer()
        .whitespace_nowrap()
        .child(text.into())
}
/// Filter in a row of filters.
pub fn filter(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    row()
        .named(id.into())
        .flex_none()
        .h(px(32.))
        .px(px(10.))
        .rounded(px(5.))
        .text_size(px(12.))
        .text_color(if on { t().text } else { t().muted })
        .when(on, |d| d.bg(t().raised))
        .hover(|s| s.text_color(t().text))
        .cursor_pointer()
        .whitespace_nowrap()
        .child(text.into())
}
/// Value that opens a menu.
pub fn picker(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    button(id, text, Look::Plain).child(icon("chevron-down", 10., t().muted))
}
pub fn field(input: &Entity<TextInput>, width: f32) -> Div {
    row()
        .flex_none()
        .w(px(width))
        .h(px(32.))
        .gap(px(8.))
        .px(px(12.))
        .rounded(px(6.))
        .bg(t().field)
        .text_size(px(13.))
        .text_color(t().text)
        .child(icon("magnifying-glass", 12., t().sub))
        .child(input.clone())
}
pub fn checkbox(id: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    row()
        .named(id.into())
        .flex_none()
        .justify_center()
        .size(px(13.))
        .rounded(px(2.5))
        .border_1()
        .border_color(if on { t().cyan } else { t().sub })
        .when(on, |d| d.bg(t().cyan).child(icon("check", 9., t().on_cyan)))
        .cursor_pointer()
}
pub fn toggle(id: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    row()
        .named(id.into())
        .flex_none()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded_full()
        .bg(if on { t().cyan } else { t().raised })
        .when(on, |d| d.justify_end())
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .rounded_full()
                .bg(if on { gpui::white() } else { t().muted }),
        )
}

pub fn progress(ratio: f32, color: Hsla, height: f32) -> Div {
    bar(&[(ratio, color)], height)
}
/// Stacked proportions over one track.
pub fn bar(parts: &[(f32, Hsla)], height: f32) -> Div {
    row()
        .w_full()
        .h(px(height))
        .rounded(px(height / 2.))
        .overflow_hidden()
        .bg(t().raised)
        .children(
            parts
                .iter()
                .enumerate()
                .filter(|(_, p)| p.0 > 0.)
                .map(|(i, (r, c))| {
                    // Children are not clipped to the corners of the track.
                    let before: f32 = parts[..i].iter().map(|p| p.0).sum();
                    let (first, last) = (before <= 0., parts.len() == 1 || before + r > 0.999);
                    div()
                        .h_full()
                        .flex_none()
                        .w(relative(r.clamp(0.004, 1.)))
                        .when(first, |d| d.rounded_l(px(height / 2.)))
                        .when(last, |d| d.rounded_r(px(height / 2.)))
                        .bg(*c)
                }),
        )
}
pub fn pair(key: impl Into<SharedString>, value: impl Into<SharedString>, width: f32) -> Div {
    row()
        .items_start()
        .gap(px(8.))
        .min_h(px(27.))
        .text_size(px(13.))
        .child(
            div()
                .flex_none()
                .w(px(width))
                .text_color(t().sub)
                .child(key.into()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(MONO)
                .text_size(px(12.5))
                .text_color(t().text)
                .child(value.into()),
        )
}
/// Small monospace caption over its value.
pub fn metric(key: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    col()
        .gap(px(2.))
        .font_family(MONO)
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(t().sub)
                .child(key.into()),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(t().text)
                .child(value.into()),
        )
}
pub fn notice(text: impl Into<SharedString>) -> Div {
    row()
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(t().amber)
        .child(icon("triangle-exclamation", 12., t().amber))
        .child(div().min_w_0().child(text.into()))
}
/// Honest absence: what is missing and what would produce it.
pub fn empty(title: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    col()
        .w_full()
        .items_center()
        .gap(px(6.))
        .py(px(48.))
        .child(
            div()
                .text_size(px(14.))
                .text_color(t().muted)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(t().sub)
                .child(text.into()),
        )
}

/// Application tile. The color depends only on the name.
pub fn tile(name: &str, size: f32) -> Div {
    const PAIRS: [(u32, u32); 8] = [
        (0x06b6d4, 0x2563eb),
        (0x818cf8, 0x7c3aed),
        (0x64748b, 0x334155),
        (0xfb923c, 0xf43f5e),
        (0x34d399, 0x0d9488),
        (0xfbbf24, 0xea580c),
        (0xf87171, 0xdc2626),
        (0x38bdf8, 0x0891b2),
    ];
    let key = name
        .bytes()
        .fold(5381u32, |h, b| h.wrapping_mul(33) ^ u32::from(b));
    let (a, b) = match name {
        "Hello" => PAIRS[0],
        "Counter" => PAIRS[1],
        _ => PAIRS[(key % 8) as usize],
    };
    row()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded(px(size / 5.))
        .bg(linear_gradient(
            135.,
            linear_color_stop(rgb(a), 0.),
            linear_color_stop(rgb(b), 1.),
        ))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(size * 0.36))
        .text_color(gpui::white())
        .child(
            name.chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string(),
        )
}

/// Two columns that become one when the window is narrow.
pub fn split(main: impl IntoElement, side: impl IntoElement, width: f32, narrow: bool) -> Div {
    if narrow {
        return col().w_full().gap(px(24.)).child(main).child(
            div()
                .w_full()
                .pt(px(24.))
                .border_t_1()
                .border_color(t().line)
                .child(side),
        );
    }
    div()
        .flex()
        .w_full()
        .gap(px(32.))
        .child(div().flex_1().min_w_0().child(main))
        .child(
            div()
                .flex_none()
                .w(px(width))
                .pl(px(32.))
                .border_l_1()
                .border_color(t().line)
                .child(side),
        )
}

/// Area line. `marks` are horizontal references such as a baseline.
pub fn line(points: Vec<f32>, marks: Vec<(f32, SharedString)>, color: Hsla, height: f32) -> Div {
    let top = points
        .iter()
        .copied()
        .chain(marks.iter().map(|m| m.0))
        .fold(0f32, f32::max)
        .max(0.001)
        * 1.08;
    // Named above the plot, where a label can never cover the curve.
    let labels = (!marks.is_empty()).then(|| {
        row()
            .absolute()
            .right_0()
            .top(px(-16.))
            .gap(px(12.))
            .font_family(MONO)
            .text_size(px(10.))
            .line_height(px(12.))
            .text_color(t().sub)
            .children(marks.iter().map(|(_, text)| {
                row()
                    .gap(px(5.))
                    .child(
                        div()
                            .w(px(12.))
                            .border_t_1()
                            .border_dashed()
                            .border_color(t().sub),
                    )
                    .child(text.clone())
            }))
    });
    div()
        .relative()
        .w_full()
        .h(px(height))
        .when(labels.is_some(), |d| d.mt(px(16.)))
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let y = |v: f32| b.top() + b.size.height * (1. - v / top);
                    for part in [0.12, 0.5, 0.88] {
                        let mut p = PathBuilder::stroke(px(1.));
                        p.move_to(point(b.left(), b.top() + b.size.height * part));
                        p.line_to(point(b.right(), b.top() + b.size.height * part));
                        if let Ok(p) = p.build() {
                            window.paint_path(p, t().line);
                        }
                    }
                    for (v, _) in &marks {
                        let mut p = PathBuilder::stroke(px(1.)).dash_array(&[px(4.), px(3.)]);
                        p.move_to(point(b.left(), y(*v)));
                        p.line_to(point(b.right(), y(*v)));
                        if let Ok(p) = p.build() {
                            window.paint_path(p, t().sub);
                        }
                    }
                    if points.is_empty() {
                        return;
                    }
                    let step = b.size.width / (points.len().max(2) - 1) as f32;
                    let at = |i: usize| point(b.left() + step * i as f32, y(points[i]));
                    if points.len() > 1 {
                        let mut area = PathBuilder::fill();
                        area.move_to(point(b.left(), b.bottom()));
                        for i in 0..points.len() {
                            area.line_to(at(i));
                        }
                        area.line_to(point(b.right(), b.bottom()));
                        area.close();
                        if let Ok(p) = area.build() {
                            window.paint_path(p, color.opacity(0.10));
                        }
                        let mut stroke = PathBuilder::stroke(px(1.5));
                        stroke.move_to(at(0));
                        for i in 1..points.len() {
                            stroke.line_to(at(i));
                        }
                        if let Ok(p) = stroke.build() {
                            window.paint_path(p, color);
                        }
                    }
                    let end = at(points.len() - 1);
                    let r = px(2.5);
                    window.paint_quad(
                        gpui::fill(
                            gpui::Bounds::from_corners(
                                point(end.x - r, end.y - r),
                                point(end.x + r, end.y + r),
                            ),
                            color,
                        )
                        .corner_radii(r),
                    );
                },
            )
            .size_full(),
        )
        .children(labels)
}

/// Puts one invisible target per point over a chart. The pointer does not
/// have to touch a thin mark, and the keyboard value is the same text.
fn targets(id: &'static str, tips: Vec<SharedString>, centered: bool) -> Vec<AnyElement> {
    let n = tips.len();
    let step = if centered {
        1. / n as f32
    } else {
        1. / (n.max(2) - 1) as f32
    };
    tips.into_iter()
        .enumerate()
        .map(|(i, text)| {
            let mid = if centered { i as f32 + 0.5 } else { i as f32 } * step;
            let (a, b) = ((mid - step / 2.).max(0.), (mid + step / 2.).min(1.));
            div()
                .id((id, i))
                .absolute()
                .top_0()
                .h_full()
                .left(relative(a))
                .w(relative(b - a))
                .hover(|s| s.bg(t().text.opacity(0.07)))
                .tooltip(tip(text))
                .into_any_element()
        })
        .collect()
}
/// [`line`] with the value of each point under the pointer.
pub fn plot(
    id: &'static str,
    points: Vec<(f32, SharedString)>,
    marks: Vec<(f32, SharedString)>,
    color: Hsla,
    height: f32,
) -> Div {
    let (values, tips) = points.into_iter().unzip();
    line(values, marks, color, height).children(targets(id, tips, false))
}
/// One column per entry, each a stack of parts from the bottom up.
pub struct Column {
    pub parts: Vec<(f32, Hsla)>,
    pub tip: SharedString,
    pub label: SharedString,
}
pub fn columns(id: &'static str, all: Vec<Column>, height: f32) -> Div {
    let top = all
        .iter()
        .map(|c| c.parts.iter().map(|p| p.0).sum::<f32>())
        .fold(0f32, f32::max)
        .max(f32::EPSILON);
    let tips = all.iter().map(|c| c.tip.clone()).collect();
    col()
        .w_full()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(height))
                .border_b_1()
                .border_color(t().line)
                .child(
                    div()
                        .flex()
                        .size_full()
                        .items_end()
                        .gap(px(2.))
                        .children(all.iter().map(|c| {
                            let sum: f32 = c.parts.iter().map(|p| p.0).sum();
                            col()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(28.))
                                .h(relative(sum / top))
                                .flex_col_reverse()
                                .gap(px(2.))
                                .rounded_t(px(3.))
                                .overflow_hidden()
                                .children(c.parts.iter().filter(|p| p.0 > 0.).map(|(v, color)| {
                                    div()
                                        .w_full()
                                        .min_h(px(2.))
                                        .h(relative(v / sum.max(f32::EPSILON)))
                                        .rounded_t(px(2.))
                                        .bg(*color)
                                }))
                        })),
                )
                .children(targets(id, tips, true)),
        )
        .child(
            row()
                .pt(px(4.))
                .justify_between()
                .max_w(px(30. * all.len() as f32))
                .font_family(MONO)
                .text_size(px(10.))
                .text_color(t().sub)
                .children(all.into_iter().map(|c| c.label).filter(|l| !l.is_empty())),
        )
}
/// Finished, partial and open subtasks. Partial never counts as finished.
pub fn tally(x: aether_admin::board::Tally, height: f32) -> Div {
    let all = x.total().max(1) as f32;
    bar(
        &[
            (x.done as f32 / all, t().cyan),
            (x.partial as f32 / all, t().cyan.opacity(0.42)),
        ],
        height,
    )
}
/// The same counts in words.
pub fn counted(x: aether_admin::board::Tally) -> String {
    if x.total() == 0 {
        return "no subtasks listed".into();
    }
    if x.partial > 0 {
        format!("{} of {} · {} partial", x.done, x.total(), x.partial)
    } else {
        format!("{} of {}", x.done, x.total())
    }
}

/// Samples in equal intervals, with the median and the 95th percentile.
pub fn histogram(samples: &[f64], unit: &str) -> Div {
    let Some(s) = aether_admin::series::stats(samples) else {
        return div();
    };
    let high = samples.iter().copied().fold(f64::MIN, f64::max);
    let width = (high - s.best).max(f64::EPSILON);
    let bins = samples.len().clamp(1, 10);
    let mut count = vec![0usize; bins];
    for v in samples {
        count[(((v - s.best) / width * bins as f64) as usize).min(bins - 1)] += 1;
    }
    let most = *count.iter().max().unwrap_or(&1) as f32;
    let at = |v: f64| relative(((v - s.best) / width) as f32);
    let mark = |v: f64, name: &str, color: Hsla, top: f32| {
        div()
            .absolute()
            .left(at(v))
            .top_0()
            .h_full()
            .border_l_1()
            .border_color(color)
            .child(
                mono(format!("{name} {}", aether_admin::format::value(v, unit)))
                    .absolute()
                    .top(px(top))
                    .when(v > s.best + width * 0.75, |d| d.right(px(6.)))
                    .when(v <= s.best + width * 0.75, |d| d.left(px(6.)))
                    .whitespace_nowrap()
                    .text_size(px(10.))
                    .text_color(color),
            )
    };
    col()
        .w_full()
        .max_w(px(62. * bins as f32))
        .gap(px(6.))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(120.))
                .pt(px(28.))
                .child(
                    div()
                        .flex()
                        .size_full()
                        .items_end()
                        .gap(px(8.))
                        .children(count.iter().map(|n| {
                            let part = *n as f32 / most;
                            div()
                                .flex_1()
                                .h(relative(part.max(0.01)))
                                .bg(t().cyan.opacity(0.35 + 0.65 * part))
                        })),
                )
                .child(mark(s.median, "median", t().text, 0.))
                .child(mark(s.p95, "P95", t().violet, 13.)),
        )
        .child(
            row()
                .justify_between()
                .font_family(MONO)
                .text_size(px(10.))
                .text_color(t().sub)
                .child(aether_admin::format::value(s.best, unit))
                .child(aether_admin::format::value(high, unit)),
        )
}

/// Status color used by the executor vocabulary.
pub fn tone(status: &str) -> Hsla {
    match status {
        "APPROVED" => t().green,
        "FAILED" => t().red,
        "RUNNING" => t().cyan,
        "BLOCKED" => t().amber,
        _ => t().muted,
    }
}
