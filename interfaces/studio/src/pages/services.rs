use super::gate;
use crate::{studio::Studio, theme::t, ui::*};
use aether_admin::{
    gates::State,
    services::{Service, Services, Use},
    sessions::Session,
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
/// The first offer records an object owner's PID. A client role or a
/// journal worker can share this PID without owning that particular node.
fn first_offer_pid(service: &Service) -> String {
    service
        .offer
        .map_or_else(|| "not recorded".into(), |(pid, _)| pid.to_string())
}

struct ServiceRow<'a> {
    index: usize,
    service: &'a Service,
    usage: Use,
    pid: String,
    first: Option<u64>,
    codes: usize,
}

struct ServiceMap<'a> {
    rows: Vec<ServiceRow<'a>>,
    counts: [usize; Use::ALL.len()],
    published: usize,
}

/// The filters describe the whole session. Keep the original service
/// position for release evidence after sorting just the visible rows.
fn project<'a>(all: &'a Services, only: Option<Use>, needle: &str) -> ServiceMap<'a> {
    let mut map = ServiceMap {
        rows: Vec::new(),
        counts: [0; Use::ALL.len()],
        published: 0,
    };
    for (index, service) in all.items.iter().enumerate() {
        let usage = service.usage();
        map.counts[usage as usize] += 1;
        map.published += usize::from(service.offer.is_some());
        if only.is_some_and(|u| u != usage) {
            continue;
        }
        // Binder service names are restricted to ASCII by the Admin reader.
        if !needle.is_empty()
            && !service
                .name
                .as_bytes()
                .windows(needle.len())
                .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
        {
            continue;
        }
        let mut first: Option<u64> = None;
        let mut codes = 0;
        for client in &service.clients {
            first = Some(first.map_or(client.first, |us| us.min(client.first)));
            codes += client.codes.len();
        }
        map.rows.push(ServiceRow {
            index,
            service,
            usage,
            pid: first_offer_pid(service),
            first,
            codes,
        });
    }
    map.rows
        .sort_by_key(|r| (r.usage, r.service.offer.map_or(u64::MAX, |o| o.1)));
    map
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
            return empty("No Binder record", "No service observations were available for this session.").into_any_element();
        }
        let only = self.view.service_use;
        let map = project(all, only, needle);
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
                .child(strong(map.counts[u as usize].to_string(), 14.))
                .child(div().text_color(t().muted).child(u.name()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.view.service_use = (!on).then_some(u);
                    cx.notify();
                }))
        }));
        let list = &map.rows;
        let current = self
            .view
            .service
            .as_ref()
            .and_then(|n| list.iter().find(|r| &r.service.name == n))
            .or(list.first());
        let head = |text: &'static str, w: f32| label(text).flex_none().w(px(w)).text_right();
        let table = col()
            .child(
                row()
                    .h(px(30.))
                    .px(px(8.))
                    .child(label("Service").flex_1())
                    .child(label("First offer PID").w(px(150.)))
                    .child(head("Published", 86.))
                    .child(head("First call", 86.))
                    .child(head("Clients", 62.))
                    .child(head("Methods", 66.)),
            )
            .when(list.is_empty(), |d| {
                d.child(body("No service matches.").px(px(8.)))
            })
            .children(list.iter().map(|entry| {
                let x = entry.service;
                let u = entry.usage;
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
                    .when(current.is_some_and(|c| c.index == entry.index), |d| {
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
                        mono(entry.pid.clone())
                            .w(px(150.))
                            .truncate()
                            .text_color(t().muted),
                    )
                    .child(cell(x.offer.map_or_else(|| "—".into(), |o| time(o.1)), 86.))
                    .child(cell(
                        entry.first.map_or_else(|| "—".into(), time),
                        86.,
                    ))
                    .child(cell(x.clients.len().to_string(), 62.))
                    .child(cell(entry.codes.to_string(), 66.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.view.service = Some(key.clone());
                        cx.notify();
                    }))
            }));
        let detail = current.map(|entry| self.service_detail(entry));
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
        let unused = map.counts[Use::Unused as usize];
        let claim = (unused > 0).then(|| {
            small(format!("{unused} of {} offered services have no recorded lookup or call in this session.", map.published))
                .pt(px(10.))
        });
        let side = col().children(detail).children(owners);
        col()
            .child(counts)
            .children(claim)
            .child(div().pt(px(18.)).child(split(table, side, 340., narrow)))
            .into_any_element()
    }

    fn service_detail(&self, entry: &ServiceRow<'_>) -> impl IntoElement {
        let x = entry.service;
        // Use original service positions before filtering. A PID can refer
        // to several providers, so only an offer ordinal anchors a receipt.
        let report = &self.data.offer_report;
        let mut offers = report.offers(entry.index);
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
        let u = entry.usage;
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
                        "First offer PID",
                        entry.pid.clone(),
                        110.,
                    ))
                    .child(pair(
                        "Published",
                        x.offer
                            .map_or_else(|| "—".into(), |o| format!("{} after the broker", time(o.1))),
                        110.,
                    ))
                    .child(pair(
                        "Recorded gap",
                        entry.first.and_then(|first| first.checked_sub(x.offer?.1))
                            .map_or_else(|| "—".into(), time),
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
                                format!("PID {}", c.pid)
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
                    .take(if x.clients.is_empty() { x.lookups.len() } else { 0 })
                    .map(|(role, at)| {
                        row()
                            .h(px(24.))
                            .child(grow().truncate().child(role.clone()))
                            .child(mono(time(*at)).text_color(gate(State::Released)))
                    }),
            )
            .child(
                small("The gap compares the first recorded call and offer. They may come from different service instances. Only first calls are recorded.")
                    .pt(px(10.)),
            )
    }
}
