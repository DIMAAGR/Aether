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
    if resource == RLIMIT_NOFILE {
        let limit = (super::descriptors::OPEN_FILES as u64).to_le_bytes();
        return write_result(address, &[limit, limit].concat(), 0);
    }
    if resource != RLIMIT_STACK {
        return Err(Pending("getrlimit: recurso ainda não representado"));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let size = space
        .initial_stack_size()
        .ok_or(Pending("getrlimit: pilha inicial não publicada"))?;
    let mut encoded = [0u8; 16];
    // A reserva inicial tem capacidade fixa, sem crescimento além das guardas.
    encoded[..8].copy_from_slice(&size.to_le_bytes());
    encoded[8..].copy_from_slice(&size.to_le_bytes());
    if !space.accessible(address, encoded.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: a saída rlimit64 pertence ao convidado e continua RW sob o lock.
    Ok(if unsafe { copy::write(address, &encoded) } {
        0
    } else {
        -EFAULT
    })
}

fn write_result(address: usize, data: &[u8], result: i64) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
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
