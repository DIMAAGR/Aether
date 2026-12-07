//! ABI Linux da pilha alternativa AArch64 e sua reserva por thread.
use crate::platforms::{memory::copy, signals::AltStack};
use crate::subsystems::linux::errno::EFAULT;
use crate::subsystems::linux::{Pending, SPACE};
use std::{cell::RefCell, ops::Range};

const ONSTACK: i32 = 1;
const DISABLE: i32 = 2;
const MINIMUM: usize = 5120;
const SIZE: usize = 24;

struct Installed {
    host: AltStack,
    guest: Range<usize>,
}
thread_local! {
    static STACK_START: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static STACK_END: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };

    static ALT:RefCell<Option<Installed>> = const {RefCell::new(None)};
}

pub(in crate::subsystems::linux) fn sigaltstack(args: [u64; 6]) -> Result<i64, Pending> {
    let [new, old, ..] = args;
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    ALT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let mut encoded = [0u8; SIZE];
        let current =
            AltStack::current().map_err(|_| Pending("falha ao consultar sigaltstack Darwin"))?;
        let request = if new == 0 {
            None
        } else {
            if !space.accessible(new as usize, SIZE, false)?
                || !copy::read(new as usize, &mut encoded)
            {
                return Ok(-EFAULT);
            }
            let at = u64::from_le_bytes(encoded[0..8].try_into().unwrap()) as usize;
            let flags = i32::from_le_bytes(encoded[8..12].try_into().unwrap());
            let len = u64::from_le_bytes(encoded[16..24].try_into().unwrap()) as usize;
            if current.on_stack() {
                return Ok(-1);
            }
            let range = match flags {
                DISABLE => None,
                0 | ONSTACK => {
                    if len < MINIMUM {
                        return Ok(-12);
                    }
                    let Some(end) = at.checked_add(len) else {
                        return Ok(-EFAULT);
                    };
                    if !space.accessible(at, len, true)? {
                        return Err(Pending(
                            "pilha de sinal não pertence ao convidado ou não é gravável",
                        ));
                    }
                    Some(at..end)
                }
                i32::MIN => return Err(Pending("sigaltstack SS_AUTODISARM fora do perfil")),
                _ => return Ok(-22),
            };
            Some(range)
        };
        if old != 0 && !space.accessible(old as usize, SIZE, true)? {
            return Ok(-EFAULT);
        }
        let (address, len, flags) = slot.as_ref().map_or((0, 0, DISABLE), |s| {
            (s.guest.start, s.guest.len(), i32::from(current.on_stack()))
        });
        if let Some(range) = request {
            if let Some(range) = range {
                if space.stack_conflicts(&range, slot.as_ref().map(|s| &s.guest)) {
                    return Err(Pending("pilha de sinal sobreposta à de outra thread"));
                }
                // SAFETY: propriedade e proteção verificadas sob o lock.
                // A faixa será protegida contra remapeamento antes do desbloqueio.
                unsafe { AltStack::install(Some(range.clone())) }
                    .map_err(|_| Pending("Darwin recusou a pilha alternativa"))?;
                let host = match slot.take() {
                    Some(old) => {
                        space.unpin_stack(&old.guest);
                        old.host
                    }
                    None => current,
                };
                space.pin_stack(range.clone());
                STACK_START.set(range.start);
                STACK_END.set(range.end);
                *slot = Some(Installed { host, guest: range });
            } else {
                restore(&mut space, &mut slot);
            }
        }
        if old != 0 {
            encoded.fill(0);
            encoded[0..8].copy_from_slice(&(address as u64).to_le_bytes());
            encoded[8..12].copy_from_slice(&flags.to_le_bytes());
            encoded[16..24].copy_from_slice(&(len as u64).to_le_bytes());
            // SAFETY: saída autorizada numa faixa RW, sob posse da sessão.
            if !unsafe { copy::write(old as usize, &encoded) } {
                return Ok(-EFAULT);
            }
        }
        Ok(0)
    })
}

fn restore(
    space: &mut crate::subsystems::linux::memory::AddressSpace,
    active: &mut Option<Installed>,
) {
    if let Some(entry) = active.take() {
        // SAFETY: o registro foi capturado nesta thread, e a pilha anterior
        // continua sob o proprietário Darwin para toda a sessão convidada.
        if unsafe { entry.host.restore() }.is_err() {
            // Uma pilha ainda instalada nunca perde a autorização.
            std::process::abort();
        }
        space.unpin_stack(&entry.guest);
        STACK_START.set(0);
        STACK_END.set(0);
    }
}

pub(in crate::subsystems::linux) fn detach() {
    ALT.with(|slot| {
        if slot.borrow().is_some() {
            restore(
                &mut SPACE.lock().unwrap_or_else(|e| e.into_inner()),
                &mut slot.borrow_mut(),
            );
        }
    });
}

#[inline]
pub(super) fn current_range() -> Range<usize> {
    STACK_START.get()..STACK_END.get()
}
