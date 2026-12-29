use crate::platforms::{
    memory::copy,
    process,
    wait_address::{self, WaitError},
};
use crate::subsystems::linux::errno::EFAULT;
use crate::subsystems::linux::{AddressSpace, Pending, SPACE};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

static WAITERS: Mutex<VecDeque<(usize, Arc<Waiter>)>> = Mutex::new(VecDeque::new());

struct Waiter {
    ready: Mutex<bool>,
    signal: Condvar,
}

pub(super) fn wake(at: usize, count: usize) -> i64 {
    let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    wake_in(&mut queues, at, count)
}

fn wake_in(queues: &mut VecDeque<(usize, Arc<Waiter>)>, at: usize, count: usize) -> i64 {
    let mut notified = 0;
    queues.retain(|(key, waiter)| {
        if *key != at || notified >= count {
            return true;
        }
        *waiter.ready.lock().unwrap_or_else(|e| e.into_inner()) = true;
        waiter.signal.notify_one();
        notified += 1;
        false
    });
    notified as i64
}

fn requeue(from: usize, to: usize, count: i32, moves: i32) -> Result<i64, Pending> {
    if from % 4 != 0 || to % 4 != 0 || count < 0 || moves < 0 {
        return Ok(-22);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    for word in [from, to] {
        if !space.atomic_word(word, false)? && !space.private_file_word(word)? {
            return Ok(-EFAULT);
        }
    }
    let mut queue = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    // Empty phases still participate in the validation and lock order above.
    let woken = if count == 0 {
        0
    } else {
        wake_in(&mut queue, from, count as usize)
    };
    if moves == 0 {
        return Ok(woken);
    }
    // Os waiters já na fila de destino conservam a precedência.
    let mut moved = VecDeque::new();
    queue.retain(|(at, waiter)| {
        if *at == from && moved.len() < moves as usize {
            moved.push_back((to, Arc::clone(waiter)));
            false
        } else {
            true
        }
    });
    let count = woken + moved.len() as i64;
    queue.append(&mut moved);
    Ok(count)
}

fn wake_positive(at: usize, value: u64) -> Result<i64, Pending> {
    if at % 4 != 0 {
        return Ok(-22);
    }
    if value as i32 <= 0 {
        return Err(Pending("futex wake exige contagem positiva neste perfil"));
    }
    Ok(wake(at, value as u32 as usize))
}

pub(in crate::subsystems::linux) fn futex(args: [u64; 6]) -> Result<i64, Pending> {
    let [at, op, value, time, other, bitset] = args;
    if matches!(op, 3 | 131) {
        return requeue(at as usize, other as usize, value as i32, time as i32);
    }
    let at = at as usize;
    let abs = matches!(op, 9 | 137 | 265 | 393);
    if !matches!(op, 0 | 1 | 128 | 129) && !abs {
        return Err(Pending("operação futex fora do perfil"));
    }
    if abs && bitset as u32 != u32::MAX {
        return Err(Pending("futex bitset fora do perfil de espera integral"));
    }
    let waiting = abs || (op & 1) == 0;
    if op == 129 {
        // A private wake reads no guest memory: the address is only a key.
        // Its caller stored before this takes the queue that a wait holds
        // while it compares, so the space has nothing to add.
        return wake_positive(at, value);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let deadline = if waiting && time != 0 {
        let mut bytes = [0u8; 16];
        if !space.accessible(time as usize, 16, false)? || !copy::read(time as usize, &mut bytes) {
            return Ok(-EFAULT);
        }
        let secs = i64::from_le_bytes(bytes[..8].try_into().unwrap());
        let nanos = i64::from_le_bytes(bytes[8..].try_into().unwrap());
        if secs < 0 || !(0..1_000_000_000).contains(&nanos) {
            return Ok(-22);
        }
        let recorded = Duration::new(secs as u64, nanos as u32);
        let duration = if abs {
            let clock = if op & 256 == 0 {
                process::Clock::Monotonic
            } else {
                process::Clock::Realtime
            };
            let (now_secs, now_ns) = process::clock_time(clock)
                .map_err(|_| Pending("relógio para timeout futex indisponível"))?;
            recorded.saturating_sub(Duration::new(now_secs as u64, now_ns as u32))
        } else {
            recorded
        };
        Instant::now().checked_add(duration)
    } else {
        None
    };
    if at % 4 != 0 {
        return Ok(-22);
    }
    if matches!(op, 0 | 1) && space.shared_file_word(at) {
        if !space.accessible(at, 4, false)? {
            return Ok(-EFAULT);
        }
        if op == 1 {
            return Err(Pending(
                "futex wake compartilhado sem publicador por sessão",
            ));
        }
        let mut word = [0; 4];
        // Mach carrega a página sem dereferenciar um arquivo que pode ter sido truncado.
        if !copy::read(at, &mut word) {
            return Ok(-EFAULT);
        }
        if u32::from_le_bytes(word) != value as u32 {
            return Ok(-11);
        }
        let _pin = AddressSpace::pin_shared_wait(space, at);
        let remaining = deadline.map(|end| end.saturating_duration_since(Instant::now()));
        // SAFETY: a palavra alinhada e legível continua mapeada enquanto a pinagem existir.
        let result = unsafe { wait_address::wait_shared(at, value as u32, remaining) };
        return match result {
            Ok(()) => Ok(0),
            Err(WaitError::TimedOut) => Ok(-110),
            Err(WaitError::Interrupted) => Ok(-4),
            Err(WaitError::Fault) => Ok(-EFAULT),
            Err(WaitError::OutOfMemory) => Ok(-12),
            Err(WaitError::Unsupported) => {
                Err(Pending("espera futex compartilhada indisponível no host"))
            }
        };
    }
    if !waiting {
        // Only a wake that may be shared arrives here, with its word checked.
        if value as i32 > 0 && !space.accessible(at, 4, false)? {
            return Ok(-EFAULT);
        }
        return wake_positive(at, value);
    }
    let copied = !space.atomic_word(at, false)?;
    if copied && !space.private_file_word(at)? {
        return Ok(-EFAULT);
    }
    let waiter = Arc::new(Waiter {
        ready: Mutex::new(false),
        signal: Condvar::new(),
    });
    {
        let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        let word = if copied {
            // The file may have been truncated: Mach reads without a SIGBUS.
            // A waker stores before it takes the queue lock held here.
            let mut bytes = [0; 4];
            if !copy::read(at, &mut bytes) {
                return Ok(-EFAULT);
            }
            u32::from_le_bytes(bytes)
        } else {
            // SAFETY: palavra alinhada, legível e excluída de remapeamento pelo
            // lock. O protocolo do convidado acessa essa palavra atomicamente.
            unsafe { AtomicU32::from_ptr(at as *mut u32) }.load(Ordering::Acquire)
        };
        if word != value as u32 {
            return Ok(-11);
        }
        queues.push_back((at, Arc::clone(&waiter)));
    }
    drop(space);

    let mut ready = waiter.ready.lock().unwrap_or_else(|e| e.into_inner());
    while !*ready {
        if let Some(deadline) = deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            ready = waiter
                .signal
                .wait_timeout(ready, remaining)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        } else {
            ready = waiter.signal.wait(ready).unwrap_or_else(|e| e.into_inner());
        }
    }
    drop(ready);

    let mut queues = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    let timed_out = queues.iter().position(|(_, w)| Arc::ptr_eq(w, &waiter));
    if let Some(i) = timed_out {
        queues.remove(i);
        Ok(-110)
    } else {
        Ok(0)
    }
}
