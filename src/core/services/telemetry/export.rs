//! Escrita no consumidor. O lote é validado antes do primeiro byte externo.
//! Um erro do próprio destino ainda exige descartar o temporário não publicado.

use super::Batch;
use super::activation::Mode;
use super::aggregate::Groups;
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

impl Batch {
    pub(crate) fn write_json(&self, mut output: impl Write, budget: usize) -> io::Result<()> {
        output.write_all(&self.encode(Mode::Detailed, false, 0, budget, None)?)
    }

    pub(super) fn encode(
        &self,
        mode: Mode,
        expired: bool,
        discarded: u64,
        budget: usize,
        groups: Option<Groups>,
    ) -> io::Result<Vec<u8>> {
        let mut buffer = Vec::new();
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
            mode,
            expired,
            discarded
        )?;
        if let Some(groups) = groups {
            buffer.extend_from_slice(b"\"methods\":[");
            for (index, ((name, module, file, line), totals)) in groups.into_iter().enumerate() {
                if index > 0 {
                    buffer.push(b',');
                }
                write!(
                    buffer,
                    concat!(
                        "{{\"name\":\"{}\",\"module\":\"{}\",\"file\":\"{}\",\"line\":{},",
                        "\"calls\":\"{}\",\"errors\":\"{}\",\"bytes\":\"{}\",\"total_ns\":\"{}\",\"max_ns\":\"{}\"}}"
                    ),
                    metadata(name)?,
                    metadata(module)?,
                    metadata(file)?,
                    line,
                    totals.calls,
                    totals.errors,
                    totals.bytes,
                    totals.total_ns,
                    totals.max_ns
                )?;
                if buffer.len() > budget.min(MAX_EXPORT) {
                    return Err(io::ErrorKind::FileTooLarge.into());
                }
            }
        } else {
            buffer.extend_from_slice(b"\"events\":[");
            let coverage = self.coverage();
            for (index, event) in self.events.iter().enumerate() {
                let site = event.site;
                let metrics = event.metrics;
                if index > 0 {
                    buffer.push(b',');
                }
                write!(
                    buffer,
                    concat!(
                        "{{\"name\":\"{}\",\"module\":\"{}\",\"file\":\"{}\",\"line\":{},",
                        "\"thread\":\"{}\",\"trace\":\"{}\",\"span\":\"{}\",\"parent\":{},",
                        "\"start_ns\":\"{}\",\"end_ns\":\"{}\",\"inclusive_ns\":{},\"exclusive_ns\":{},",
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
                    metrics.bytes,
                    OptionalU64(metrics.cpu_ns),
                    OptionalU64(metrics.wait_ns),
                    OptionalU64(metrics.allocations),
                    event.outcome
                )?;
                if buffer.len() > budget.min(MAX_EXPORT) {
                    return Err(io::ErrorKind::FileTooLarge.into());
                }
            }
        }
        buffer.extend_from_slice(b"]}");
        if buffer.len() > budget.min(MAX_EXPORT) {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        Ok(buffer)
    }
}
