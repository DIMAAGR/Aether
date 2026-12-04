//! Adaptação na carga do TPIDR_EL0 para artefatos auditados.
//! A imagem de entrada fica imutável. Os stubs ARM64 são publicados uma vez em RX.
use crate::shared::algorithms::digest::sha256_hex;
use std::{cell::Cell, io, ops::Range};

std::arch::global_asm!(include_str!("slot.S"));
unsafe extern "C" {
    fn aether_tls_slot_bridge();
    fn aether_linux_svc_bridge();
}

thread_local! { static GUEST_TP: Cell<usize> = const { Cell::new(0) }; }

// SAFETY: símbolo privado do backend no binário final, usado pelo slot.S.
// A célula vive nesta thread e só é usada durante a chamada síncrona.
#[unsafe(no_mangle)]
extern "C" fn aether_current_tls_cell() -> *mut usize {
    GUEST_TP.with(Cell::as_ptr)
}

pub(crate) struct Adapted {
    pub file: Vec<u8>,
    pub stubs: Vec<u8>,
    pub sites: usize,
}

const MRS: u32 = 0xd53bd040;
const MSR: u32 = 0xd51bd040;
const STUB_BYTES: usize = 40;
const NOP: u32 = 0xd503201f;
const LINKER: &str = "3f3047ad0ce58675d3a106b1a5d67840e71f4c1a193f7062ec40ea740f349790";
const HOT: &str = "9fee74734da57c6d60f67f735b21a69edd6586e0a1b29ac2cd80c635a8192593";
const WINDOW: &str = "3f454d526e6b96bd4b84e4fc19695042e16d73fa0d442b8d5f302964ff302b06";

fn branch(from: usize, to: usize) -> io::Result<u32> {
    let delta = (to as i128) - (from as i128);
    if delta % 4 != 0 || !(-(1 << 27)..(1 << 27)).contains(&delta) {
        return Err(io::Error::other("destino de B fora do alcance"));
    }
    Ok(0x14000000 | (delta as u32 >> 2 & 0x03ff_ffff))
}

// Salva x16/LR, resolve a célula Darwin e efetua a única operação convidada.
// O destino pode ser o próprio LR. Nenhuma instrução do stub altera NZCV.
fn stub(op: u32, pc: usize, resume: usize) -> io::Result<Vec<u8>> {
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

pub(crate) fn prepare(file: &[u8], tail: usize) -> io::Result<Adapted> {
    let identity = sha256_hex(file);
    let (text, expected_sites): (Range<usize>, Option<&str>) = match identity.as_str() {
        LINKER => (
            0x4c000..0x15f908,
            Some("cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad"),
        ),
        WINDOW | HOT => (0..file.len(), None), // Assembly próprio, só instruções.
        _ => return Err(io::Error::other("imagem fora do inventário TLS")),
    };
    encode(file, text, tail, expected_sites)
}

fn encode(
    file: &[u8],
    text: Range<usize>,
    tail: usize,
    expected_sites: Option<&str>,
) -> io::Result<Adapted> {
    if text.end > file.len()
        || text.end > tail
        || text.start % 4 != 0
        || text.end % 4 != 0
        || tail % 8 != 0
    {
        return Err(io::Error::other("layout do código TLS inválido"));
    }
    // Nos perfis admitidos os offsets de .text coincidem com os endereços virtuais.
    let mut output = file.to_vec();
    let mut stubs = Vec::new();
    let mut inventory = Vec::new();
    for pc in text.step_by(4) {
        let op = u32::from_le_bytes(file[pc..pc + 4].try_into().unwrap());
        if !matches!(op & !31, MRS | MSR) {
            continue;
        }
        inventory.extend((pc as u32).to_le_bytes());
        inventory.extend(op.to_le_bytes());
        let location = tail
            .checked_add(stubs.len())
            .ok_or_else(|| io::Error::other("offset TLS inválido"))?;
        location
            .checked_add(STUB_BYTES)
            .ok_or_else(|| io::Error::other("fim do stub inválido"))?;
        stubs.extend(stub(op, location, pc + 4)?);
        output[pc..pc + 4].copy_from_slice(&branch(pc, location)?.to_le_bytes());
    }
    if expected_sites.is_some_and(|expected| expected != sha256_hex(&inventory)) {
        return Err(io::Error::other("sítios TLS divergem do inventário LLVM"));
    }
    Ok(Adapted {
        file: output,
        sites: stubs.len() / STUB_BYTES,
        stubs,
    })
}

/// Mantém a imagem própria viva até o fim de todos os callbacks da medição.
pub(crate) fn measure_window<T>(bytes: &[u8], run: impl FnOnce(*const u8) -> T) -> io::Result<T> {
    use super::memory::{Protection, Reservation, page_size};
    if !matches!(sha256_hex(bytes).as_str(), WINDOW | HOT) {
        return Err(io::Error::other("janela ARM64 desconhecida"));
    }
    let page = page_size();
    let adapted = prepare(bytes, page)?;
    let mut memory = Reservation::new(2 * page)?;
    memory.load(0..page, 0, &adapted.file, Protection::ReadExecute)?;
    memory.load(
        page..2 * page,
        page,
        &adapted.stubs,
        Protection::ReadExecute,
    )?;
    let regions = memory.regions()?;
    if regions.is_empty()
        || regions
            .iter()
            .any(|r| !r.protection.execute || r.protection.write)
    {
        return Err(io::Error::other("janela de TLS sem proteção RX"));
    }
    let result = in_session(|| run(memory.base() as *const u8));
    memory.release()?;
    Ok(result)
}

pub(crate) fn current_cell() -> usize {
    aether_current_tls_cell() as usize
}

struct Restore(usize);
impl Drop for Restore {
    fn drop(&mut self) {
        GUEST_TP.set(self.0);
    }
}

// Uma nova sessão na mesma thread não herda ponteiros de uma imagem liberada.
pub(crate) fn in_session<T>(f: impl FnOnce() -> T) -> T {
    let _restore = Restore(GUEST_TP.replace(0));
    f()
}

// Mesmo formato de trecho auxiliar. A ponte Linux restaura todos os
// registradores e grava o retorno cru em x0 em vez de devolver uma célula.
pub(crate) fn add_linux_gates(original: &[u8], code: &mut Adapted, tail: usize) -> io::Result<()> {
    if sha256_hex(original) != LINKER {
        return Err(io::Error::other("linker Linux desconhecido"));
    }
    let mut inventory = Vec::new();
    for pc in (0x4c000..0x15f9e0).step_by(4) {
        let word = u32::from_le_bytes(original[pc..pc + 4].try_into().unwrap());
        if word & 0xffe0001f != 0xd4000001 {
            continue;
        }
        if word != 0xd4000001 {
            return Err(io::Error::other("imediato SVC inesperado"));
        }
        inventory.extend((pc as u32).to_le_bytes());
        inventory.extend(word.to_le_bytes());
        let slot = tail + code.stubs.len();
        let mut gate = stub(MRS, slot, pc + 4)?;
        gate[12..16].copy_from_slice(&NOP.to_le_bytes());
        gate[32..40]
            .copy_from_slice(&(aether_linux_svc_bridge as *const () as usize).to_le_bytes());
        code.file[pc..pc + 4].copy_from_slice(&branch(pc, slot)?.to_le_bytes());
        code.stubs.extend(gate);
    }
    if sha256_hex(&inventory) != "eff0cd9e03e10a8305247bebd7b53f1cd96c945ade479c6b2f1e58d5f2e89ca9"
    {
        return Err(io::Error::other("inventário SVC divergente"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::memory::{Protection, Reservation, page_size};
    std::arch::global_asm!(include_str!("check.S"));
    unsafe extern "C" {
        fn aether_tls_check() -> usize;
        static aether_tls_check_end: u8;
        fn aether_tls_snapshot(before: *mut u64, after: *mut u64);
        static aether_tls_snapshot_end: u8;
    }

    #[test]
    fn preserves_live_registers_and_resets_nested_session() {
        let start = aether_tls_check as *const () as usize;
        let len = (&raw const aether_tls_check_end as usize) - start;
        assert!((4..256).contains(&len));
        // SAFETY: os dois símbolos delimitam a função própria em check.S.
        let bytes = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        let page = page_size();
        let adapted = encode(bytes, 0..len, page, None).unwrap();
        let mut image = Reservation::new(2 * page).unwrap();
        image
            .load(0..page, 0, &adapted.file, Protection::ReadExecute)
            .unwrap();
        image
            .load(
                page..2 * page,
                page,
                &adapted.stubs,
                Protection::ReadExecute,
            )
            .unwrap();
        in_session(|| {
            GUEST_TP.set(73);
            in_session(|| {
                assert_eq!(GUEST_TP.get(), 0);
                // SAFETY: instruções da fixture própria, assinatura e retorno de
                // check.S, imagem viva em RX. A função só usa a sua pilha e TLS.
                let result = unsafe {
                    std::mem::transmute::<usize, unsafe extern "C" fn() -> usize>(image.base())()
                };
                assert_eq!(result, 114);
                assert_eq!(GUEST_TP.get(), 41);
            });
            assert_eq!(GUEST_TP.get(), 73);
        });
        image.release().unwrap();
    }
    #[test]
    fn preserves_full_simd_status_and_general_registers_for_xzr() {
        let start = aether_tls_snapshot as *const () as usize;
        let len = (&raw const aether_tls_snapshot_end as usize) - start;
        let page = page_size();
        assert!(len < page);
        // SAFETY: instruções ARM64 delimitadas pelos símbolos da fixture em check.S.
        let code = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        let prepared = encode(code, 0..len, page, None).unwrap();
        let mut image = Reservation::new(2 * page).unwrap();
        image
            .load(0..page, 0, &prepared.file, Protection::ReadExecute)
            .unwrap();
        image
            .load(
                page..2 * page,
                page,
                &prepared.stubs,
                Protection::ReadExecute,
            )
            .unwrap();
        let mut before = [0u64; 100];
        let mut after = [0u64; 100];
        in_session(|| {
            GUEST_TP.set(123);
            // SAFETY: os dois buffers exclusivos têm os 800 bytes escritos
            // pela fixture. Código e stubs ficam vivos durante toda a chamada.
            unsafe {
                std::mem::transmute::<usize, unsafe extern "C" fn(*mut u64, *mut u64)>(
                    image.base(),
                )(before.as_mut_ptr(), after.as_mut_ptr());
            }
            assert_eq!(before, after);
            assert_eq!(before[98] & (3 << 22), 1 << 22);
            assert_ne!(before[99] & (1 << 27), 0);
            assert_eq!(GUEST_TP.get(), 0);
        });
        image.release().unwrap();
    }
    #[test]
    fn refuses_unknown_images_and_unreachable_stubs() {
        assert!(prepare(&MRS.to_le_bytes(), 16384).is_err());
        assert!(branch(0, 1 << 27).is_err());
        assert!(branch(0, 3).is_err());
    }
}
