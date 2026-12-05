//! Estado Linux observado pelo ART durante a inicialização.
use super::{Pending, SPACE};
use crate::platform::memory::copy;
use std::cell::Cell;

thread_local! {
    static NAME: Cell<[u8; 16]> = const { Cell::new([0; 16]) };
}

pub(super) fn set_name(name: &[u8]) {
    let mut value = [0; 16];
    let length = name.len().min(15);
    value[..length].copy_from_slice(&name[..length]);
    NAME.set(value);
}

pub(super) fn thread_name(args: [u64; 6]) -> Result<i64, Pending> {
    let [option, address, ..] = args;
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if option == 16 {
        if !space.accessible(address, 16, true)? {
            return Ok(-14);
        }
        // SAFETY: saída de 16 bytes graváveis mantida pelo lock.
        return Ok(if unsafe { copy::write(address, &NAME.get()) } {
            0
        } else {
            -14
        });
    }
    let mut data = [0; 15];
    for (index, byte) in data.iter_mut().enumerate() {
        let Some(at) = address.checked_add(index) else {
            return Ok(-14);
        };
        if !space.accessible(at, 1, false)? || !copy::read(at, std::slice::from_mut(byte)) {
            return Ok(-14);
        }
        if *byte == 0 {
            break;
        }
    }
    set_name(&data);
    Ok(0)
}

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
        return Ok(-14);
    }
    // SAFETY: a saída rlimit64 pertence ao convidado e continua RW sob o lock.
    Ok(if unsafe { copy::write(address, &encoded) } {
        0
    } else {
        -14
    })
}

fn write_result(address: usize, data: &[u8], result: i64) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, data.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: saída Linux validada e mantida até a cópia.
    Ok(if unsafe { copy::write(address, data) } {
        result
    } else {
        -14
    })
}
