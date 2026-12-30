//! A library built for pages of 4 KiB, laid out again for pages of 16 KiB
//! (ADR 109), for the linker of the image, which refuses the original.
//!
//! No address inside the library changes. Each byte moves to the offset of
//! the file that equals its address, and the headers describe whole pages.
//! One page may hold the end of the code and the start of `PT_GNU_RELRO`. The
//! linker gets it as data, relocates it and makes it read-only. Only then does
//! the host turn it into code.
use super::{
    CodeRange, ElfError, LoadSegment, PAGE_SIZE, executable_ranges, format_err,
    headers::{self, PT_GNU_RELRO, PT_LOAD, PT_NULL},
    page_segments, unsupported,
};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at, u64_at};

const EHDR: usize = 64;
const PHDR: usize = 56;
const SHDR: usize = 64;
const SHF_ALLOC: u64 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Aligned {
    pub(crate) bytes: Vec<u8>,
    /// What runs from the start, as for any library.
    pub(crate) ranges: Vec<CodeRange>,
    /// The page of data that opens with code, up to the end of it, and runs
    /// once it is sealed. `data` bytes of headers come first.
    pub(crate) late: Option<CodeRange>,
}

/// Whether some `PT_LOAD` asks for less than the page of the host. The start
/// of the file is enough. Anything unclear is not.
pub(crate) fn built_for_4k(start: &[u8]) -> bool {
    if start.len() < EHDR || !start.starts_with(b"\x7fELF\x02\x01") {
        return false;
    }
    let count = u16_at(start, 56) as usize;
    let table = usize::try_from(u64_at(start, 32)).ok().and_then(|at| {
        let end = at.checked_add(count * PHDR)?;
        start.get(at..end)
    });
    table.is_some_and(|table| {
        (table.chunks_exact(PHDR)).any(|ph| u32_at(ph, 0) == PT_LOAD && u64_at(ph, 48) < PAGE_SIZE)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Code,
    Data,
    Constant,
}

struct Page {
    kind: Kind,
    /// Code that shares the page with what the linker relocates.
    late: bool,
    /// Something here stays writable.
    mutable: bool,
}

struct Run {
    kind: Kind,
    start: u64,
    file_end: u64,
    end: u64,
    /// The page after the last one.
    next: u64,
}

fn overlap(a: (u64, u64), b: (u64, u64)) -> bool {
    a.0.max(b.0) < a.1.min(b.1)
}

fn page(segments: &[LoadSegment], relro: (u64, u64), at: u64) -> Option<Page> {
    let span = (at, at + PAGE_SIZE);
    segments.first()?;
    let (mut code, mut data, mut mutable) = (false, false, false);
    for segment in segments {
        code |= segment.flags.execute;
        data |= segment.flags.write;
        mutable |= segment.flags.write
            && (overlap(span, (segment.vaddr, segment.end().min(relro.0)))
                || overlap(span, (segment.vaddr.max(relro.1), segment.end())));
    }
    Some(Page {
        kind: match (code, data) {
            (_, true) => Kind::Data,
            (true, false) => Kind::Code,
            _ => Kind::Constant,
        },
        late: code && data,
        mutable,
    })
}

/// The same library for pages of 16 KiB, or why its layout does not allow it.
pub(crate) fn aligned_copy(original: &[u8]) -> Result<Aligned, ElfError> {
    let found = headers::parse_compat_4k(original)?;
    let segments = &found.segments;
    let (first, last) = (&segments[0], &segments[segments.len() - 1]);
    let table = found.phoff as usize..found.phoff as usize + found.phnum as usize * PHDR;
    if first.vaddr != 0 || first.offset != 0 || table.end as u64 > first.filesz {
        return Err(unsupported("biblioteca de 4 KiB que não começa pelos cabeçalhos"));
    }
    let relro = (found.relro).map_or((0, 0), |(start, size)| (start, start + size));

    let mut runs: Vec<Run> = Vec::new();
    let mut late = None;
    let mut sealed: Option<(u64, u64)> = None;
    let mut remaining = segments.as_slice();
    for at in (0..last.end()).step_by(PAGE_SIZE as usize) {
        let segments = page_segments(&mut remaining, at);
        let Some(page) = page(segments, relro, at) else {
            continue;
        };
        let next = at + PAGE_SIZE;
        let same = (runs.last()).is_some_and(|run| run.kind == page.kind && run.next == at);
        if !same || page.late {
            runs.push(Run {
                kind: page.kind,
                start: at,
                file_end: at,
                end: at,
                next: at,
            });
        }
        let run = runs.last_mut().expect("a run was just opened");
        run.next = next;
        run.end = next.min(last.end());
        for s in segments.iter().filter(|s| overlap((at, next), (s.vaddr, s.vaddr + s.filesz))) {
            run.file_end = run.file_end.max(next.min(s.vaddr + s.filesz));
        }
        if run.kind != Kind::Data {
            // Nothing but the file is behind these.
            run.end = run.file_end;
        }
        if page.late {
            let mut code = segments.iter().filter(|s| s.flags.execute);
            let written = segments.iter().find(|s| s.flags.write);
            // The code comes before all that is relocated, and that only
            // once: verify_16k_wx_separation refused what stays writable.
            let (Some(only), None, Some(written)) = (code.next(), code.next(), written) else {
                return Err(unsupported("página de 16 KiB com mais de um trecho de código"));
            };
            if late.is_some() || only.vaddr > written.vaddr || page.mutable {
                return Err(unsupported("página de 16 KiB com código depois dos dados"));
            }
            late = Some(CodeRange {
                offset: at,
                size: only.end() - at,
                data: only.vaddr.max(at) - at,
            });
        }
        if overlap((at, next), relro) && !page.mutable {
            sealed = match sealed {
                None => Some((at, next)),
                Some((start, end)) if end == at => Some((start, next)),
                Some(_) => return Err(unsupported("PT_GNU_RELRO partido em páginas de 16 KiB")),
            };
        }
    }
    if late.is_some_and(|late| sealed.is_none_or(|(start, _)| start != late.offset)) {
        return Err(unsupported("página de código fora do começo de PT_GNU_RELRO"));
    }

    let size = (segments.iter()).map(|s| s.vaddr + s.filesz).max().unwrap_or(0);
    let mut bytes = vec![0; usize::try_from(size).map_err(|_| format_err("imagem grande"))?];
    for s in segments {
        let (from, to, len) = (s.offset as usize, s.vaddr as usize, s.filesz as usize);
        bytes[to..to + len].copy_from_slice(&original[from..from + len]);
    }

    let mut runs = runs.into_iter();
    for ph in bytes[table].chunks_exact_mut(PHDR) {
        let put = |ph: &mut [u8], at: usize, value: u64| {
            ph[at..at + 8].copy_from_slice(&value.to_le_bytes());
        };
        // Offset, address, physical address, and both sizes.
        let place = |ph: &mut [u8], start: u64, file: u64, memory: u64| {
            for (at, value) in [(8, start), (16, start), (24, start), (32, file), (40, memory)] {
                put(ph, at, value);
            }
        };
        match u32_at(ph, 0) {
            PT_LOAD => match runs.next() {
                Some(run) => {
                    let flags: u32 = match run.kind {
                        Kind::Code => 5,
                        Kind::Data => 6,
                        Kind::Constant => 4,
                    };
                    ph[4..8].copy_from_slice(&flags.to_le_bytes());
                    place(ph, run.start, run.file_end - run.start, run.end - run.start);
                    put(ph, 48, PAGE_SIZE);
                }
                None => ph[..4].copy_from_slice(&PT_NULL.to_le_bytes()),
            },
            PT_GNU_RELRO => match sealed {
                Some((start, end)) => {
                    let (file, memory) = (end.min(size).max(start), end.min(last.end()));
                    place(ph, start, file - start, memory - start);
                }
                None => ph[..4].copy_from_slice(&PT_NULL.to_le_bytes()),
            },
            _ => {
                let address = u64_at(ph, 16);
                if u64_at(ph, 32) != 0 {
                    put(ph, 8, address);
                }
            }
        }
    }
    if runs.next().is_some() {
        return Err(unsupported("mais segmentos de 16 KiB que PT_LOAD"));
    }
    sections(original, &mut bytes)?;
    // What the library must be from here on, checked as any other.
    let ranges = executable_ranges(&bytes)?;
    Ok(Aligned { bytes, ranges, late })
}

/// The linker reads the table of sections to find the dynamic one. Those in
/// memory follow it, their names come along, and no other is kept.
fn sections(original: &[u8], bytes: &mut Vec<u8>) -> Result<(), ElfError> {
    let absent = || format_err("tabela de seções ausente ou truncada");
    let slice = |offset: u64, size: u64| {
        let start = usize::try_from(offset).ok()?;
        original.get(start..start.checked_add(usize::try_from(size).ok()?)?)
    };
    let count = u16_at(original, 60) as usize;
    if u16_at(original, 58) as usize != SHDR || count == 0 {
        return Err(absent());
    }
    let mut table = slice(u64_at(original, 40), (count * SHDR) as u64)
        .ok_or_else(absent)?
        .to_vec();
    let names = u16_at(original, 62) as usize;
    for (index, row) in table.chunks_exact_mut(SHDR).enumerate() {
        let offset = if u64_at(row, 8) & SHF_ALLOC != 0 {
            u64_at(row, 16)
        } else if index == names {
            let text = slice(u64_at(row, 24), u64_at(row, 32)).ok_or_else(absent)?;
            let at = bytes.len() as u64;
            bytes.extend_from_slice(text);
            at
        } else {
            row.fill(0);
            continue;
        };
        row[24..32].copy_from_slice(&offset.to_le_bytes());
    }
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    let at = bytes.len() as u64;
    bytes[40..48].copy_from_slice(&at.to_le_bytes());
    bytes.extend_from_slice(&table);
    Ok(())
}

#[cfg(test)]
mod reconstrucao {
    use super::tests::fixture;
    use super::*;

    #[test]
    fn page_window_matches_full_scan_at_boundaries_and_gaps() {
        let segment = |vaddr, memsz, filesz| LoadSegment {
            vaddr,
            memsz,
            filesz,
            offset: vaddr,
            align: 4096,
            flags: super::super::SegmentFlags { read: true, write: false, execute: false },
        };
        let p = PAGE_SIZE;
        let segments = [
            segment(0, 4096, 4096),
            segment(8192, 8192, 0),
            segment(p, p + 4096, p),
            segment(4 * p + 4096, 4096, 1),
        ];
        let mut remaining = segments.as_slice();
        for at in (0..6 * p).step_by(p as usize) {
            let expected = segments.iter().filter(|s| overlap((at, at + p), (s.vaddr, s.end())));
            assert!(page_segments(&mut remaining, at).iter().eq(expected), "{at:#x}");
        }
        assert!(remaining.is_empty());
    }

    #[test]
    fn rejects_overflow_before_selecting_pages() {
        let mut bytes = fixture("libaether_compat_4k_relro.so");
        let start = u64_at(&bytes, 32) as usize;
        let load = bytes[start..]
            .chunks_exact_mut(PHDR)
            .find(|ph| u32_at(ph, 0) == PT_LOAD)
            .unwrap();
        load[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
        let error = aligned_copy(&bytes).unwrap_err();
        assert!(error.message.contains("endereço virtual"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn fixture(name: &str) -> Vec<u8> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/elf-compat-4k/build");
        std::fs::read(format!("{directory}/{name}")).expect("tests/fixtures/elf-compat-4k/build.sh")
    }

    #[test]
    fn a_library_for_4k_keeps_every_address() {
        let original = fixture("libaether_compat_4k_relro.so");
        assert!(built_for_4k(&original) && executable_ranges(&original).is_err());
        let aligned = aligned_copy(&original).unwrap();
        assert!(!built_for_4k(&aligned.bytes));
        let (before, after) = (
            headers::parse_compat_4k(&original).unwrap(),
            headers::parse(&aligned.bytes, false).unwrap(),
        );
        assert_eq!(before.dynamic, after.dynamic);
        for s in &before.segments {
            let (from, to, len) = (s.offset as usize, s.vaddr as usize, s.filesz as usize);
            let skip = if to == 0 { 64 + before.phnum as usize * PHDR } else { 0 };
            assert_eq!(original[from + skip..from + len], aligned.bytes[to + skip..to + len]);
        }
        // Every segment starts a page, and none may be written and run.
        for s in &after.segments {
            assert_eq!((s.offset, s.vaddr % PAGE_SIZE), (s.vaddr, 0));
            assert!(!(s.flags.write && s.flags.execute));
        }
        let (start, size) = after.relro.unwrap();
        let (was, len) = before.relro.unwrap();
        assert!(start % PAGE_SIZE == 0 && start + size <= (was + len).next_multiple_of(PAGE_SIZE));
        if let Some(late) = aligned.late {
            assert_eq!(late.offset, start);
        }
        // The same bytes give the same file, which is what a digest names.
        assert_eq!(aligned_copy(&original).unwrap(), aligned);
    }

    #[test]
    fn code_beside_what_stays_writable_is_refused() {
        assert!(aligned_copy(&fixture("libaether_compat_4k_conflict.so")).is_err());
        let mut stripped = fixture("libaether_compat_4k_relro.so");
        stripped[60..62].fill(0);
        assert!(aligned_copy(&stripped).is_err());
        assert!(!built_for_4k(b"\x7fELF") && !built_for_4k(&[0; 128]));
    }
}
