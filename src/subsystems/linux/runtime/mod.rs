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

/// `sysinfo(2)`, with the memory that `/proc/meminfo` shows.
pub(super) fn sysinfo(address: usize) -> Result<i64, Pending> {
    let memory = crate::platforms::memory_pressure::HostMemory::current()
        .map_err(|_| Pending("estatísticas de memória do Darwin indisponíveis"))?;
    let (seconds, nanos) =
        crate::platforms::process::clock_time(crate::platforms::process::Clock::BootTime)
            .map_err(|_| Pending("relógio Darwin indisponível"))?;
    let mut loads = [0.0; 3];
    // SAFETY: the array has the three places that the call may write.
    if unsafe { libc::getloadavg(loads.as_mut_ptr(), 3) } != 3 {
        return Err(Pending("carga do Darwin indisponível"));
    }
    let free = (memory.free)
        .checked_sub(memory.speculative)
        .ok_or(Pending("contagem de páginas especulativas inconsistente"))?;
    let swap = (memory.swap_free + memory.swap_used, memory.swap_free);
    let data = system_information(
        // Linux counts a second that has begun.
        seconds as u64 + u64::from(nanos != 0),
        loads,
        (memory.total, free),
        swap,
    );
    write_result(address, &data, 0)
}

/// `struct sysinfo` of a 64-bit kernel, with sizes in bytes.
fn system_information(
    uptime: u64,
    loads: [f64; 3],
    (total, free): (u64, u64),
    (swap, swap_free): (u64, u64),
) -> [u8; 112] {
    // Darwin tells no shared pages nor buffers apart, and arm64 has no high
    // memory. An app sees no process but its own, here as in `/proc`.
    let [one, five, fifteen] = loads.map(|load| (load * 65536.0) as u64);
    let words = [
        uptime, one, five, fifteen, total, free, 0, 0, swap, swap_free, 1, 0, 0, 1,
    ];
    let mut data = [0; 112];
    for (word, bytes) in words.iter().zip(data.chunks_exact_mut(8)) {
        bytes.copy_from_slice(&word.to_le_bytes());
    }
    data
}

#[test]
fn system_information_has_the_layout_of_linux() {
    let data = system_information(7, [1.0, 0.5, 0.0], (8 << 30, 1 << 30), (3 << 20, 1 << 20));
    let word = |at: usize| u64::from_le_bytes(data[at..at + 8].try_into().unwrap());
    assert_eq!([word(0), word(8), word(16), word(24)], [7, 65536, 32768, 0]);
    assert_eq!([word(32), word(40)], [8 << 30, 1 << 30]);
    assert_eq!([word(64), word(72)], [3 << 20, 1 << 20]);
    assert_eq!(data[80..82], [1, 0], "procs");
    assert_eq!(data[104..108], [1, 0, 0, 0], "mem_unit");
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
