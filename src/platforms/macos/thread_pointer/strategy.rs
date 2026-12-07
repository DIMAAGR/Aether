//! Gate In do QGK para o TLS convidado: a estratégia é resolvida uma vez e
//! gravada nos bytes dos stubs antes da publicação RX. O caminho quente não
//! consulta estado de seleção.
use super::encoding::{
    Code, LR, SP, ZR, blr, branch, ldp, ldp_post, ldr, ldr_literal, mrs_nzcv, msr_nzcv, stp,
    stp_pre, str,
};
use std::io;

pub(crate) const MRS: u32 = 0xd53bd040;
pub(crate) const MSR: u32 = 0xd51bd040;

unsafe extern "C" {
    fn aether_guest_tp_descriptor() -> *const usize;
}

/// Como cada `mrs`/`msr` de `TPIDR_EL0` alcança a célula da thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Referência da AET-014: stub de 40 bytes e ponte com quadro de 688 bytes
    /// que chama o acessor TLV com a convenção AAPCS64.
    Bridge,
    /// Chamada direta ao thunk TLV pela convenção Mach-O: o thunk preserva
    /// tudo exceto x0, x16, x17 e LR. O stub salva só esses registradores e NZCV.
    Tlv,
    /// Variante A: `pthread_getspecific` dentro do quadro completo da ponte.
    #[cfg(feature = "tls-variants")]
    PthreadFull,
    /// Variante B: `pthread_getspecific` com o corpo conferido na seleção.
    #[cfg(feature = "tls-variants")]
    PthreadVerified,
    /// Variante C: leitura direta do TSD Darwin. ABI privada, só experimento.
    #[cfg(feature = "tls-variants")]
    DirectTsd,
}

impl Strategy {
    /// Estratégia da carga do linker e da janela padrão.
    pub const PRODUCTION: Strategy = Strategy::Tlv;

    /// Estratégias compiladas neste build, na ordem dos relatórios.
    pub const ALL: &'static [Strategy] = &[
        Strategy::Bridge,
        Strategy::Tlv,
        #[cfg(feature = "tls-variants")]
        Strategy::PthreadFull,
        #[cfg(feature = "tls-variants")]
        Strategy::PthreadVerified,
        #[cfg(feature = "tls-variants")]
        Strategy::DirectTsd,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Strategy::Bridge => "ponte",
            Strategy::Tlv => "tlv",
            #[cfg(feature = "tls-variants")]
            Strategy::PthreadFull => "pthread-completa",
            #[cfg(feature = "tls-variants")]
            Strategy::PthreadVerified => "pthread-verificada",
            #[cfg(feature = "tls-variants")]
            Strategy::DirectTsd => "tsd-direto",
        }
    }

    pub fn from_name(name: &str) -> Option<Strategy> {
        Strategy::ALL.iter().copied().find(|s| s.name() == name)
    }
}

/// Literais e capacidades resolvidos no Gate In.
pub(super) enum Plan {
    Bridge,
    Tlv {
        descriptor: usize,
        thunk: usize,
    },
    #[cfg(feature = "tls-variants")]
    Variant(super::variants::Plan),
}

/// Efeito de um sítio na imagem adaptada.
pub(super) enum Site {
    /// A instrução é trocada por outra palavra, sem stub.
    Rewrite(u32),
    /// O sítio desvia para o stub, que volta à instrução seguinte.
    Stub(Vec<u8>),
    /// Como `Stub`, com as palavras emitidas sem alocação.
    Code(Code),
}

impl Plan {
    pub(super) fn resolve(strategy: Strategy) -> io::Result<Plan> {
        match strategy {
            Strategy::Bridge => Ok(Plan::Bridge),
            Strategy::Tlv => {
                // SAFETY: devolve o endereço do descritor TLV da própria imagem,
                // escrito pelo dyld antes de `main` e válido até o fim do processo.
                let descriptor = unsafe { aether_guest_tp_descriptor() };
                // SAFETY: o primeiro campo do descritor é o thunk, o mesmo que o
                // código gerado pelo clang lê com `ldr x8, [x0]` antes de `blr x8`.
                let thunk = unsafe { descriptor.read() };
                if thunk == 0 {
                    return Err(io::Error::other("thunk TLV não ligado pelo dyld"));
                }
                Ok(Plan::Tlv {
                    descriptor: descriptor as usize,
                    thunk,
                })
            }
            #[cfg(feature = "tls-variants")]
            _ => super::variants::Plan::resolve(strategy).map(Plan::Variant),
        }
    }

    /// Literais publicados no início da área de stubs, alinhados em 8 bytes.
    pub(super) fn pool(&self) -> Vec<u8> {
        match self {
            Plan::Bridge => Vec::new(),
            Plan::Tlv { descriptor, thunk } => [*descriptor, *thunk]
                .into_iter()
                .flat_map(usize::to_le_bytes)
                .collect(),
            #[cfg(feature = "tls-variants")]
            Plan::Variant(plan) => plan.pool(),
        }
    }

    /// Código do sítio `op` em `pc`, com o stub em `at` e o pool em `pool`.
    pub(super) fn site(&self, op: u32, pc: usize, at: usize, pool: usize) -> io::Result<Site> {
        let resume = pc + 4;
        match self {
            Plan::Bridge => super::stub(op, at, resume).map(Site::Stub),
            Plan::Tlv { .. } if op == MRS | ZR => Ok(Site::Rewrite(super::encoding::NOP)),
            Plan::Tlv { .. } => tlv_stub(op, at, resume, pool).map(Site::Code),
            #[cfg(feature = "tls-variants")]
            Plan::Variant(plan) => plan.site(op, at, resume, pool),
        }
    }
}

/// Posição de x0, LR, x16 e x17 no quadro salvo pelo stub.
pub(super) fn slot(reg: u32) -> usize {
    match reg {
        0 => 0,
        LR => 8,
        16 => 16,
        _ => 24,
    }
}

// Stub da convenção TLV. Só x0, x16, x17, LR e NZCV podem mudar na chamada ao
// thunk. O caminho lento do dyld nunca executa aqui: o acoplamento da sessão
// já instanciou o bloco TLV da imagem nesta thread.
fn tlv_stub(op: u32, at: usize, resume: usize, pool: usize) -> io::Result<Code> {
    let reg = op & 31;
    let read = op & !31 == MRS;
    let mut w = Code::new();
    let call = |w: &mut Code| -> io::Result<()> {
        let here = at + 4 * w.len();
        w.push(ldr_literal(0, here, pool)?);
        w.push(ldr_literal(16, here + 4, pool + 8)?);
        w.push(blr(16));
        Ok(())
    };
    // x18 fica fora dos temporários: o macOS pode zerá-lo numa troca de contexto.
    if read && !matches!(reg, 0 | 16 | 17 | 18 | LR) {
        // Caminho comum: o próprio destino guarda NZCV durante a chamada.
        w.extend([stp_pre(0, LR, SP, -32), stp(16, 17, SP, 16), mrs_nzcv(reg)]);
        call(&mut w)?;
        w.extend([
            msr_nzcv(reg),
            ldr(reg, 0, 0)?,
            ldp(16, 17, SP, 16),
            ldp_post(0, LR, SP, 32),
        ]);
    } else {
        w.extend([
            stp_pre(0, LR, SP, -48),
            stp(16, 17, SP, 16),
            mrs_nzcv(16),
            str(16, SP, 32)?,
        ]);
        call(&mut w)?;
        match (read, reg) {
            (true, 18) => w.push(ldr(18, 0, 0)?),
            // O valor lido substitui o salvo, e a restauração o entrega ao destino.
            (true, _) => w.extend([ldr(0, 0, 0)?, str(0, SP, slot(reg))?]),
            (false, 0 | 16 | 17 | LR) => w.extend([ldr(16, SP, slot(reg))?, str(16, 0, 0)?]),
            (false, _) => w.push(str(reg, 0, 0)?),
        }
        w.extend([
            ldr(16, SP, 32)?,
            msr_nzcv(16),
            ldp(16, 17, SP, 16),
            ldp_post(0, LR, SP, 48),
        ]);
    }
    w.push(branch(at + 4 * w.len(), resume)?);
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_read_uses_the_destination_and_a_32_byte_frame() {
        let w = tlv_stub(MRS | 21, 0x100, 0x2000, 0).unwrap();
        assert_eq!(w.len(), 11);
        assert_eq!(w[0], stp_pre(0, LR, SP, -32));
        assert_eq!(w[2], mrs_nzcv(21));
        assert_eq!(w[7], ldr(21, 0, 0).unwrap());
        assert_eq!(w[10], branch(0x100 + 40, 0x2000).unwrap());
    }

    #[test]
    fn special_registers_use_the_saved_slot() {
        for reg in [0, 16, 17, LR] {
            let read = tlv_stub(MRS | reg, 0x100, 0x2000, 0).unwrap();
            assert!(read.contains(&str(0, SP, slot(reg)).unwrap()));
            let write = tlv_stub(MSR | reg, 0x100, 0x2000, 0).unwrap();
            assert!(write.contains(&ldr(16, SP, slot(reg)).unwrap()));
        }
        let zero = tlv_stub(MSR | ZR, 0x100, 0x2000, 0).unwrap();
        assert!(zero.contains(&str(ZR, 0, 0).unwrap()));
    }

    #[test]
    fn production_code_never_reads_tpidrro() {
        // `mrs Xt, TPIDRRO_EL0` acessa o TSD privado do Darwin.
        for op in (0..32).flat_map(|r| [MRS | r, MSR | r]) {
            for plan in [Plan::Bridge, Plan::resolve(Strategy::Tlv).unwrap()] {
                let words: Vec<u32> = match plan.site(op, 0, 0x100, 0x40).unwrap() {
                    Site::Stub(bytes) => bytes
                        .chunks(4)
                        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                        .collect(),
                    Site::Code(code) => code.to_vec(),
                    Site::Rewrite(word) => vec![word],
                };
                assert!(words.iter().all(|w| w & !31 != 0xd53bd060));
            }
        }
    }
}
