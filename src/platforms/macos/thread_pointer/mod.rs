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
pub(crate) use adaptation::Adapted;
use adaptation::{encode, stub};
mod window;
pub(crate) use window::{measure_window, measure_window_threads, measure_window_with};
mod strategy;
#[cfg(feature = "tls-variants")]
mod variants;

pub use strategy::Strategy;
#[cfg(feature = "tls-variants")]
pub use variants::{Component, measure_component};

use encoding::NOP;
pub(crate) use encoding::branch;
pub(crate) use strategy::{MRS, MSR};
use strategy::{Plan, Site};

std::arch::global_asm!(include_str!("cell.S"));
std::arch::global_asm!(include_str!("slot.S"));
unsafe extern "C" {
    fn aether_tls_slot_bridge();
    // Definida em cell.S. AAPCS64; devolve a célula da thread chamadora.
    fn aether_current_tls_cell() -> *mut usize;
    fn aether_linux_svc_bridge();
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

pub(crate) const HOT: &str = "f06030745444e452989bc3f1c8984357ae2fb6715a3d2c1b716322b6e54b6593";
pub(crate) const WINDOW: &str = "3f454d526e6b96bd4b84e4fc19695042e16d73fa0d442b8d5f302964ff302b06";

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

pub(crate) fn add_svc(
    original: &[u8],
    text: Range<usize>,
    code: &mut Adapted,
    tail: usize,
    expected: Option<&str>,
    thread_sites: Option<[usize; 2]>,
) -> io::Result<()> {
    let mut inventory = Vec::new();
    for pc in text.step_by(4) {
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
        let bridge = match thread_sites {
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
        code.file[pc..pc + 4].copy_from_slice(&branch(pc, slot)?.to_le_bytes());
        code.stubs.extend(gate);
    }
    if expected.is_some_and(|hash| hash != sha256_hex(&inventory)) {
        return Err(io::Error::other("inventário SVC divergente"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

mod x18;
pub(crate) use x18::patch as patch_x18;
pub(crate) use x18::{read as read_x18, reset as reset_x18, write as write_x18};

/// Emite a adaptação de uma faixa previamente admitida pelo chamador.
pub(crate) fn adapt_image(
    file: &[u8],
    text: Range<usize>,
    tail: usize,
    expected: Option<&str>,
    strategy: Strategy,
) -> io::Result<Adapted> {
    encode(file, text, tail, expected, &Plan::resolve(strategy)?)
}
