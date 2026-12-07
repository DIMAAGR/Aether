//! Adaptação na carga do TPIDR_EL0 para artefatos auditados.
//! A imagem de entrada fica imutável. Os stubs ARM64 são publicados uma vez em RX.
//!
//! QGK: o Gate In resolve a estratégia e seus literais ([`strategy::Plan`]); o
//! acoplamento da sessão instancia a célula TLV da thread ([`in_session`]); a
//! execução segue o código especializado de cada sítio; a saída da sessão
//! restaura a célula anterior.
use crate::shared::algorithms::digest::sha256_hex;
use std::{io, ops::Range};

mod encoding;
mod strategy;
#[cfg(feature = "tls-variants")]
mod variants;

pub use strategy::Strategy;
#[cfg(feature = "tls-variants")]
pub use variants::{Component, measure_component};

use encoding::{NOP, branch};
use strategy::{MRS, MSR, Plan, Site};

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

pub(crate) struct Adapted {
    pub file: Vec<u8>,
    pub stubs: Vec<u8>,
    pub sites: usize,
}

const LINKER: &str = "3f3047ad0ce58675d3a106b1a5d67840e71f4c1a193f7062ec40ea740f349790";
const LINKER_SITES: &str = "cb086e7ba6ae6070343fbbe01d56644fef2c5a656539b0e54a53fa8cd2eab2ad";
pub(crate) const DALVIKVM: &str =
    "25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47";
const HOT: &str = "f06030745444e452989bc3f1c8984357ae2fb6715a3d2c1b716322b6e54b6593";
const WINDOW: &str = "3f454d526e6b96bd4b84e4fc19695042e16d73fa0d442b8d5f302964ff302b06";

// Referência da AET-014. Salva x16/LR, resolve a célula Darwin e efetua a única
// operação convidada. O destino pode ser o próprio LR. Nenhuma instrução do
// stub altera NZCV.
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

fn encode(
    file: &[u8],
    text: Range<usize>,
    tail: usize,
    expected_sites: Option<&str>,
    plan: &Plan,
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
    // Área auxiliar dimensionada para o inventário conhecido do linker auditado.
    let mut stubs = Vec::with_capacity(if expected_sites.is_some() {
        48 << 10
    } else {
        4 << 10
    });
    stubs.extend(plan.pool());
    let pool = tail;
    let mut inventory = Vec::with_capacity(8 << 10);
    let mut sites = 0;
    let words = file[text.clone()]
        .chunks_exact(4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
    for (pc, op) in text.clone().step_by(4).zip(words) {
        if !matches!(op & !31, MRS | MSR) {
            continue;
        }
        inventory.extend((pc as u32).to_le_bytes());
        inventory.extend(op.to_le_bytes());
        sites += 1;
        let location = tail
            .checked_add(stubs.len())
            .ok_or_else(|| io::Error::other("offset TLS inválido"))?;
        let word = match plan.site(op, pc, location, pool)? {
            Site::Rewrite(word) => word,
            Site::Stub(code) => {
                stubs.extend(code);
                branch(pc, location)?
            }
            Site::Code(code) => {
                stubs.extend(code.bytes());
                branch(pc, location)?
            }
        };
        output[pc..pc + 4].copy_from_slice(&word.to_le_bytes());
    }
    // A área termina alinhada em 8 bytes: quem acrescentar trechos com
    // literais de 64 bits depois dela os mantém alinhados.
    while stubs.len() % 8 != 0 {
        stubs.extend(NOP.to_le_bytes());
    }
    if expected_sites.is_some_and(|expected| expected != sha256_hex(&inventory)) {
        return Err(io::Error::other("sítios TLS divergem do inventário LLVM"));
    }
    Ok(Adapted {
        file: output,
        sites,
        stubs,
    })
}

/// Janela própria publicada em RX com a estratégia pedida.
struct Window {
    memory: super::memory::Reservation,
}

impl Window {
    fn publish(strategy: Strategy, bytes: &[u8]) -> io::Result<Window> {
        use super::memory::{Protection, Reservation, page_size};
        let identity = sha256_hex(bytes);
        if !matches!(identity.as_str(), WINDOW | HOT) {
            return Err(io::Error::other("janela ARM64 desconhecida"));
        }
        let page = page_size();
        let adapted = adapt(&identity, strategy, bytes, page)?;
        let mut memory = Reservation::new(2 * page)?;
        memory.load(0..page, 0, &adapted.file, Protection::ReadExecute)?;
        memory.load(
            page..2 * page,
            page,
            &adapted.stubs,
            Protection::ReadExecute,
        )?;
        // Em MAP_JIT o kernel relata `rwx`; a efetiva por thread tem de ser RX.
        let regions = memory.regions()?;
        if regions.is_empty()
            || regions.iter().any(|r| {
                let effective = r.effective_protection();
                !effective.execute || effective.write
            })
        {
            return Err(io::Error::other("janela de TLS sem proteção RX"));
        }
        Ok(Window { memory })
    }

    fn entry(&self) -> *const u8 {
        self.memory.base() as *const u8
    }
}

/// Mantém a imagem própria viva até o fim de todos os callbacks da medição.
pub(crate) fn measure_window<T>(bytes: &[u8], run: impl FnOnce(*const u8) -> T) -> io::Result<T> {
    measure_window_with(Strategy::PRODUCTION, bytes, run)
}

pub(crate) fn measure_window_with<T>(
    strategy: Strategy,
    bytes: &[u8],
    run: impl FnOnce(*const u8) -> T,
) -> io::Result<T> {
    let window = Window::publish(strategy, bytes)?;
    let result = in_session(|| run(window.entry()));
    window.memory.release()?;
    Ok(result)
}

/// Executa `run` em `threads` threads, cada uma acoplada à própria sessão.
/// A janela é liberada depois que todas terminam.
pub(crate) fn measure_window_threads<T: Send>(
    strategy: Strategy,
    bytes: &[u8],
    threads: usize,
    run: impl Fn(usize, *const u8) -> T + Sync,
) -> io::Result<Vec<T>> {
    let window = Window::publish(strategy, bytes)?;
    let entry = window.entry() as usize;
    let results = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|index| {
                let run = &run;
                scope.spawn(move || in_session(|| run(index, entry as *const u8)))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("thread da medição"))
            .collect()
    });
    window.memory.release()?;
    Ok(results)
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
    if sha256_hex(original) != LINKER {
        return Err(io::Error::other("linker Linux desconhecido"));
    }
    add_svc(
        original,
        0x4c000..0x15f9e0,
        code,
        tail,
        Some("eff0cd9e03e10a8305247bebd7b53f1cd96c945ade479c6b2f1e58d5f2e89ca9"),
        None,
    )?;
    x18::patch(original, code, tail, 0, x18::LINKER_X18)
}

fn add_svc(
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

mod library;
mod x18;
pub(crate) use library::{art_relro, publish_fixed_code};
pub(crate) use x18::{read as read_x18, reset as reset_x18, write as write_x18};
