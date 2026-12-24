use super::{LoadError, LoadedImage};
use crate::platforms::memory::{self, Protection, Reservation};
use crate::subsystems::execution::elf::{ElfImage, LoadSegment, PAGE_SIZE};

impl LoadedImage {
    pub(super) fn map(image: &ElfImage<'_>) -> Result<Self, LoadError> {
        if image.is_compat_4k() {
            return Self::map_compat_4k(image);
        }
        Self::map_segments(image.segments(), image.bytes())
    }

    /// Mapeamento compatível 4 KiB sob W^X (AET-061 / ADR 109): reserva a
    /// imagem inteira em páginas de 16 KiB inicialmente `RW-` (jamais `RWX`),
    /// copia os `PT_LOAD` nos seus `vaddr` exatos de 4 KiB e delega a transição
    /// final (`R-X` / `R--` / `RW-`) para `bind` após as relocações.
    fn map_compat_4k(image: &ElfImage<'_>) -> Result<Self, LoadError> {
        let host_page = memory::page_size();
        if PAGE_SIZE as usize % host_page != 0 {
            return Err(LoadError::HostPage(host_page));
        }
        let segments = image.segments();
        let bytes = image.bytes();
        let first_page = segments[0].page_range().0;
        let last_page = segments.last().expect("PT_LOAD admitido").page_range().1;
        let span = (last_page - first_page) as usize;
        let mut reservation = Reservation::new(span).map_err(|source| LoadError::Host {
            step: "reserva de endereços (4 KiB compat)",
            source,
        })?;
        reservation
            .load(0..span, 0, &[], Protection::ReadWrite)
            .map_err(|source| LoadError::Host {
                step: "preparação RW (4 KiB compat)",
                source,
            })?;
        for segment in segments {
            let file = segment.offset() as usize;
            let data = &bytes[file..file + segment.filesz() as usize];
            let at = (segment.vaddr() - first_page) as usize;
            reservation
                .write(at, data)
                .map_err(|source| LoadError::Host {
                    step: "carga de segmento (4 KiB compat)",
                    source,
                })?;
        }
        Ok(Self {
            reservation,
            first_page,
            dependency: None,
            initializers: Vec::new(),
            finalizers: Vec::new(),
        })
    }

    // Os dois chamadores fornecem os PT_LOAD já validados para estes bytes.
    pub(in crate::subsystems::execution) fn map_segments(
        segments: &[LoadSegment],
        bytes: &[u8],
    ) -> Result<Self, LoadError> {
        Self::map_segments_with_code(segments, bytes, &[])
    }

    pub(in crate::subsystems::execution) fn map_segments_with_code(
        segments: &[LoadSegment],
        bytes: &[u8],
        extra: &[u8],
    ) -> Result<Self, LoadError> {
        let host_page = memory::page_size();
        if PAGE_SIZE as usize % host_page != 0 {
            return Err(LoadError::HostPage(host_page));
        }

        let first_page = segments[0].page_range().0;
        let last_page = segments.last().expect("PT_LOAD admitido").page_range().1;
        let span = (last_page - first_page) as usize;
        let len = span + extra.len().next_multiple_of(PAGE_SIZE as usize);
        let mut reservation = Reservation::new(len).map_err(|source| LoadError::Host {
            step: "reserva de endereços",
            source,
        })?;

        for segment in segments {
            let file = segment.offset() as usize;
            let data = &bytes[file..file + segment.filesz() as usize];
            let (start, end) = segment.page_range();
            let pages = (start - first_page) as usize..(end - first_page) as usize;
            let data_at = (segment.vaddr() - first_page) as usize;
            reservation
                .load(pages, data_at, data, protection_for(segment))
                .map_err(|source| LoadError::Host {
                    step: "carga de segmento",
                    source,
                })?;
        }

        if !extra.is_empty() {
            reservation
                .load(span..len, span, extra, Protection::ReadExecute)
                .map_err(|source| LoadError::Host {
                    step: "carga do código do backend",
                    source,
                })?;
        }
        Ok(Self {
            reservation,
            first_page,
            dependency: None,
            initializers: Vec::new(),
            finalizers: Vec::new(),
        })
    }
}

fn protection_for(segment: &LoadSegment) -> Protection {
    // `validate_load` já rejeitou W+X e segmentos sem leitura.
    let flags = segment.flags();
    match (flags.write, flags.execute) {
        (true, _) => Protection::ReadWrite,
        (false, true) => Protection::ReadExecute,
        (false, false) => Protection::Read,
    }
}
