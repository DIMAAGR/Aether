//! Binder services of a session: what was published and what was used.
use super::{CLOSED, heading};
use crate::sources::{Row, Visual};
use aether_admin::{
    format,
    services::{Service, Services, Use},
    sessions::Session,
};

pub fn usage(u: Use) -> &'static str {
    match u {
        Use::Used => "usado",
        Use::Consulted => "só consultado",
        Use::Unused => "sem uso",
        Use::Missing => "não oferecido",
    }
}
/// Unused services are counted in the group. Listing them would bury the rest.
pub fn rows(x: &Session, all: &Services, shut: &dyn Fn(&str) -> bool) -> Vec<Row> {
    if all.items.is_empty() {
        return vec![];
    }
    let key = format!("{CLOSED}b:{}", x.id);
    let closed = shut(&key);
    let (used, published) = (all.count(Use::Used), all.published());
    let mut group = heading(
        key,
        1,
        "Serviços Binder",
        closed,
        format!("{used} usados de {published}"),
    );
    group.visual = Visual::Progress(used, published);
    group.detail = format!(
        "Usados  {used}\nSó consultados  {}\nSem uso  {}\nNão oferecidos  {}\n\nUma sessão não prova que nenhum app precisa de um serviço.\nO broker registra a primeira chamada de cada método por cliente. O volume de chamadas não é registrado (AET-165).",
        all.count(Use::Consulted),
        all.count(Use::Unused),
        all.count(Use::Missing),
    );
    let mut out = vec![group];
    if closed {
        return out;
    }
    let mut list: Vec<_> = all
        .items
        .iter()
        .filter(|s| s.usage() != Use::Unused)
        .collect();
    list.sort_by_key(|s| (s.usage(), std::cmp::Reverse(s.codes())));
    out.extend(list.into_iter().map(|s| service(x, s)));
    out
}
fn service(x: &Session, s: &Service) -> Row {
    let ms = |us: u64| format::millis(us as f64 / 1000.);
    let mut detail = format!(
        "Publicado  {}\nEspera até o uso  {}\nMétodos distintos  {}\n",
        s.offer.map_or("não oferecido".into(), |(pid, at)| format!(
            "{} · PID {pid}",
            ms(at)
        )),
        s.idle().map_or("—".into(), ms),
        s.codes(),
    );
    for c in &s.clients {
        let codes: Vec<_> = c.codes.iter().map(u32::to_string).collect();
        detail += &format!(
            "\n{}  PID {} · 1ª chamada {}\nCódigos  {}\n",
            c.role,
            c.pid,
            ms(c.first),
            codes.join(", ")
        );
    }
    for (role, at) in &s.lookups {
        if !s.clients.iter().any(|c| &c.role == role) {
            detail += &format!("\n{role}  só consultou · {}\n", ms(*at));
        }
    }
    detail += "\nRevogação  não registrada (AET-165)\n";
    Row {
        key: format!("{CLOSED}{}:b:{}", x.id, s.name),
        file: x.path.join("authority.stderr"),
        ..Row::new(format!("    {}", s.name), usage(s.usage()), detail)
    }
}
