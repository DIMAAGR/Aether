//! Adaptação na carga do TPIDR_EL0 para artefatos auditados.
//! A imagem de entrada fica imutável. Os stubs ARM64 são publicados uma vez em RX.
//!
//! QGK: o Gate In resolve a estratégia e seus literais ([`strategy::Plan`]); o
//! acoplamento da sessão instancia a célula TLV da thread ([`in_session`]); a
//! execução segue o código especializado de cada sítio; a saída da sessão
//! restaura a célula anterior.
use crate::shared::algorithms::digest::sha256_hex;
use std::{io, ops::Range};

mod adaptation;
mod encoding;
use adaptation::{Adapted, encode, stub};
mod window;
pub(crate) use window::{measure_window, measure_window_threads, measure_window_with};
mod strategy;
#[cfg(feature = "tls-variants")]
mod variants;

pub use strategy::Strategy;
#[cfg(feature = "tls-variants")]
pub use variants::{Component, measure_component};

use encoding::{NOP, branch};
use strategy::{MRS, MSR, Plan, Site};

std::arch::global_asm!(include_str!("cell.S"));
std::arch::global_asm!(include_str!("bridge_frame.S"), include_str!("slot.S"));
unsafe extern "C" {
    fn aether_tls_slot_bridge();
    // Definida em cell.S. AAPCS64; devolve a célula da thread chamadora.
    fn aether_current_tls_cell() -> *mut usize;
    fn aether_linux_svc_bridge();
    #[cfg(feature = "localized-clock-diagnostics")]
    fn aether_diagnostic_clock_bridge();
    fn aether_linux_clone_bridge();
    fn aether_linux_teardown_bridge();
    fn aether_linux_enter_thread(sp: usize, resume: usize);
}

/// Célula da thread chamadora. O primeiro acesso instancia o bloco TLV.
fn cell() -> *mut usize {
    // SAFETY: função sem argumentos de cell.S. O ponteiro devolvido vale
    // enquanto a thread existir e só é usado por ela.
    unsafe { aether_current_tls_cell() }
}

const LINKER: &str = "3f3047ad0ce58675d3a106b1a5d67840e71f4c1a193f7062ec40ea740f349790";
pub(crate) const ARTD: &str = "0e9f6a527df464cf19fe713634f65e24084b9d746168adc22daf282e549e0c95";
const ARTD_SITES: &str = "921ab0a09130af491a533585423e29083977d1f31a8f15ee2060494386b5e44a";
pub(crate) const SERVICE_MANAGER: &str =
    "bb2d2848b381240ea26da09109d09026565e685a89b7abdbf168f3661bdbe46f";
const SERVICE_MANAGER_SITES: &str =
    "5a972b4f4007c09f56782569e927dd109275497ec3fb210db5dbfb514e7eead6";
pub(crate) const BOOTSTRAP_LINKER: &str =
    "3a3e519893aa23a5d311e6032a57cec875d47cc9071553b2358a46e6f66686db";
const BOOTSTRAP_LINKER_SITES: &str =
    "660b04a3551bba3a4988660f539ec7606ae4b4a03c7881bfebe3b7ebd35d9683";
const LINKER_SVC_SITES: &str = "eff0cd9e03e10a8305247bebd7b53f1cd96c945ade479c6b2f1e58d5f2e89ca9";
const LINKER_SITES: &str = "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad";
pub(crate) const DALVIKVM: &str =
    "25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47";
const HOT: &str = "f06030745444e452989bc3f1c8984357ae2fb6715a3d2c1b716322b6e54b6593";
const WINDOW: &str = "3f454d526e6b96bd4b84e4fc19695042e16d73fa0d442b8d5f302964ff302b06";

/// Adapta o artefato com a estratégia de produção.
pub(crate) fn prepare(file: &[u8], tail: usize) -> io::Result<Adapted> {
    prepare_with(Strategy::PRODUCTION, file, tail)
}

pub(crate) fn prepare_with(strategy: Strategy, file: &[u8], tail: usize) -> io::Result<Adapted> {
    adapt(&sha256_hex(file), strategy, file, tail)
}

// Uma única identificação SHA-256 por imagem decide o perfil admitido.
fn adapt(identity: &str, strategy: Strategy, file: &[u8], tail: usize) -> io::Result<Adapted> {
    let (text, expected_sites): (Range<usize>, Option<&str>) = match identity {
        LINKER => (0x4c000..0x15f908, Some(LINKER_SITES)),
        BOOTSTRAP_LINKER => (0x4c000..0x1600e8, Some(BOOTSTRAP_LINKER_SITES)),
        ARTD => (0x10000..0x41920, Some(ARTD_SITES)),
        SERVICE_MANAGER => (0x8000..0x131f4, Some(SERVICE_MANAGER_SITES)),
        DALVIKVM => (0x4000..0x4ee0, None),
        WINDOW | HOT => (0..file.len(), None), // Assembly próprio, só instruções.
        _ => return Err(io::Error::other("imagem fora do inventário TLS")),
    };
    encode(file, text, tail, expected_sites, &Plan::resolve(strategy)?)
}

pub(crate) fn prepare_dalvikvm(file: &[u8], tail: usize) -> io::Result<Adapted> {
    let identity = sha256_hex(file);
    if identity != DALVIKVM {
        return Err(io::Error::other("dalvikvm64 fora do inventário"));
    }
    let mut code = adapt(&identity, Strategy::PRODUCTION, file, tail)?;
    add_svc(file, 0x4000..0x4ee0, &mut code, tail, None, None)?;
    Ok(code)
}

pub(crate) fn current_cell() -> usize {
    cell() as usize
}

struct Restore(*mut usize, usize);
impl Drop for Restore {
    fn drop(&mut self) {
        // SAFETY: célula TLV desta thread, obtida no acoplamento da mesma sessão.
        unsafe { self.0.write(self.1) }
    }
}

/// # Safety
/// A sessão mantém a pilha, TLS e continuação Bionic autorizados até a saída.
pub(crate) unsafe fn enter_guest_thread(sp: usize, resume: usize, tls: usize) {
    in_session(|| {
        // SAFETY: célula TLV da thread atual. A sessão restaura seu valor na saída.
        unsafe { cell().write(tls) };
        reset_x18();
        // SAFETY: a transição salva a pilha Darwin e SYS_exit a restaura.
        unsafe { aether_linux_enter_thread(sp, resume) };
    });
}

/// Acopla a thread a uma sessão. O primeiro acesso à célula instancia o bloco
/// TLV da imagem, de modo que os stubs só percorrem o caminho rápido do thunk.
/// Uma nova sessão na mesma thread não herda ponteiros de uma imagem liberada.
pub(crate) fn in_session<T>(f: impl FnOnce() -> T) -> T {
    let cell = cell();
    // SAFETY: célula TLV desta thread; nenhuma outra thread a acessa.
    let _restore = Restore(cell, unsafe { cell.replace(0) });
    #[cfg(feature = "tls-variants")]
    variants::couple(cell);
    f()
}

// Mesmo formato de trecho auxiliar. A ponte Linux restaura todos os
// registradores e grava o retorno cru em x0 em vez de devolver uma célula.
pub(crate) fn add_linux_gates(original: &[u8], code: &mut Adapted, tail: usize) -> io::Result<()> {
    let (text, x18_sites) = match sha256_hex(original).as_str() {
        LINKER => (0x4c000..0x15f9e0, x18::LINKER_X18),
        BOOTSTRAP_LINKER => (0x4c000..0x1601c0, x18::BOOTSTRAP_LINKER_X18),
        _ => return Err(io::Error::other("linker Linux desconhecido")),
    };
    add_svc(original, text, code, tail, Some(LINKER_SVC_SITES), None)?;
    x18::patch(original, code, tail, 0, x18_sites)
}

fn add_svc(
    original: &[u8],
    text: Range<usize>,
    code: &mut Adapted,
    tail: usize,
    expected: Option<&str>,
    thread_sites: Option<[usize; 2]>,
) -> io::Result<()> {
    // The optional digest covers original sites, never the generated gates.
    let mut inventory = expected.map(|hash| (hash, Vec::new()));
    for pc in text.step_by(4) {
        let word = u32::from_le_bytes(original[pc..pc + 4].try_into().unwrap());
        if word & 0xffe0001f != 0xd4000001 {
            continue;
        }
        if word != 0xd4000001 {
            return Err(io::Error::other("imediato SVC inesperado"));
        }
        if let Some((_, inventory)) = &mut inventory {
            inventory.extend((pc as u32).to_le_bytes());
            inventory.extend(word.to_le_bytes());
        }
        let slot = tail + code.stubs.len();
        let mut gate = stub(MRS, slot, code.text_base + pc + 4)?;
        gate[12..16].copy_from_slice(&NOP.to_le_bytes());
        let bridge = match thread_sites {
            #[cfg(feature = "localized-clock-diagnostics")]
            // Apenas a libc pinada tem sítios de thread registrados. O PT_LOAD
            // RX dessa imagem começa no offset 0x44000.
            Some(_) if pc == 0xbec04 - 0x44000 => {
                if original.get(pc - 4..pc) != Some(&0xd2800e28u32.to_le_bytes()) {
                    return Err(io::Error::other(
                        "seletor de clock_gettime do Bionic divergente",
                    ));
                }
                aether_diagnostic_clock_bridge
            }
            Some([clone, _]) if pc == clone => {
                if original.get(pc + 4..pc + 8) != Some(&0xb40000a0u32.to_le_bytes()) {
                    return Err(io::Error::other("continuação do clone Bionic divergente"));
                }
                aether_linux_clone_bridge
            }
            Some([_, teardown]) if pc == teardown => {
                let exit = [0xd2800000u32, 0x52800ba8, 0xd4000001];
                if !exit.into_iter().enumerate().all(|(i, word)| {
                    let at = pc + 4 * (i + 1);
                    original.get(at..at + 4) == Some(&word.to_le_bytes())
                }) {
                    return Err(io::Error::other("continuação da saída Bionic divergente"));
                }
                aether_linux_teardown_bridge
            }
            _ => aether_linux_svc_bridge,
        };
        gate[32..40].copy_from_slice(&(bridge as *const () as usize).to_le_bytes());
        code.file[pc..pc + 4].copy_from_slice(&branch(code.text_base + pc, slot)?.to_le_bytes());
        code.stubs.extend(gate);
    }
    if inventory.is_some_and(|(hash, bytes)| hash != sha256_hex(&bytes)) {
        return Err(io::Error::other("inventário SVC divergente"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

mod library;
mod x18;
pub(crate) use library::{
    CodeImage, CodeSegment, admit_neighbor_code, admit_package_code, art_relro,
    inspect_fixed_code, late_code, publish_fixed_code, sealed_code,
};
pub(crate) use x18::{read as read_x18, reset as reset_x18, write as write_x18};
