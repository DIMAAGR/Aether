//! Heap of each ART runtime of a session, as ART logged it.
use super::{CLOSED, heading};
use crate::sources::Row;
use aether_admin::{art::Runtime, format, sessions::Session};

pub fn rows(x: &Session, all: &[Runtime], shut: &dyn Fn(&str) -> bool) -> Vec<Row> {
    if all.is_empty() {
        return vec![];
    }
    let key = format!("{CLOSED}a:{}", x.id);
    let closed = shut(&key);
    let mut group = heading(key, 1, "ART", closed, format!("{} runtimes", all.len()));
    group.detail = "O ART só registra coletas lentas ou pedidas.\nO número é o que foi registrado, não o total de coletas.".into();
    let mut out = vec![group];
    if !closed {
        out.extend(all.iter().map(|r| runtime(x, r)));
    }
    out
}
fn runtime(x: &Session, r: &Runtime) -> Row {
    let size = |(used, limit)| format!("{} de {}", format::bytes(used), format::bytes(limit));
    let mut detail = format!(
        "PID  {}\nColetor  {}\nColetas registradas  {}\n",
        r.pid,
        if r.collector.is_empty() {
            "não registrado"
        } else {
            &r.collector
        },
        r.reported
    );
    if let Some(heap) = r.heap {
        detail += &format!(
            "Heap após a última  {}\nLiberado  {}\nPausa somada  {}\nMaior pausa  {}\nÚltima coleta  {}\n",
            size(heap),
            format::bytes(r.freed),
            format::millis(r.paused_ms),
            format::millis(r.longest_ms),
            r.last
        );
    }
    Row {
        key: format!("{CLOSED}{}:a:{}", x.id, r.pid),
        file: r.file.clone(),
        ..Row::new(
            format!("    {}", r.process),
            r.heap.map_or("sem coleta registrada".into(), size),
            detail,
        )
    }
}
