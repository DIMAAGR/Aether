use super::{MRS, MSR, NOP, Plan, Site, aether_tls_slot_bridge, branch, sha256_hex};
use std::{io, ops::Range};

pub(crate) struct Adapted {
    pub(super) text_base: usize,
    pub file: Vec<u8>,
    pub stubs: Vec<u8>,
    pub sites: usize,
}

// Referência da AET-014. Salva x16/LR, resolve a célula Darwin e efetua a única
// operação convidada. O destino pode ser o próprio LR. Nenhuma instrução do
// stub altera NZCV.
pub(super) fn stub(op: u32, pc: usize, resume: usize) -> io::Result<Vec<u8>> {
    let reg = op & 31;
    let read = op & !31 == MRS;
    let mut words = [
        0xa9bf7bf0, // stp x16,x30,[sp,#-16]!
        0x580000f0, // ldr x16, literal em +32
        0xd63f0200, // blr x16
        NOP,
        NOP,
        0xa8c17bf0, // ldp x16,x30,[sp],#16
        branch(pc + 24, resume)?,
        NOP,
    ];
    let saved = matches!(reg, 16 | 30);
    let stack_slot = if reg == 30 { 1 << 10 } else { 0 };
    if read {
        words[3] = 0xf9400200 | if saved { 30 } else { reg }; // ldr Xt,[x16]
        if saved {
            words[4] = 0xf90003fe | stack_slot;
        } // str x30,[sp,#slot]
    } else {
        if saved {
            words[3] = 0xf94003fe | stack_slot;
        }
        words[4] = 0xf9000200 | if saved { 30 } else { reg }; // str Xt,[x16]
    }
    let mut out: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    out.extend((aether_tls_slot_bridge as *const () as usize).to_le_bytes());
    Ok(out)
}

pub(super) fn encode(
    file: &[u8],
    text: Range<usize>,
    tail: usize,
    expected_sites: Option<&str>,
    plan: &Plan,
) -> io::Result<Adapted> {
    encode_at(file, text, 0, tail, expected_sites, plan)
}

// Offsets in the audited inventory remain relative to the file. Only branch
// encoding uses the common origin of the text and auxiliary reservations.
pub(super) fn encode_at(
    file: &[u8],
    text: Range<usize>,
    text_base: usize,
    tail: usize,
    expected_sites: Option<&str>,
    plan: &Plan,
) -> io::Result<Adapted> {
    if text.end > file.len()
        || text_base.checked_add(text.end).is_none()
        || text_base % 8 != 0
        || (text_base == 0 && text.end > tail)
        || (text_base != 0 && tail != 0)
        || text.start % 4 != 0
        || text.end % 4 != 0
        || tail % 8 != 0
    {
        return Err(io::Error::other("layout do código TLS inválido"));
    }
    // Nos perfis admitidos os offsets de .text coincidem com os endereços virtuais.
    let mut output = file.to_vec();
    // Área auxiliar dimensionada para o inventário conhecido do linker auditado.
    let mut stubs = Vec::with_capacity(if expected_sites.is_some() {
        48 << 10
    } else {
        4 << 10
    });
    stubs.extend(plan.pool());
    let pool = tail;
    // Only the pinned inventory check consumes these pairs. Every image
    // still needs the site count and the same validation and adaptation.
    let mut inventory = expected_sites.map(|expected| (expected, Vec::with_capacity(8 << 10)));
    let mut sites = 0;
    let words = file[text.clone()]
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    for (pc, op) in text.clone().step_by(4).zip(words) {
        if !matches!(op & !31, MRS | MSR) {
            continue;
        }
        if let Some((_, inventory)) = &mut inventory {
            inventory.extend((pc as u32).to_le_bytes());
            inventory.extend(op.to_le_bytes());
        }
        sites += 1;
        let location = tail
            .checked_add(stubs.len())
            .ok_or_else(|| io::Error::other("offset TLS inválido"))?;
        let word = match plan.site(op, text_base + pc, location, pool)? {
            Site::Rewrite(word) => word,
            Site::Stub(code) => {
                stubs.extend(code);
                branch(text_base + pc, location)?
            }
            Site::Code(code) => {
                stubs.extend(code.bytes());
                branch(text_base + pc, location)?
            }
        };
        output[pc..pc + 4].copy_from_slice(&word.to_le_bytes());
    }
    // A área termina alinhada em 8 bytes: quem acrescentar trechos com
    // literais de 64 bits depois dela os mantém alinhados.
    while stubs.len() % 8 != 0 {
        stubs.extend(NOP.to_le_bytes());
    }
    if inventory.is_some_and(|(expected, bytes)| expected != sha256_hex(&bytes)) {
        return Err(io::Error::other("sítios TLS divergem do inventário LLVM"));
    }
    Ok(Adapted {
        text_base,
        file: output,
        sites,
        stubs,
    })
}
