//! ABI Linux AArch64 da thread inicial do processo de prova.
//! Números Linux só são interpretados aqui. O backend fornece os efeitos no host.
use crate::platform::process;
use std::sync::Mutex;

mod memory;

pub use memory::PAGE_SIZE;
use memory::{AddressSpace, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL};
pub(crate) use memory::{ImagePage, ImagePurpose};
use std::cell::Cell;

const SET_TID_ADDRESS: u64 = 96;
thread_local! { static CLEAR_CHILD_TID: Cell<u64> = const { Cell::new(0) }; }

fn set_tid_address(address: u64) -> Result<i64, Pending> {
    if !process::is_initial_thread() {
        return Err(Pending("set_tid_address fora da thread inicial"));
    }
    // Linux registra o endereço sem acessá-lo. O worker tem um único usuário
    // do mm e a saída do processo libera o estado, sem clear/wake de outra thread.
    CLEAR_CHILD_TID.set(address);
    Ok(i64::from(process::pid()))
}

/// # Safety
/// O dono mantém cada página válida e exclusiva pelo restante da sessão
/// descartável. O controle de proteção dessas páginas passa a AddressSpace.
pub(crate) unsafe fn publish_image(pages: Vec<ImagePage>) -> Result<(), Pending> {
    SPACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_image(pages)
}

const GETPID: u64 = 172;
const GETTID: u64 = 178;

/// Syscall fora do contrato atendido. O worker para sem executá-la.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending(pub &'static str);

impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Pending {}

// Um espaço de endereços por processo convidado; o worker tem uma thread.
static SPACE: Mutex<AddressSpace> = Mutex::new(AddressSpace::new());

/// Executa a syscall Linux `number` com os argumentos x0..x5 e devolve o valor
/// de x0 visto pelo convidado: resultado ou `-errno`.
pub fn syscall(number: u64, args: [u64; 6]) -> Result<i64, Pending> {
    let memory = |op: fn(&mut AddressSpace, [u64; 6]) -> Result<i64, Pending>| {
        let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        op(&mut space, args)
    };
    match number {
        SET_TID_ADDRESS => set_tid_address(args[0]),
        GETPID => Ok(i64::from(process::pid())),
        GETTID if process::is_initial_thread() => Ok(i64::from(process::pid())),
        GETTID => Err(Pending("gettid fora da thread inicial")),
        MMAP => memory(AddressSpace::mmap),
        MPROTECT => memory(AddressSpace::mprotect),
        MUNMAP => memory(AddressSpace::munmap),
        MREMAP => memory(AddressSpace::mremap),
        PRCTL => memory(AddressSpace::name),
        _ => Err(Pending("syscall fora do contrato")),
    }
}

/// Proteção efetiva no host da página que contém `address`, no formato
/// `rwx` de `/proc/self/maps`, ou `None` se ela não estiver mapeada.
pub fn effective_protection(address: usize) -> std::io::Result<Option<String>> {
    Ok(crate::platform::memory::protection_at(address)?.map(|p| p.to_string()))
}

// SAFETY: símbolo chamado exclusivamente pela ponte ARM64 com x0..x8 salvos
// numa pilha alinhada e válida, no filho dedicado ao bootstrap da imagem fixada.
#[unsafe(no_mangle)]
unsafe extern "C" fn aether_linux_svc(regs: *const [u64; 9]) -> i64 {
    // SAFETY: a cópia dos registradores vive até o retorno da ponte.
    let regs = unsafe { &*regs };
    let nr = regs[8];
    let args = regs[..6].try_into().expect("seis argumentos");
    match syscall(nr, args) {
        Ok(value) => {
            eprintln!("linux: nr={nr} retorno={value:#x}");
            value
        }
        Err(Pending(why)) => {
            eprintln!("linux: syscall pendente nr={nr} args={args:x?}: {why}");
            process::exit_worker(3)
        }
    }
}
