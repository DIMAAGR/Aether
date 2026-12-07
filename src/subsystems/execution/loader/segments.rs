use super::{LoadError, LoadedImage};
use crate::platforms::memory::{self, Protection, Reservation};
use crate::subsystems::execution::elf::{ElfImage, LoadSegment, PAGE_SIZE};

impl LoadedImage {
    pub(super) fn map(image: &ElfImage<'_>) -> Result<Self, LoadError> {
        Self::map_segments(image.segments(), image.bytes())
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
