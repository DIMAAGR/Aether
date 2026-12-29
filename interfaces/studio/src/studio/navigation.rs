//! Page changes, in-window navigation and their visible controls.
use super::*;

impl Studio {
    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.overlay = None;
        self.menu = None;
        if page != self.page {
            self.trail.push(self.page);
            self.trail.truncate(64);
            self.page = page;
            self.scroll = ScrollHandle::new();
            self.view.paused = None;
            self.acquire(cx);
        }
        cx.notify();
    }
    pub(super) fn back(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.trail.pop() {
            self.go(p, cx);
            self.trail.pop();
        }
    }
    pub fn pages(&self) -> Vec<Page> {
        Page::all()
            .filter(|p| self.prefs.developer || p.for_users())
            .collect()
    }
    pub(super) fn nth(&mut self, n: usize, cx: &mut Context<Self>) {
        if let Some(p) = self.pages().get(n).copied() {
            self.go(p, cx);
        }
    }

    pub fn logs_of(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.view.scope = scope;
        self.view.source = None;
        self.view.severity = 0;
        self.view.record = None;
        // go starts the collector when entering Logs. Only a change of
        // scope on the same page needs an explicit restart and unpause.
        if self.page == Page::Logs {
            self.view.paused = None;
            self.acquire(cx);
        }
        self.go(Page::Logs, cx);
    }

    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = None;
        self.menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
    pub fn palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.chosen = 0;
        self.overlay = Some(Overlay::Palette);
        self.inputs.palette.update(cx, |i, cx| i.set("", cx));
        let field = self.inputs.palette.read(cx).focus_handle(cx);
        window.focus(&field, cx);
        self.index(cx);
        cx.notify();
    }
    /// Loads what the palette searches when no page has asked for it yet.
    fn index(&mut self, cx: &mut Context<Self>) {
        if self.root.is_none() || !self.data.board.tasks.is_empty() && !self.data.docs.is_empty() {
            return;
        }
        // A checkout change replaces the collector, even when returning to
        // the same path. Keep its allocation identity, not its cached data.
        let source = Arc::downgrade(&self.collector);
        cx.spawn(async move |this, cx| {
            let (board, docs, apps) = cx
                .background_executor()
                .spawn(async {
                    (
                        aether_admin::board::Board::load(),
                        aether_admin::library::index(),
                        aether_admin::catalog::load(&Default::default()).0,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if !std::ptr::eq(source.as_ptr(), Arc::as_ptr(&this.collector)) {
                    return;
                }
                let d = &mut this.data;
                if d.board.tasks.is_empty() {
                    d.board = Arc::new(board);
                }
                if d.docs.is_empty() {
                    d.docs = Arc::new(docs);
                }
                if d.apps.is_empty() {
                    d.apps = Arc::new(apps);
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = match self.page {
            Page::Applications => &self.inputs.apps,
            Page::Tests => &self.inputs.tests,
            Page::Benchmarks => &self.inputs.benchmarks,
            Page::Qgk => &self.inputs.gates,
            Page::Logs => &self.inputs.logs,
            Page::Documentation => &self.inputs.docs,
            Page::Diagnostics => &self.inputs.faults,
            _ => return self.palette(window, cx),
        };
        let field = field.read(cx).focus_handle(cx);
        window.focus(&field, cx);
    }

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = self.prefs.sidebar;
        let build = self.data.build.installed_parts();
        let version = match &build {
            Some((v, b)) => format!("v{v} · build {b}"),
            None if self.data.pending(&[crate::collect::Feed::Build]) => "reading".into(),
            None => "not built".into(),
        };
        let failed = self.data.batch.count("FAILED");
        let live = self.data.live().count();
        let installed = self
            .data
            .environments
            .iter()
            .filter(|e| e.kind == aether_admin::catalog::Kind::Persistent)
            .count();
        let badge = |p: Page| -> AnyElement {
            let count = |n: usize, c| {
                div()
                    .text_size(px(12.))
                    .text_color(c)
                    .child(n.to_string())
                    .into_any_element()
            };
            match p {
                Page::Applications if !self.data.apps.is_empty() => {
                    count(self.data.apps.len(), t().sub)
                }
                Page::Runtime if live > 0 => dot(t().green, 6.).into_any_element(),
                Page::Environments if installed > 0 => count(installed, t().sub),
                Page::Tests if failed > 0 => count(failed, t().red),
                _ => div().into_any_element(),
            }
        };
        let mut nav = col()
            .named("nav")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pb(px(12.));
        for (group, pages) in Page::GROUPS {
            let pages: Vec<_> = pages
                .iter()
                .copied()
                .filter(|p| self.prefs.developer || p.for_users())
                .collect();
            if pages.is_empty() {
                continue;
            }
            nav = nav.child(if wide {
                label(group)
                    .flex_none()
                    .h(px(35.))
                    .px(px(20.))
                    .pt(px(8.))
                    .text_size(px(10.))
            } else {
                div().h(px(14.))
            });
            for p in pages {
                let on = self.page == p;
                nav = nav.child(
                    row()
                        .named(SharedString::from(format!("nav-{}", p.name())))
                        .mx(px(8.))
                        .h(px(32.))
                        .flex_none()
                        .px(px(12.))
                        .gap(px(11.))
                        .when(!wide, |d| d.justify_center().px_0().tooltip(tip(p.name())))
                        .rounded(px(6.))
                        .text_size(px(13.))
                        .text_color(if on { t().text } else { t().muted })
                        .when(on, |d| d.bg(t().raised))
                        .hover(|s| s.text_color(t().text))
                        .cursor_pointer()
                        .child(icon(p.icon(), 14., if on { t().cyan } else { t().muted }))
                        .when(wide, |d| d.child(grow().child(p.name())).child(badge(p)))
                        .on_click(cx.listener(move |this, _, _, cx| this.go(p, cx))),
                );
            }
        }
        let modes = if wide {
            let mode = |id: &'static str, text: &'static str, dev: bool| {
                segment(id, text, self.prefs.developer == dev)
                    .flex_1()
                    .justify_center()
                    .on_click(cx.listener(move |this, _, w, cx| this.set_developer(dev, w, cx)))
            };
            div().p(px(12.)).border_t_1().border_color(t().line).child(
                segments()
                    .w_full()
                    .child(mode("user", "User", false))
                    .child(mode("developer", "Developer", true)),
            )
        } else {
            div()
        };
        col()
            .flex_none()
            .w(px(if wide { 232. } else { 78. }))
            .h_full()
            .bg(t().sidebar)
            .border_r_1()
            .border_color(t().line)
            .child(
                row()
                    .h(px(48.))
                    .flex_none()
                    .justify_end()
                    .pr(px(14.))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .when(wide, |d| {
                        d.child(
                            div()
                                .named("collapse")
                                .p(px(4.))
                                .cursor_pointer()
                                .tooltip(tip("Toggle sidebar ⌘\\"))
                                .child(icon("table-columns", 13., t().muted))
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.prefs.sidebar = false;
                                    this.save(w, cx);
                                })),
                        )
                    }),
            )
            .child(
                row()
                    .gap(px(10.))
                    .px(px(16.))
                    .pb(px(10.))
                    .when(!wide, |d| d.justify_center().px_0())
                    .child(img(MARK).w(px(28.)).h(px(29.)).flex_none())
                    .when(wide, |d| {
                        d.child(
                            col()
                                .child(strong("Aether Studio", 14.5).line_height(px(18.)))
                                .child(small(version)),
                        )
                    }),
            )
            .child(nav)
            .child(modes)
    }

    pub(super) fn header(&self, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (tone, state) = if self.root.is_none() {
            (t().amber, "no checkout selected".to_string())
        } else if self.data.live().next().is_some() {
            (t().green, format!("live · {}", format::time(self.updated)))
        } else if !self.feeding {
            (t().sub, "paused".into())
        } else if self.updated == 0 {
            (t().amber, "reading".into())
        } else {
            (
                t().cyan,
                if narrow {
                    "local data".into()
                } else {
                    format!("local data · {}", format::time(self.updated))
                },
            )
        };
        let busy = !self.jobs.is_empty();
        row()
            .h(px(48.))
            .flex_none()
            .px(px(20.))
            .gap(px(16.))
            .bg(t().header)
            .border_b_1()
            .border_color(t().line)
            .on_mouse_down(MouseButton::Left, |e, window, _| {
                if e.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            })
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(10.))
                    .child(strong(self.page.name(), 15.).flex_none())
                    .when(!narrow, |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(t().muted)
                                .child(match self.subtitle() {
                                    s if s.is_empty() => s,
                                    s => format!("· {s}"),
                                }),
                        )
                    }),
            )
            .child(
                row()
                    .named("search")
                    .flex_none()
                    .w(px(300.))
                    .h(px(32.))
                    .px(px(12.))
                    .gap(px(8.))
                    .rounded(px(6.))
                    .bg(t().field)
                    .text_size(px(13.))
                    .text_color(t().sub)
                    .cursor_pointer()
                    .child(icon("magnifying-glass", 12., t().muted))
                    .child(grow().child("Search or run a command"))
                    .child(mono("⌘K"))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, w, cx| this.palette(w, cx))),
            )
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .justify_end()
                    .gap(px(14.))
                    .child(
                        row()
                            .named("state")
                            .min_w_0()
                            .gap(px(6.))
                            .child(dot(tone, 6.))
                            .child(mono(state).truncate().text_color(tone))
                            .tooltip(tip("Read from files in this checkout. Nothing on screen is a sample value.")),
                    )
                    .child(
                        row()
                            .named("bell")
                            .relative()
                            .p(px(6.))
                            .cursor_pointer()
                            .tooltip(tip("Activity of this window"))
                            .child(icon(
                                if busy { "circle-notch" } else { "bell" },
                                14.,
                                if busy { t().cyan } else { t().muted },
                            ))
                            .when(self.unread > 0, |d| {
                                d.child(div().absolute().top(px(4.)).right(px(4.)).child(dot(t().red, 6.)))
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.unread = 0;
                                this.overlay = Some(Overlay::Notices);
                                cx.notify();
                            })),
                    ),
            )
    }
}
