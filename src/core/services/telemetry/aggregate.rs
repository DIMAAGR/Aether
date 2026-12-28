use crate::core::contracts::telemetry::{Context, Event, Loss, Outcome};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Totals {
    pub calls: u64,
    pub errors: u64,
    pub bytes: u128,
    pub total_ns: u128,
    pub max_ns: u64,
}

type SiteKey = (&'static str, &'static str, &'static str, u32);
pub(super) type Groups = BTreeMap<SiteKey, Totals>;

/// No modo agregado o consumidor atualiza o grupo e descarta o evento.
pub(super) fn accumulate(groups: &mut Groups, event: &Event) {
    let site = event.site;
    let entry = groups
        .entry((site.name, site.module, site.file, site.line))
        .or_default();
    let elapsed = event.end_ns - event.start_ns;
    entry.calls += 1;
    entry.errors += u64::from(matches!(event.outcome, Outcome::Error | Outcome::Panicked));
    entry.bytes += u128::from(event.metrics.bytes);
    entry.total_ns += u128::from(elapsed);
    entry.max_ns = entry.max_ns.max(elapsed);
}

pub(crate) struct Batch {
    pub context: Context,
    pub events: Vec<Event>,
    pub loss: Loss,
    pub closed: bool,
    pub fragmented: bool,
}

/// Índice por pai, construído uma vez por lote pelo consumidor. IDs de
/// escopo são únicos por sessão. Nenhum mapa é mantido na thread medida.
pub(super) struct Coverage<'a> {
    complete: bool,
    children: BTreeMap<u64, Vec<&'a Event>>,
}

impl Batch {
    pub(super) fn coverage(&self) -> Coverage<'_> {
        let complete = self.closed && !self.fragmented && self.loss == Loss::default();
        let mut children = BTreeMap::<_, Vec<_>>::new();
        if complete {
            for event in &self.events {
                if let Some(parent) = event.parent {
                    children.entry(parent).or_default().push(event);
                }
            }
            for group in children.values_mut() {
                group.sort_unstable_by_key(|event| event.start_ns);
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
        let mut covered = parent.start_ns;
        for child in self.children.get(&parent.span).into_iter().flatten() {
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
