use super::gate;
use crate::{studio::Studio, theme::t, ui::*};
use aether_admin::{
    gates::State,
    services::{Service, Services, Use},
    sessions::{APP, Session},
};
use gpui::{AnyElement, Context, Hsla, SharedString, div, prelude::*, px};

fn tone(u: Use) -> Hsla {
    match u {
        Use::Used => t().green,
        Use::Consulted => t().cyan,
        Use::Unused => t().sub,
        Use::Missing => t().amber,
    }
}
fn time(us: u64) -> String {
    format!("{:.1} ms", us as f64 / 1e3)
}
/// Name of a process of the session. The broker names its own clients, the
/// journal names the workers, and any other stays a number.
fn owner(pid: i32, all: &Services, s: &Session) -> String {
    let role = || {
        all.items
            .iter()
            .flat_map(|x| &x.clients)
            .find(|c| c.pid == pid && !c.role.is_empty())
            .map(|c| c.role.clone())
    };
    s.workers
        .iter()
        .find(|w| w.pid == pid && w.name != APP)
        .map(|w| w.name.clone())
        .or_else(role)
        .map(|r| {
            if r == "quickcore_activity" {
                "Aether Core".into()
            } else {
                r
            }
        })
        .unwrap_or_else(|| format!("pid {pid}"))
}

impl Studio {
    pub fn service_map(
        &mut self,
        s: &Session,
        needle: &str,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.data.focus.clone();
        if focus.id != s.id || focus.path != s.path {
            return empty("Reading the session", "The broker log is read once.").into_any_element();
        }
        let all = &focus.services;
        if all.items.is_empty() {
            return empty("No Binder record", "The broker of this session left no log. It exists while a session runs and stays when the session is kept with -l.").into_any_element();
        }
        let only = self.view.service_use;
        let counts = row().flex_wrap().gap(px(8.)).children(Use::ALL.map(|u| {
            let on = only == Some(u);
            row()
                .named(SharedString::from(format!("use-{}", u.name())))
                .gap(px(8.))
                .h(px(34.))
                .px(px(12.))
                .rounded(px(6.))
                .bg(if on { t().raised } else { t().field })
                .cursor_pointer()
                .child(dot(tone(u), 7.))
                .child(strong(all.count(u).to_string(), 14.))
                .child(div().text_color(t().muted).child(u.name()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view.service_use = (!on).then_some(u);
                    cx.notify();
                }))
        }));
        let mut list: Vec<(usize, &Service)> = all
            .items
            .iter()
            .enumerate()
            .filter(|(_, x)| only.is_none_or(|u| x.usage() == u))
            .filter(|(_, x)| x.name.to_lowercase().contains(needle))
            .collect();
        list.sort_by_key(|(_, x)| (x.usage(), x.offer.map_or(u64::MAX, |o| o.1)));
        let current = self
            .view
            .service
            .as_ref()
            .and_then(|n| list.iter().find(|(_, x)| &x.name == n))
            .or(list.first())
            .copied();
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w)).text_right();
        let table = col()
            .child(
                row()
                    .h(px(30.))
                    .px(px(8.))
                    .child(label("Service").flex_1())
                    .child(label("Provider").w(px(150.)))
                    .child(head("Published", 86.))
                    .child(head("First call", 86.))
                    .child(head("Clients", 62.))
                    .child(head("Methods", 66.)),
            )
            .when(list.is_empty(), |d| {
                d.child(body("No service matches.").px(px(8.)))
            })
            .children(list.iter().map(|(_, x)| {
                let u = x.usage();
                let key = x.name.clone();
                let cell = |text: String, w: f32| {
                    mono(text)
                        .flex_none()
                        .w(px(w))
                        .text_right()
                        .text_color(t().muted)
                };
                row()
                    .named(SharedString::from(format!("service-{}", x.name)))
                    .h(tall(28.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .when(current.is_some_and(|(_, c)| c.name == x.name), |d| {
                        d.bg(t().raised)
                    })
                    .cursor_pointer()
                    .child(
                        grow().pr(px(8.)).child(
                            row()
                                .gap(px(8.))
                                .child(dot(tone(u), 6.))
                                .child(div().min_w_0().truncate().child(x.name.clone())),
                        ),
                    )
                    .child(
                        mono(x.offer.map_or("nobody".into(), |o| owner(o.0, all, s)))
                            .w(px(150.))
                            .truncate()
                            .text_color(t().muted),
                    )
                    .child(cell(x.offer.map_or("—".into(), |o| time(o.1)), 86.))
                    .child(cell(
                        x.clients
                            .iter()
                            .map(|c| c.first)
                            .min()
                            .map_or("never".into(), time),
                        86.,
                    ))
                    .child(cell(x.clients.len().to_string(), 62.))
                    .child(cell(x.codes().to_string(), 66.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.service = Some(key.clone());
                        cx.notify();
                    }))
            }));
        let detail = current.map(|(index, x)| self.service_detail(index, x, all, s));
        let owners = focus.ownership.as_ref().map(|o| {
            let part = |title: &'static str, note: &'static str, names: &[String]| {
                (!names.is_empty()).then(|| {
                    col()
                        .pt(px(12.))
                        .child(label(format!("{title} · {}", names.len())))
                        .child(small(note).pb(px(4.)))
                        .children(names.iter().take(24).map(|n| {
                            let why = o.reasons.iter().find(|r| &r.0 == n).map(|r| r.1.clone());
                            col()
                                .py(px(2.))
                                .child(
                                    mono(n.rsplit('.').next().unwrap_or(n).to_string())
                                        .text_size(px(12.)),
                                )
                                .children(why.map(small))
                        }))
                })
            };
            col()
                .pt(px(28.))
                .child(super::overview::heading(
                    "Owners in this regime",
                    &format!("default {}", o.default_owner),
                ))
                .children(part(
                    "Partial",
                    "Proven contracts are answered and the rest is refused",
                    &o.partial,
                ))
                .children(part(
                    "Transferred",
                    "Answered by an Aether authority",
                    &o.transferred,
                ))
                .children(part(
                    "Unavailable",
                    "Refused in this regime",
                    &o.unavailable,
                ))
                .children(part("Eliminated", "Not needed by an app", &o.eliminated))
                .children(part(
                    "Facades",
                    "Published for lookup, with a limited answer",
                    &o.facades,
                ))
        });
        let unused = all.count(Use::Unused);
        let claim = (unused > 0).then(|| {
            small(format!("{unused} of {} published services were never looked up in this session. That is one session, not proof that no app needs them.", all.published()))
                .pt(px(10.))
        });
        let side = col().children(detail).children(owners);
        col()
            .child(counts)
            .children(claim)
            .child(div().pt(px(18.)).child(split(table, side, 340., narrow)))
            .into_any_element()
    }

    fn service_detail(&self, index: usize, x: &Service, all: &Services, s: &Session) -> impl IntoElement {
        // Use original service positions before filtering. A PID can refer
        // to several providers, so only an offer ordinal anchors a receipt.
        let report = &self.data.offer_report;
        let mut offers = report.offers(index);
        let entries = offers.by_ref().take(24).map(|e| {
            let status = e.confirmed_us.map_or_else(
                || "unconfirmed".to_string(),
                |us| format!("no strong references by {us} µs"),
            );
            small(format!(
                "#{} · PID {} · offered at {} µs · {status}",
                e.ordinal, e.pid, e.offered_us
            )).pt(px(4.))
        }).collect::<Vec<_>>();
        let further = offers.next().is_some();
        let evidence = col()
            .child(label("Authority offers").pt(px(12.)))
            .child(small(if entries.is_empty() {
                "No verified release evidence for this service."
            } else {
                "Times start at the broker. Each check bounds when references were gone. Revocation time is unknown."
            }))
            .children(entries)
            .when(further, |d| d.child(small("Showing the first 24 recorded offers.")))
            .when(report.partial(), |d| d.child(small("The authority report is partial.")));
        let methods = self.data.methods.clone();
        let u = x.usage();
        col()
            .child(strong(x.name.clone(), 15.))
            .child(
                row()
                    .gap(px(6.))
                    .pt(px(2.))
                    .child(dot(tone(u), 6.))
                    .child(div().text_color(t().muted).child(u.name())),
            )
            .child(
                col()
                    .pt(px(12.))
                    .child(pair(
                        "Provider",
                        x.offer
                            .map_or("nobody offered it".into(), |o| owner(o.0, all, s)),
                        110.,
                    ))
                    .child(pair(
                        "Published",
                        x.offer
                            .map_or("—".into(), |o| format!("{} after the broker", time(o.1))),
                        110.,
                    ))
                    .child(pair(
                        "Waited for use",
                        x.idle().map_or("—".into(), time),
                        110.,
                    ))
                    .child(evidence),
            )
            .children((!x.clients.is_empty()).then(|| label("Clients").pt(px(16.)).pb(px(4.))))
            .children(x.clients.iter().map(|c| {
                col()
                    .py(px(6.))
                    .border_b_1()
                    .border_color(t().line)
                    .child(
                        row()
                            .child(grow().truncate().child(if c.role.is_empty() {
                                owner(c.pid, all, s)
                            } else {
                                c.role.clone()
                            }))
                            .child(mono(time(c.first)).text_color(t().muted)),
                    )
                    .child(
                        mono(
                            c.codes
                                .iter()
                                .take(24)
                                .map(|n| methods.name(&x.name, *n))
                                .collect::<Vec<_>>()
                                .join(", "),
                        )
                        .line_height(px(17.))
                        .text_color(t().sub),
                    )
            }))
            .children(
                (x.clients.is_empty() && !x.lookups.is_empty())
                    .then(|| label("Looked up by").pt(px(16.)).pb(px(4.))),
            )
            .children(
                x.lookups
                    .iter()
                    .filter(|_| x.clients.is_empty())
                    .map(|(role, at)| {
                        row()
                            .h(px(24.))
                            .child(grow().truncate().child(role.clone()))
                            .child(mono(time(*at)).text_color(gate(State::Released)))
                    }),
            )
            .child(
                small("The broker records the first call of each method, not how many there were.")
                    .pt(px(10.)),
            )
    }
}
