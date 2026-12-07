use std::io::Write;

use crate::platforms::memory::Region;
use crate::subsystems::execution::elf::{AddressPlace, ElfImage, RelocationSource};
use crate::subsystems::execution::loader::LoadedImage;

/// Relocações listadas uma a uma no relatório; as demais são contadas.
const MAX_LISTED_RELOCATIONS: usize = 16;

pub(super) fn image(out: &mut impl Write, image: &ElfImage<'_>) {
    writeln!(
        out,
        "ELF: ELF64 AArch64 ET_DYN, SONAME {}",
        image.soname().unwrap_or("(ausente)")
    )
    .ok();
    for s in image.segments() {
        // A parte além de `p_filesz` (BSS) é zerada pelo loader.
        let zeroed = match s.memsz() - s.filesz() {
            0 => String::new(),
            bss => format!(", arquivo {:#x}, zerados {bss:#x}", s.filesz()),
        };
        writeln!(
            out,
            "PT_LOAD {:#07x}..{:#07x} {} offset {:#x} align {:#x}{zeroed}",
            s.vaddr(),
            s.end(),
            s.flags(),
            s.offset(),
            s.align()
        )
        .ok();
    }

    if let Some(relro) = image.relro() {
        let (start, end) = relro.page_range();
        writeln!(
            out,
            "PT_GNU_RELRO {:#07x}..{:#07x}, páginas {start:#07x}..{end:#07x}",
            relro.vaddr(),
            relro.end()
        )
        .ok();
    }
    if image.executable_stack_requested() {
        writeln!(
            out,
            "PT_GNU_STACK: pilha executável pedida; ignorada, como no linker do Android"
        )
        .ok();
    }
    let relatives = image
        .relocations()
        .iter()
        .filter(|r| matches!(r.source(), RelocationSource::Relative(_)))
        .count();
    if relatives > 0 {
        writeln!(out, "relocações: {} R_AARCH64_RELATIVE", relatives).ok();
    }
}

pub(super) fn relocations(out: &mut impl Write, image: &ElfImage<'_>, loaded: &LoadedImage) {
    writeln!(
        out,
        "mapeamento: {} bytes em {:#x}",
        loaded.len(),
        loaded.base()
    )
    .ok();
    let (first_page, _) = image.page_span();
    for relocation in image.relocations().iter().take(MAX_LISTED_RELOCATIONS) {
        let (name, library) = match relocation.source() {
            RelocationSource::Imported(name) => (name.as_str(), image.needed()),
            RelocationSource::Defined(symbol) => (symbol.name(), image.soname()),
            RelocationSource::Relative(place) => {
                // Distância do addend à base, com sinal: cabe em i128 sem overflow.
                let delta = relocation.addend() as i128 - first_page as i128;
                let sign = if delta < 0 { '-' } else { '+' };
                let description = match place {
                    AddressPlace::Segment => "",
                    AddressPlace::SegmentEnd => " (fim exclusivo de segmento)",
                    AddressPlace::ReservationEnd => " (fim exclusivo da reserva)",
                    AddressPlace::Reservation => " (fora dos segmentos, dentro da imagem)",
                    AddressPlace::Outside => " (fora da imagem)",
                };
                writeln!(
                    out,
                    "  +{:#07x} = base {sign} {:#x} = {:#x}{description}",
                    relocation.offset() - first_page,
                    delta.unsigned_abs(),
                    loaded.relative_value(relocation.addend())
                )
                .ok();
                continue;
            }
        };
        writeln!(
            out,
            "ABS64 em {:#x}: {} -> {name}, addend {}",
            relocation.offset(),
            library.unwrap_or("(sem SONAME)"),
            relocation.addend()
        )
        .ok();
    }
    if let Some(hidden) = image
        .relocations()
        .len()
        .checked_sub(MAX_LISTED_RELOCATIONS)
        .filter(|&n| n > 0)
    {
        writeln!(out, "  … e mais {hidden} relocações").ok();
    }
    if let Some(relro) = image.relro() {
        let (start, end) = relro.page_range();
        writeln!(
            out,
            "RELRO: +{:#07x}..+{:#07x} rw- durante a relocação, r-- depois",
            start - first_page,
            end - first_page
        )
        .ok();
    }
}

pub(super) fn regions(out: &mut impl Write, regions: &[Region]) {
    for region in regions {
        writeln!(out, "  {region}").ok();
    }
}

pub(super) fn jit_regions(out: &mut impl Write, jit: usize) {
    if jit > 0 {
        // Em MAP_JIT, o kernel reporta as páginas de código como `rwx`; a
        // proteção efetiva por thread acima é `r-x`. A janela de escrita é por
        // thread e do publicador, e não contém código nativo hostil, que pode
        // abri-la (AET-093, investigação de segurança inconclusiva).
        writeln!(
            out,
            "W^X: {jit} região(ões) de código em MAP_JIT — kernel rwx, efetivo r-x por thread; \
             não é fronteira contra código convidado não confiável (AET-093)"
        )
        .ok();
    }
}

pub(super) fn released(out: &mut impl Write, released: usize, provider_size: Option<usize>) {
    if let Some(size) = provider_size {
        writeln!(
            out,
            "provedor | mapeamentos liberados: {size} bytes, nenhuma região restante no intervalo"
        )
        .ok();
    }
    writeln!(
        out,
        "mapeamentos liberados: {released} bytes, nenhuma região restante no intervalo"
    )
    .ok();
}
