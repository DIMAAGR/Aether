use super::{Pending, SPACE};
use crate::platforms::{memory::copy, process};
use crate::subsystems::linux::errno::{EFAULT, EINVAL};

pub(super) fn clock_gettime(args: [u64; 6]) -> Result<i64, Pending> {
    let [clock, address, ..] = args;
    // Linux lê clockid_t como inteiro com sinal de 32 bits.
    let clock = clock as i32;
    let source = match clock {
        0 => process::Clock::Realtime,
        // RAW (4) differs from MONOTONIC only by the slew of NTP.
        1 | 4 | 6 => process::Clock::Monotonic,
        2 => process::Clock::ProcessCpuTime,
        3 => process::Clock::ThreadCpuTime,
        7 => process::Clock::BootTime,
        // O perfil Android de referência reserva 10 e termina em CLOCK_TAI (11).
        10 | 12.. => return Ok(-EINVAL),
        // Bits baixos 0b111 não codificam relógio de CPU nem de descritor.
        id if id < 0 && id & 7 == 7 => return Ok(-EINVAL),
        _ => return Err(Pending("clock_gettime fora dos relógios do perfil")),
    };
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, 16, true)? {
        return Ok(-EFAULT);
    }
    let (seconds, nanos) =
        process::clock_time(source).map_err(|_| Pending("relógio Darwin indisponível"))?;
    let nanos = if clock == 6 {
        nanos / 1_000_000 * 1_000_000
    } else {
        nanos
    };
    let mut data = [0; 16];
    data[..8].copy_from_slice(&seconds.to_le_bytes());
    data[8..].copy_from_slice(&nanos.to_le_bytes());
    // SAFETY: o intervalo de saída é válido e gravável sob o lock.
    Ok(if unsafe { copy::write(address, &data) } {
        0
    } else {
        -EFAULT
    })
}

pub(super) fn gettimeofday(args: [u64; 6]) -> Result<i64, Pending> {
    let [address, timezone, ..] = args;
    // Two integers. Nothing sets the zone of the kernel, so it is UTC.
    let mut parts = vec![(timezone as usize, vec![0; 8])];
    if address != 0 {
        let (seconds, nanos) = process::clock_time(process::Clock::Realtime)
            .map_err(|_| Pending("relógio de tempo real Darwin indisponível"))?;
        let mut data = vec![0; 16];
        data[..8].copy_from_slice(&seconds.to_le_bytes());
        data[8..].copy_from_slice(&(nanos / 1000).to_le_bytes());
        // Linux writes the time first.
        parts.insert(0, (address as usize, data));
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    for (address, data) in parts.iter().filter(|(address, _)| *address != 0) {
        // SAFETY: a faixa de saída permanece gravável no espaço convidado sob o lock.
        if !space.accessible(*address, data.len(), true)?
            || !unsafe { copy::write(*address, data) }
        {
            return Ok(-EFAULT);
        }
    }
    Ok(0)
}

pub(super) fn nanosleep(args: [u64; 6]) -> Result<i64, Pending> {
    const NANOS_PER_SECOND: i64 = 1_000_000_000;
    const EINTR: i64 = 4;
    let [request, remainder, ..] = args;
    let mut data = [0; 16];
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(request as usize, data.len(), false)?
            || !copy::read(request as usize, &mut data)
        {
            return Ok(-EFAULT);
        }
    }
    let seconds = i64::from_le_bytes(data[..8].try_into().expect("tv_sec"));
    let nanos = i64::from_le_bytes(data[8..].try_into().expect("tv_nsec"));
    if seconds < 0 || !(0..NANOS_PER_SECOND).contains(&nanos) {
        return Ok(-EINVAL);
    }
    // Linux bounds the duration to its signed nanosecond representation.
    // Wait on the native thread without holding the guest address-space lock.
    let duration = seconds
        .saturating_mul(NANOS_PER_SECOND)
        .saturating_add(nanos);
    let Some((seconds, nanos)) =
        process::sleep_relative(duration / NANOS_PER_SECOND, duration % NANOS_PER_SECOND)
            .map_err(|_| Pending("espera relativa Darwin indisponível"))?
    else {
        return Ok(0);
    };
    if remainder != 0 {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(remainder as usize, data.len(), true)? {
            return Ok(-EFAULT);
        }
        data[..8].copy_from_slice(&seconds.to_le_bytes());
        data[8..].copy_from_slice(&nanos.to_le_bytes());
        // SAFETY: the copyout range was revalidated after sleeping, under SPACE.
        if !unsafe { copy::write(remainder as usize, &data) } {
            return Ok(-EFAULT);
        }
    }
    Ok(-EINTR)
}
