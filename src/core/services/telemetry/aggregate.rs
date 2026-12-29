use crate::core::contracts::telemetry::{Context, Event, Loss, Outcome};
use std::collections::BTreeMap;

pub(super) struct Totals {
    pub calls: u64,
    pub errors: u64,
    /// O tipo do resultado não disse se houve erro. Não somar aos sucessos.
    pub unclassified: u64,
    pub bytes: u128,
    pub total_ns: u128,
    pub max_ns: u64,
    pub exclusive_ns: Option<u128>,
}

impl Default for Totals {
    fn default() -> Self {
        Self {
            calls: 0,
            errors: 0,
            unclassified: 0,
            bytes: 0,
            total_ns: 0,
            max_ns: 0,
            exclusive_ns: Some(0),
        }
    }
}

type SiteKey = (&'static str, &'static str, &'static str, u32);

/// Escopos fecham do filho para o pai. Na mesma thread os filhos diretos são
/// disjuntos e chegam em ordem, então basta somar até o pai fechar e soltar a
/// entrada. Filhos de outra thread ficam à parte. O total de entradas não
/// passa do limite de eventos aceitos.
#[derive(Default)]
pub(super) struct Groups {
    pub sites: BTreeMap<SiteKey, Totals>,
    covered: BTreeMap<(u64, u64), u64>,
}

/// No modo agregado o consumidor atualiza o grupo e descarta o evento.
pub(super) fn accumulate(groups: &mut Groups, event: &Event) {
    let site = event.site;
    let elapsed = event.end_ns - event.start_ns;
    let children = groups.covered.remove(&(event.span, event.thread));
    if let Some(parent) = event.parent.filter(|_| elapsed != 0) {
        *groups.covered.entry((parent, event.thread)).or_default() += elapsed;
    }
    let entry = groups
        .sites
        .entry((site.name, site.module, site.file, site.line))
        .or_default();
    entry.calls += 1;
    entry.errors += u64::from(matches!(event.outcome, Outcome::Error | Outcome::Panicked));
    entry.unclassified += u64::from(event.outcome == Outcome::Returned);
    entry.bytes += u128::from(event.metrics.bytes);
    entry.total_ns += u128::from(elapsed);
    entry.max_ns = entry.max_ns.max(elapsed);
    entry.exclusive_ns = entry
        .exclusive_ns
        .zip(elapsed.checked_sub(children.unwrap_or(0)))
        .map(|(sum, own)| sum + u128::from(own));
}

pub(crate) struct Batch {
    pub context: Context,
    pub events: Vec<Event>,
    pub loss: Loss,
    pub closed: bool,
    pub fragmented: bool,
}

/// Índice por pai, construído uma vez por lote pelo consumidor. IDs de
/// escopo são únicos por sessão. A ordem original do relatório é preservada.
pub(super) struct Coverage<'a> {
    complete: bool,
    children: Vec<&'a Event>,
}

impl Batch {
    /// Só um lote íntegro permite derivar tempo próprio ou caminho crítico.
    pub(super) fn complete(&self) -> bool {
        self.closed && !self.fragmented && self.loss == Loss::default()
    }

    /// Parte de cada evento no caminho crítico da sua raiz, na ordem do lote.
    /// Do fim para o início, o trecho pertence ao filho que terminou por
    /// último, em qualquer thread, e o restante ao próprio escopo. Trechos não
    /// se sobrepõem, então a soma é a duração da raiz e filhos paralelos não se
    /// acumulam. Sem evento de join, um filho concluído dentro do pai é tratado
    /// como dependência. O que termina depois do pai não o atrasou.
    pub(super) fn critical(&self) -> Option<Vec<u64>> {
        if !self.complete() {
            return None;
        }
        let events = &self.events;
        let mut spans: Vec<_> = events.iter().map(|e| e.span).collect();
        spans.sort_unstable();
        // Um pai ausente invalidaria o resultado sem aviso.
        let known = |span| spans.binary_search(&span).is_ok();
        if !events.iter().filter_map(|e| e.parent).all(known) {
            return None;
        }
        drop(spans);
        let mut children: Vec<usize> = (0..events.len())
            .filter(|&i| events[i].parent.is_some() && events[i].start_ns != events[i].end_ns)
            .collect();
        children.sort_unstable_by_key(|&i| {
            let e = &events[i];
            (e.parent, std::cmp::Reverse((e.end_ns, e.start_ns)), i)
        });
        let mut own = vec![0; events.len()];
        // Vínculos entre threads não têm o limite de profundidade da pilha
        // local. Por isso a pendência é explícita. Cada evento entra uma vez.
        let mut pending: Vec<usize> = (0..events.len())
            .filter(|&i| events[i].parent.is_none())
            .collect();
        while let Some(index) = pending.pop() {
            let scope = &events[index];
            let key = Some(scope.span);
            let mut cursor = scope.end_ns;
            let first = children.partition_point(|&i| events[i].parent < key);
            for &child in &children[first..] {
                let e = &events[child];
                if e.parent != key {
                    break;
                }
                if e.start_ns < scope.start_ns || e.start_ns > e.end_ns {
                    return None;
                }
                // Concorrente com um trecho já atribuído, ou posterior ao pai.
                if e.end_ns > cursor {
                    continue;
                }
                own[index] += cursor - e.end_ns;
                cursor = e.start_ns;
                pending.push(child);
            }
            own[index] += cursor.checked_sub(scope.start_ns)?;
        }
        Some(own)
    }

    /// Which events lasted at least `minimum_ns`, or enclose one that did, in
    /// the order of the batch. A kept event keeps every ancestor that the batch
    /// holds, so the listed rows still form the same tree.
    pub(super) fn selected(&self, minimum_ns: u64) -> Vec<bool> {
        let events = &self.events;
        let long = |e: &Event| e.end_ns.saturating_sub(e.start_ns) >= minimum_ns;
        let mut keep: Vec<bool> = events.iter().map(long).collect();
        let mut spans: Vec<_> = events
            .iter()
            .enumerate()
            .map(|(i, e)| (e.span, i))
            .collect();
        spans.sort_unstable();
        for event in events.iter().filter(|e| long(e)) {
            let mut parent = event.parent;
            // Stop at the first one already kept. It is long and starts its own
            // walk, or an earlier walk passed here. Each event is added once.
            while let Some(span) = parent
                && let Ok(found) = spans.binary_search_by_key(&span, |s| s.0)
                && !std::mem::replace(&mut keep[spans[found].1], true)
            {
                parent = events[spans[found].1].parent;
            }
        }
        keep
    }

    pub(super) fn coverage(&self) -> Coverage<'_> {
        let complete = self.complete();
        let mut children: Vec<&Event> = Vec::new();
        if complete {
            // Contar evita reservar espaço para raízes ou crescer por pai.
            // O envio ocorre na saída do escopo, não por pai ou início.
            let linked = self.events.iter().filter(|e| e.parent.is_some());
            let count = linked.clone().count();
            if count != 0 {
                children.reserve_exact(count);
                children.extend(linked);
                children.sort_unstable_by_key(|event| (event.parent, event.start_ns));
            }
        }
        Coverage { complete, children }
    }
}

impl Coverage<'_> {
    /// Filhos de outro trace ou thread são vínculos causais e não retiram
    /// tempo da pilha local. Um neto já está no intervalo do seu pai.
    pub(super) fn exclusive_ns(&self, parent: &Event) -> Option<u64> {
        if !self.complete {
            return None;
        }
        let mut remaining = parent.end_ns.checked_sub(parent.start_ns)?;
        let key = Some(parent.span);
        // Num leque de um único pai, nem a raiz nem as folhas precisam
        // de busca binária. Em árvores mistas só se percorre o grupo local.
        let Some(first) = self.children.first() else {
            return Some(remaining);
        };
        if key < first.parent || self.children.last().is_some_and(|e| e.parent < key) {
            return Some(remaining);
        }
        let start = if first.parent == key {
            0
        } else {
            self.children.partition_point(|e| e.parent < key)
        };
        let mut covered = parent.start_ns;
        for child in &self.children[start..] {
            if child.parent != key {
                break;
            }
            if child.thread != parent.thread || child.trace != parent.trace {
                continue;
            }
            if child.start_ns < parent.start_ns
                || child.end_ns > parent.end_ns
                || child.start_ns > child.end_ns
                || child.span == parent.span
            {
                return None;
            }
            remaining -= child.end_ns.saturating_sub(child.start_ns.max(covered));
            covered = covered.max(child.end_ns);
        }
        Some(remaining)
    }
}
