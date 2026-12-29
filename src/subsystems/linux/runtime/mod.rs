//! Estado Linux observado pelo ART durante a inicialização.
use crate::subsystems::linux::errno::EFAULT;
mod identity;
pub(super) use identity::{
    child_of_cwd, getcwd, name, process_name, set_cwd, set_name, thread_name,
};

use super::{Pending, SPACE};
use crate::platforms::memory::copy;

pub(super) fn uname(address: usize) -> Result<i64, Pending> {
    // Identidade do ABI convidado. A release referencia o kernel da prova.
    let fields = [
        "Linux",
        "aether",
        "6.6.30-aether",
        "Aether",
        "aarch64",
        "(none)",
    ];
    let mut encoded = [0; 6 * 65];
    for (field, bytes) in fields.iter().zip(encoded.chunks_exact_mut(65)) {
        bytes[..field.len()].copy_from_slice(field.as_bytes());
    }
    write_result(address, &encoded, 0)
}

pub(super) fn getrlimit(resource: u64, address: usize) -> Result<i64, Pending> {
    const RLIMIT_STACK: u64 = 3;
    const RLIMIT_NOFILE: u64 = 7;
    if !matches!(resource, RLIMIT_STACK | RLIMIT_NOFILE) {
        return Err(Pending("getrlimit: recurso ainda não representado"));
    }

    // A reserva da pilha e a saída devem pertencer à mesma imagem. Manter
    // SPACE até a cópia evita consultar outra imagem ou travar duas vezes.
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let limit = if resource == RLIMIT_STACK {
        space
            .initial_stack_size()
            .ok_or(Pending("getrlimit: pilha inicial não publicada"))?
    } else {
        super::descriptors::OPEN_FILES as u64
    };
    // O convidado tem limites fixos. rlim_cur e rlim_max são dois u64
    // contíguos, mesmo quando a quantidade de descritores cabe em i32.
    let word = limit.to_le_bytes();
    let mut encoded = [0; 16];
    encoded[..8].copy_from_slice(&word);
    encoded[8..].copy_from_slice(&word);
    write_locked(&space, address, &encoded, 0)
}

fn write_result(address: usize, data: &[u8], result: i64) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    write_locked(&space, address, data, result)
}

fn write_locked(
    space: &super::AddressSpace,
    address: usize,
    data: &[u8],
    result: i64,
) -> Result<i64, Pending> {
    if !space.accessible(address, data.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: saída Linux validada e mantida até a cópia.
    Ok(if unsafe { copy::write(address, data) } {
        result
    } else {
        -EFAULT
    })
}
