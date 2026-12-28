//! Load policy for both native 16 KiB libraries and the 4 KiB compatibility
//! path. A decodable program header alone never authorizes executable memory.
use super::super::error::{format_err, unsupported};
use super::super::{ElfError, ErrorKind, LoadSegment, MAX_VADDR_END, PAGE_SIZE};
use crate::core::constants::units::{KIB, MIB};

/// Verifica que nenhuma página de 16 KiB combina `PF_X` com bytes graváveis
/// mutáveis pós-relocação (`PF_W` fora de `PT_GNU_RELRO`), conforme o layout
/// compatível do AOSP `bionic/linker/linker_phdr.cpp`.
pub(in super::super) fn verify_16k_wx_separation(
    segments: &[LoadSegment],
    relro: Option<(u64, u64)>,
) -> Result<(), ElfError> {
    let relro_range = match relro {
        Some((v, m)) if m > 0 => Some((
            v,
            v.checked_add(m)
                .ok_or_else(|| format_err("PT_GNU_RELRO overflow"))?,
        )),
        _ => None,
    };
    let page_of = |addr: u64| addr / PAGE_SIZE;
    let mut exec_pages = std::collections::BTreeSet::new();
    for seg in segments.iter().filter(|s| s.flags.execute) {
        let p0 = page_of(seg.vaddr);
        let p1 = page_of(seg.end() - 1);
        for p in p0..=p1 {
            exec_pages.insert(p);
        }
    }
    for seg in segments.iter().filter(|s| s.flags.write) {
        // The linker seals the whole last page of `PT_GNU_RELRO`, which may
        // end past the segment that it protects.
        let (r_start, r_end) = relro_range.unwrap_or((seg.end(), seg.end()));
        let mutable_spans = [
            (seg.vaddr, seg.end().min(r_start)),
            (seg.vaddr.max(r_end), seg.end()),
        ];
        for (start, end) in mutable_spans {
            if start >= end {
                continue;
            }
            let p0 = page_of(start);
            let p1 = page_of(end - 1);
            for p in p0..=p1 {
                if exec_pages.contains(&p) {
                    return Err(ElfError::new(
                        ErrorKind::Alignment,
                        format!(
                            "conflito W^X na página de 16 KiB {:#x}: código executável e dados mutáveis fora de PT_GNU_RELRO ({:#x}..{:#x}) compartilham a mesma página",
                            p * PAGE_SIZE,
                            start,
                            end
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn validate_load_impl(
    bytes: &[u8],
    total_len: u64,
    segment: &LoadSegment,
    previous: Option<&LoadSegment>,
    granularity: u64,
    streamed_scs: Option<Option<u64>>,
) -> Result<(), ElfError> {
    let at = |what: &str| format!("PT_LOAD em {:#x}: {what}", segment.vaddr);

    let file_end = segment.offset.checked_add(segment.filesz);
    if file_end.is_none_or(|end| end > total_len) {
        return Err(format_err(at(&format!(
            "arquivo truncado: o segmento termina após os {total_len} bytes do arquivo"
        ))));
    }
    if segment.filesz > segment.memsz {
        return Err(format_err(at("p_filesz maior que p_memsz")));
    }
    if segment.memsz == 0 {
        return Err(unsupported(at("segmento vazio")));
    }
    if segment
        .vaddr
        .checked_add(segment.memsz)
        .is_none_or(|end| end > MAX_VADDR_END)
    {
        return Err(unsupported(at(&format!(
            "segmento termina após o endereço virtual de {} MiB",
            MAX_VADDR_END / MIB
        ))));
    }

    let alignment = |what: String| ElfError::new(ErrorKind::Alignment, at(&what));
    if !segment.align.is_power_of_two() {
        return Err(format_err(at(&format!(
            "p_align {:#x} não é potência de 2",
            segment.align
        ))));
    }
    if segment.align < granularity {
        return Err(alignment(format!(
            "p_align {:#x} menor que {} KiB; ELF exclusivo de páginas de {} KiB está fora do recorte",
            segment.align,
            granularity / KIB,
            segment.align / KIB
        )));
    }
    if segment.offset % granularity != segment.vaddr % granularity {
        return Err(alignment(format!(
            "p_offset {:#x} e p_vaddr {:#x} não são congruentes módulo {} KiB",
            segment.offset,
            segment.vaddr,
            granularity / KIB
        )));
    }

    let flags = segment.flags;
    if !flags.read {
        return Err(unsupported(at("segmento sem leitura")));
    }
    if flags.write && flags.execute {
        return Err(unsupported(at("segmento gravável e executável viola W^X")));
    }

    if flags.execute {
        if let Some(hit) = streamed_scs {
            if let Some(addr) = hit {
                return Err(unsupported(at(&format!(
                    "ShadowCallStack em {addr:#x} requer gate x18"
                ))));
            }
        } else {
            let start = segment.offset as usize;
            let padding = ((4 - segment.vaddr % 4) % 4) as usize;
            let segment_bytes = &bytes[start..start + segment.filesz as usize];
            let code = segment_bytes.get(padding..).unwrap_or_default();
            for (i, word) in code.chunks_exact(4).enumerate() {
                // Par gerado pelo NDK para guardar/restaurar LR na pilha x18.
                // A busca identifica esta forma. Outros usos do registrador
                // ainda dependem de auditoria da imagem e prova de execução.
                let opcode = u32::from_le_bytes(word.try_into().expect("palavra de 4 bytes"));
                if matches!(opcode, 0xf800_865e | 0xf85f_8e5e) {
                    return Err(unsupported(at(&format!(
                        "ShadowCallStack em {:#x} requer gate x18",
                        segment.vaddr + (padding + i * 4) as u64
                    ))));
                }
            }
        }
    }

    if let Some(previous) = previous {
        if segment.vaddr < previous.vaddr {
            return Err(format_err(at("PT_LOAD fora de ordem crescente")));
        }
        let prev_end_page = previous.end().div_ceil(granularity) * granularity;
        let curr_start_page = (segment.vaddr / granularity) * granularity;
        if curr_start_page < prev_end_page {
            return Err(alignment(format!(
                "compartilha uma página de {} KiB com o segmento em {:#x}",
                granularity / KIB,
                previous.vaddr
            )));
        }
    }
    Ok(())
}
