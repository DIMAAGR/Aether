//! Variantes A, B e C da AET-090 e medição isolada dos componentes da ponte.
//! Compiladas só com a feature `tls-variants`, fora do build de produção.
use super::encoding::{
    Code, LR, SP, ZR, blr, branch, cbz, ldp_post, ldr, ldr_literal, mov, movz, pop, push, stp_pre,
    str,
};
use super::strategy::{MRS, Site, Strategy};
use std::{
    io,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

std::arch::global_asm!(include_str!("variants.S"));
unsafe extern "C" {
    fn aether_tls_pthread_bridge();
    fn aether_bench_frame(iterations: u64);
    fn aether_bench_accessor(iterations: u64);
    fn aether_bench_thunk(iterations: u64);
    fn aether_guest_tp_descriptor() -> *const usize;
}

// Chave lida pela ponte da variante A em variants.S.
#[unsafe(no_mangle)]
static AETHER_TLS_KEY: AtomicU64 = AtomicU64::new(0);

// Uma chave por processo, nunca liberada: nenhuma thread acoplada fica com um
// slot de chave reaproveitada.
static KEY: OnceLock<Result<libc::pthread_key_t, i32>> = OnceLock::new();

fn key() -> io::Result<libc::pthread_key_t> {
    let key = KEY.get_or_init(|| {
        let mut key = 0;
        // SAFETY: cria uma chave sem destrutor; o valor de saída é inicializado
        // pela libpthread quando o retorno é zero.
        match unsafe { libc::pthread_key_create(&mut key, None) } {
            0 => Ok(key),
            error => Err(error),
        }
    });
    let key = (*key).map_err(io::Error::from_raw_os_error)?;
    AETHER_TLS_KEY.store(key, Ordering::Release);
    Ok(key)
}

/// Acoplamento das variantes pthread: o slot da thread aponta para a célula TLV.
pub(super) fn couple(cell: *mut usize) {
    if let Some(Ok(key)) = KEY.get() {
        // SAFETY: chave válida do processo; o valor é a célula desta thread.
        let status = unsafe { libc::pthread_setspecific(*key, cell.cast()) };
        assert_eq!(status, 0, "pthread_setspecific");
    }
}

// Corpo de `pthread_getspecific` observado no macOS 27.0: altera só x0 e x8,
// não toca NZCV nem a pilha. Não é contrato público.
const GETSPECIFIC: [u32; 3] = [
    0xd53bd068, // mrs x8, TPIDRRO_EL0
    0xf8607900, // ldr x0, [x8, x0, lsl #3]
    0xd65f03c0, // ret
];
const MRS_TPIDRRO: u32 = 0xd53bd060;
const AND_ALIGN8: u32 = 0x927df000; // and Xd, Xn, #-8

pub(crate) enum Plan {
    PthreadFull,
    PthreadVerified { key: u16, function: usize },
    DirectTsd { key: usize, offset: usize },
}

impl Plan {
    pub(super) fn resolve(strategy: Strategy) -> io::Result<Plan> {
        match strategy {
            Strategy::PthreadFull => key().map(|_| Plan::PthreadFull),
            Strategy::PthreadVerified => {
                let key = u16::try_from(key()?)
                    .map_err(|_| io::Error::other("chave pthread acima de MOVZ"))?;
                let function = libc::pthread_getspecific as *const () as usize;
                // SAFETY: lê 12 bytes de código mapeado da libsystem_pthread.
                let body = unsafe { std::slice::from_raw_parts(function as *const u32, 3) };
                if body != GETSPECIFIC {
                    return Err(io::Error::other(
                        "pthread_getspecific difere do corpo verificado",
                    ));
                }
                Ok(Plan::PthreadVerified { key, function })
            }
            Strategy::DirectTsd => {
                // SAFETY: descritor TLV da própria imagem. O acesso abaixo
                // instancia o bloco desta thread antes da leitura dos campos.
                let descriptor = unsafe { aether_guest_tp_descriptor() } as *const u32;
                let expected = super::cell() as usize;
                // SAFETY: campos `key` e `offset` do TLV_Thunkv2 do dyld.
                let (key, offset) = unsafe { (*descriptor.add(2), *descriptor.add(3)) };
                let (key, offset) = (key as usize, offset as usize);
                if key * 8 > 32760 || offset % 8 != 0 || offset > 32760 {
                    return Err(io::Error::other(
                        "chave ou deslocamento TLV fora do imediato",
                    ));
                }
                let base: usize;
                // SAFETY: leitura do registrador somente leitura da thread.
                unsafe { std::arch::asm!("mrs {}, TPIDRRO_EL0", out(reg) base) };
                // SAFETY: slot da chave TLV desta thread, já instanciado.
                let block = unsafe { *((base & !7) as *const usize).add(key) };
                if block + offset != expected {
                    return Err(io::Error::other("layout TSD diferente do observado"));
                }
                Ok(Plan::DirectTsd { key, offset })
            }
            Strategy::Bridge | Strategy::Tlv => unreachable!("estratégia de produção"),
        }
    }

    // O endereço da ponte de referência atende as threads sem acoplamento.
    pub(super) fn pool(&self) -> Vec<u8> {
        let bridge = super::aether_tls_slot_bridge as *const () as usize;
        match self {
            Plan::PthreadVerified { function, .. } => [*function, bridge]
                .into_iter()
                .flat_map(usize::to_le_bytes)
                .collect(),
            Plan::DirectTsd { .. } => bridge.to_le_bytes().to_vec(),
            Plan::PthreadFull => Vec::new(),
        }
    }

    pub(super) fn site(&self, op: u32, at: usize, resume: usize, pool: usize) -> io::Result<Site> {
        match self {
            Plan::PthreadFull => {
                let mut code = super::stub(op, at, resume)?;
                code[32..40].copy_from_slice(
                    &(aether_tls_pthread_bridge as *const () as usize).to_le_bytes(),
                );
                Ok(Site::Stub(code))
            }
            _ if op == MRS | ZR => Ok(Site::Rewrite(super::encoding::NOP)),
            Plan::PthreadVerified { key, .. } => {
                pthread_stub(op, at, resume, pool, *key).map(Site::Code)
            }
            Plan::DirectTsd { key, offset } => {
                tsd_stub(op, at, resume, pool, *key, *offset).map(Site::Code)
            }
        }
    }
}

fn pthread_slot(reg: u32) -> usize {
    match reg {
        0 => 0,
        LR => 8,
        _ => 16,
    }
}

// Variante B: o corpo conferido altera x0 e x8, e a chamada altera LR. Uma
// thread sem acoplamento tem o slot nulo e resolve a célula pela ponte de
// referência, que preserva tudo exceto x16 e LR.
fn pthread_stub(op: u32, at: usize, resume: usize, pool: usize, key: u16) -> io::Result<Code> {
    let reg = op & 31;
    let read = op & !31 == MRS;
    let mut w = Code::new();
    w.extend([stp_pre(0, LR, SP, -32), str(8, SP, 16)?, movz(0, key)]);
    w.push(ldr_literal(8, at + 4 * w.len(), pool)?);
    w.push(blr(8));
    let fallback = [
        str(16, SP, 24)?,
        ldr_literal(8, at + 4 * (w.len() + 2), pool + 8)?,
        blr(8),
        mov(0, 16),
        ldr(16, SP, 24)?,
    ];
    w.push(cbz(
        0,
        true,
        at + 4 * w.len(),
        at + 4 * (w.len() + 1 + fallback.len()),
    )?);
    w.extend(fallback);
    match (read, reg) {
        (true, 18) => w.push(ldr(18, 0, 0)?),
        (true, 0 | 8 | LR) => w.extend([ldr(0, 0, 0)?, str(0, SP, pthread_slot(reg))?]),
        (true, _) => w.push(ldr(reg, 0, 0)?),
        (false, 0 | 8 | LR) => w.extend([ldr(8, SP, pthread_slot(reg))?, str(8, 0, 0)?]),
        (false, _) => w.push(str(reg, 0, 0)?),
    }
    w.extend([ldr(8, SP, 16)?, ldp_post(0, LR, SP, 32)]);
    w.push(branch(at + 4 * w.len(), resume)?);
    Ok(w)
}

// Variante C: o destino serve de temporário, sem quadro nem chamada no caminho
// rápido, que repete o do dyld. Um slot nulo leva à ponte de referência.
fn tsd_stub(
    op: u32,
    at: usize,
    resume: usize,
    pool: usize,
    key: usize,
    offset: usize,
) -> io::Result<Code> {
    let reg = op & 31;
    let read = op & !31 == MRS;
    let t = if !read {
        if reg == 16 { 17 } else { 16 }
    } else {
        reg
    };
    let mut w = Code::new();
    if !read {
        w.push(push(t));
    }
    w.extend([
        MRS_TPIDRRO | t,
        AND_ALIGN8 | t << 5 | t,
        ldr(t, t, 8 * key)?,
    ]);
    let check = w.len();
    w.push(0); // cbz preenchido abaixo
    if read {
        w.push(ldr(reg, reg, offset)?);
    } else {
        w.extend([str(reg, t, offset)?, pop(t)]);
    }
    w.push(branch(at + 4 * w.len(), resume)?);
    w[check] = cbz(t, false, at + 4 * check, at + 4 * w.len())?;
    if !read {
        w.push(pop(t));
    }
    w.push(stp_pre(16, LR, SP, -16));
    w.push(ldr_literal(16, at + 4 * w.len(), pool)?);
    w.push(blr(16));
    match (read, reg) {
        (true, 16 | LR) => w.extend([ldr(16, 16, 0)?, str(16, SP, if reg == 16 { 0 } else { 8 })?]),
        (true, _) => w.push(ldr(reg, 16, 0)?),
        (false, 16 | LR) => {
            w.extend([ldr(LR, SP, if reg == 16 { 0 } else { 8 })?, str(LR, 16, 0)?])
        }
        (false, _) => w.push(str(reg, 16, 0)?),
    }
    w.push(ldp_post(16, LR, SP, 16));
    w.push(branch(at + 4 * w.len(), resume)?);
    Ok(w)
}

/// Parte da ponte de referência medida isoladamente.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    /// Salvar e restaurar o quadro de 688 bytes.
    Frame,
    /// Acessor AAPCS64 da célula, com quadro próprio e thunk TLV.
    Accessor,
    /// Só a chamada ao thunk TLV pelo descritor.
    Thunk,
}

/// Tempo de `iterations` repetições do componente numa sessão acoplada.
pub fn measure_component(component: Component, iterations: u64) -> Duration {
    assert!(iterations > 0);
    super::in_session(|| {
        let now = Instant::now();
        // SAFETY: rotinas próprias de variants.S, que preservam a ABI AAPCS64.
        unsafe {
            match component {
                Component::Frame => aether_bench_frame(iterations),
                Component::Accessor => aether_bench_accessor(iterations),
                Component::Thunk => aether_bench_thunk(iterations),
            }
        }
        now.elapsed()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_c_uses_only_the_destination() {
        let w = tsd_stub(MRS | 21, 0, 0x100, 0x200, 258, 16).unwrap();
        assert_eq!(w.len(), 12);
        assert_eq!(w[0], 0xd53bd075);
        assert_eq!(w[1], 0x927df2b5);
        assert_eq!(w[2], 0xf9440ab5);
    }

    #[test]
    fn verified_pthread_body_matches_this_host() {
        assert!(Plan::resolve(Strategy::PthreadVerified).is_ok());
    }
}
