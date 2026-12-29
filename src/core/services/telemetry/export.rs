//! Escrita no consumidor. O lote é validado antes do primeiro byte externo.
//! Um erro do próprio destino ainda exige descartar o temporário não publicado.

use super::Batch;
use super::activation::Mode;
use super::aggregate::{Groups, Totals};
use std::fmt;
use std::io::{self, Write};

pub(super) const MAX_EXPORT: usize = 64 * 1024 * 1024;

/// JSON v2 preserva inteiros de 64 bits como texto decimal e ausência como
/// null. Formatar no destino evita seis Strings temporárias por evento.
struct OptionalU64(Option<u64>);

impl fmt::Display for OptionalU64 {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(value) => write!(output, "\"{value}\""),
            None => output.write_str("null"),
        }
    }
}

fn metadata(text: &str) -> io::Result<&str> {
    if text.is_empty()
        || text.len() > 256
        || text.starts_with('/')
        || text.contains("..")
        || !text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_./:-".contains(&c))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

/// What the report states about its capture and the batch does not hold.
pub(super) struct Statement {
    pub mode: Mode,
    pub expired: bool,
    pub discarded: u64,
    /// Largest report, in bytes.
    pub budget: usize,
    /// Choose the rows to list. Every value still comes from the whole batch.
    pub minimum_ns: Option<u64>,
    /// Stated only by a trace, which promises the stream up to these bounds.
    pub bounds: Option<Bounds>,
}

pub(super) struct Bounds {
    pub queue: usize,
    pub events: usize,
    pub duration_ns: u128,
}

impl Statement {
    fn selection(&self, output: &mut Vec<u8>, unit: &str, total: usize, selected: usize) {
        if let Some(minimum) = self.minimum_ns {
            output.extend_from_slice(
                format!(
                    concat!(
                        "\"selection\":{{\"min_ns\":\"{}\",\"unit\":\"{}\",",
                        "\"total\":\"{}\",\"selected\":\"{}\"}},"
                    ),
                    minimum, unit, total, selected
                )
                .as_bytes(),
            );
        }
    }
}

impl Batch {
    pub(crate) fn write_json(&self, mut output: impl Write, budget: usize) -> io::Result<()> {
        let statement = Statement {
            mode: Mode::Detailed,
            expired: false,
            discarded: 0,
            budget,
            minimum_ns: None,
            bounds: None,
        };
        output.write_all(&self.encode(&statement, None, None)?)
    }

    pub(super) fn encode(
        &self,
        statement: &Statement,
        groups: Option<Groups>,
        critical: Option<&[u64]>,
    ) -> io::Result<Vec<u8>> {
        let mut buffer = Vec::new();
        let budget = statement.budget.min(MAX_EXPORT);
        let ctx = self.context;
        let loss = self.loss;
        write!(
            buffer,
            concat!(
                "{{\"v\":2,\"session\":\"{}\",\"generation\":\"{}\",\"process\":\"{}\",",
                "\"pid\":{},\"closed\":{},\"fragmented\":{},\"loss\":{{\"full\":\"{}\",\"disconnected\":\"{}\",",
                "\"invalid\":\"{}\",\"depth\":\"{}\"}},",
                "\"mode\":\"{:?}\",\"expired\":{},\"discarded\":\"{}\","
            ),
            ctx.session,
            ctx.generation,
            ctx.process,
            ctx.pid,
            self.closed,
            self.fragmented,
            loss.full,
            loss.disconnected,
            loss.invalid,
            loss.depth,
            statement.mode,
            statement.expired,
            statement.discarded
        )?;
        if let Some(bounds) = &statement.bounds {
            write!(
                buffer,
                concat!(
                    "\"limits\":{{\"queue\":\"{}\",\"events\":\"{}\",",
                    "\"bytes\":\"{}\",\"duration_ns\":\"{}\"}},"
                ),
                bounds.queue, bounds.events, statement.budget, bounds.duration_ns
            )?;
        }
        if let Some(groups) = groups {
            // One long call is enough to list a method. Its totals keep the
            // short calls, so they can still be compared with another report.
            let listed = |t: &Totals| statement.minimum_ns.is_none_or(|least| t.max_ns >= least);
            let selected = groups.sites.values().filter(|t| listed(t)).count();
            statement.selection(&mut buffer, "methods", groups.sites.len(), selected);
            buffer.extend_from_slice(b"\"methods\":[");
            let complete = self.complete();
            let sites = groups
                .sites
                .into_iter()
                .filter(|(_, totals)| listed(totals));
            for (index, ((name, module, file, line), totals)) in sites.enumerate() {
                if index > 0 {
                    buffer.push(b',');
                }
                write!(
                    buffer,
                    concat!(
                        "{{\"name\":\"{}\",\"module\":\"{}\",\"file\":\"{}\",\"line\":{},",
                        "\"calls\":\"{}\",\"errors\":\"{}\",\"bytes\":\"{}\",\"total_ns\":\"{}\",\"max_ns\":\"{}\",",
                        "\"unclassified\":\"{}\",\"exclusive_ns\":"
                    ),
                    metadata(name)?,
                    metadata(module)?,
                    metadata(file)?,
                    line,
                    totals.calls,
                    totals.errors,
                    totals.bytes,
                    totals.total_ns,
                    totals.max_ns,
                    totals.unclassified
                )?;
                match totals.exclusive_ns.filter(|_| complete) {
                    Some(own) => write!(buffer, "\"{own}\"}}")?,
                    None => buffer.extend_from_slice(b"null}"),
                }
                if buffer.len() > budget {
                    return Err(io::ErrorKind::FileTooLarge.into());
                }
            }
        } else {
            let keep = statement.minimum_ns.map(|least| self.selected(least));
            let kept = |index: usize| keep.as_ref().is_none_or(|keep| keep[index]);
            if let Some(keep) = &keep {
                let selected = keep.iter().filter(|keep| **keep).count();
                statement.selection(&mut buffer, "events", keep.len(), selected);
            }
            buffer.extend_from_slice(b"\"events\":[");
            let coverage = self.coverage();
            // `index` stays the position in the batch, as in `critical`.
            let mut first = true;
            for (index, event) in self.events.iter().enumerate().filter(|(i, _)| kept(*i)) {
                let site = event.site;
                let metrics = event.metrics;
                if !std::mem::take(&mut first) {
                    buffer.push(b',');
                }
                write!(
                    buffer,
                    concat!(
                        "{{\"name\":\"{}\",\"module\":\"{}\",\"file\":\"{}\",\"line\":{},",
                        "\"thread\":\"{}\",\"trace\":\"{}\",\"span\":\"{}\",\"parent\":{},",
                        "\"start_ns\":\"{}\",\"end_ns\":\"{}\",\"inclusive_ns\":{},\"exclusive_ns\":{},",
                        "\"critical_ns\":{},",
                        "\"bytes\":\"{}\",\"cpu_ns\":{},\"wait_ns\":{},\"allocations\":{},",
                        "\"outcome\":\"{:?}\"}}"
                    ),
                    metadata(site.name)?,
                    metadata(site.module)?,
                    metadata(site.file)?,
                    site.line,
                    event.thread,
                    event.trace,
                    event.span,
                    OptionalU64(event.parent),
                    event.start_ns,
                    event.end_ns,
                    OptionalU64(event.end_ns.checked_sub(event.start_ns)),
                    OptionalU64(coverage.exclusive_ns(event)),
                    OptionalU64(critical.map(|own| own[index])),
                    metrics.bytes,
                    OptionalU64(metrics.cpu_ns),
                    OptionalU64(metrics.wait_ns),
                    OptionalU64(metrics.allocations),
                    event.outcome
                )?;
                if buffer.len() > budget {
                    return Err(io::ErrorKind::FileTooLarge.into());
                }
            }
        }
        buffer.extend_from_slice(b"]}");
        if buffer.len() > budget {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        Ok(buffer)
    }
}
