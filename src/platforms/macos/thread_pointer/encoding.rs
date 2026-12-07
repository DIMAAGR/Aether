//! Codificação das instruções A64 emitidas pelos stubs de TLS.
//! Cada função devolve a palavra conferida contra o montador do Xcode nos testes.
use std::{
    io,
    ops::{Deref, DerefMut},
};

/// Palavras de um stub, sem alocação. Nenhum stub passa de 24 instruções.
pub(super) struct Code {
    words: [u32; 24],
    len: usize,
}

impl Code {
    pub(super) fn new() -> Code {
        Code {
            words: [0; 24],
            len: 0,
        }
    }

    pub(super) fn push(&mut self, word: u32) {
        self.words[self.len] = word;
        self.len += 1;
    }

    pub(super) fn extend(&mut self, words: impl IntoIterator<Item = u32>) {
        words.into_iter().for_each(|w| self.push(w));
    }

    pub(super) fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.iter().flat_map(|w| w.to_le_bytes())
    }
}

impl Deref for Code {
    type Target = [u32];
    fn deref(&self) -> &[u32] {
        &self.words[..self.len]
    }
}

impl DerefMut for Code {
    fn deref_mut(&mut self) -> &mut [u32] {
        &mut self.words[..self.len]
    }
}

pub(super) const NOP: u32 = 0xd503201f;
/// Número 31: `sp` nos endereçamentos e `xzr` nos operandos de dados.
pub(super) const SP: u32 = 31;
pub(super) const ZR: u32 = 31;
pub(super) const LR: u32 = 30;

pub(super) fn branch(from: usize, to: usize) -> io::Result<u32> {
    let delta = (to as i128) - (from as i128);
    if delta % 4 != 0 || !(-(1 << 27)..(1 << 27)).contains(&delta) {
        return Err(io::Error::other("destino de B fora do alcance"));
    }
    Ok(0x14000000 | (delta as u32 >> 2 & 0x03ff_ffff))
}

/// `ldr Xt, literal`: alcance de ±1 MiB e alvo alinhado em 4 bytes.
pub(super) fn ldr_literal(t: u32, from: usize, to: usize) -> io::Result<u32> {
    let delta = (to as i128) - (from as i128);
    if delta % 4 != 0 || !(-(1 << 20)..(1 << 20)).contains(&delta) {
        return Err(io::Error::other("literal fora do alcance"));
    }
    Ok(0x58000000 | ((delta as u32 >> 2) & 0x7ffff) << 5 | t)
}

fn pair(base: u32, t: u32, t2: u32, n: u32, offset: i32) -> u32 {
    debug_assert!(offset % 8 == 0 && (-512..512).contains(&offset));
    base | ((offset / 8) as u32 & 0x7f) << 15 | t2 << 10 | n << 5 | t
}

/// `stp Xt, Xt2, [Xn, #offset]!`
pub(super) fn stp_pre(t: u32, t2: u32, n: u32, offset: i32) -> u32 {
    pair(0xa9800000, t, t2, n, offset)
}

/// `stp Xt, Xt2, [Xn, #offset]`
pub(super) fn stp(t: u32, t2: u32, n: u32, offset: i32) -> u32 {
    pair(0xa9000000, t, t2, n, offset)
}

/// `ldp Xt, Xt2, [Xn, #offset]`
pub(super) fn ldp(t: u32, t2: u32, n: u32, offset: i32) -> u32 {
    pair(0xa9400000, t, t2, n, offset)
}

/// `ldp Xt, Xt2, [Xn], #offset`
pub(super) fn ldp_post(t: u32, t2: u32, n: u32, offset: i32) -> u32 {
    pair(0xa8c00000, t, t2, n, offset)
}

fn unsigned(base: u32, t: u32, n: u32, offset: usize) -> io::Result<u32> {
    if offset % 8 != 0 || offset / 8 > 0xfff {
        return Err(io::Error::other("deslocamento fora do imediato de LDR/STR"));
    }
    Ok(base | (offset as u32 / 8) << 10 | n << 5 | t)
}

/// `ldr Xt, [Xn, #offset]`, com `offset` múltiplo de 8 até 32760.
pub(super) fn ldr(t: u32, n: u32, offset: usize) -> io::Result<u32> {
    unsigned(0xf9400000, t, n, offset)
}

/// `str Xt, [Xn, #offset]`, com `offset` múltiplo de 8 até 32760.
pub(super) fn str(t: u32, n: u32, offset: usize) -> io::Result<u32> {
    unsigned(0xf9000000, t, n, offset)
}

#[cfg(any(test, feature = "tls-variants"))]
/// `str Xt, [sp, #-16]!`
pub(super) fn push(t: u32) -> u32 {
    0xf81f0fe0 | t
}

#[cfg(any(test, feature = "tls-variants"))]
/// `ldr Xt, [sp], #16`
pub(super) fn pop(t: u32) -> u32 {
    0xf84107e0 | t
}

pub(super) fn blr(n: u32) -> u32 {
    0xd63f0000 | n << 5
}

pub(super) fn mrs_nzcv(t: u32) -> u32 {
    0xd53b4200 | t
}

pub(super) fn msr_nzcv(t: u32) -> u32 {
    0xd51b4200 | t
}

#[cfg(any(test, feature = "tls-variants"))]
/// `movz Xd, #imm16`
pub(super) fn movz(d: u32, imm: u16) -> u32 {
    0xd2800000 | (imm as u32) << 5 | d
}

/// `cbz Xt, alvo` (`nonzero` = `cbnz`): alcance de ±1 MiB.
#[cfg(any(test, feature = "tls-variants"))]
pub(super) fn cbz(t: u32, nonzero: bool, from: usize, to: usize) -> io::Result<u32> {
    let base = if nonzero { 0xb5000000 } else { 0xb4000000 };
    Ok(base | (ldr_literal(t, from, to)? & 0x00ff_ffff))
}

/// `mov Xd, Xm`
#[cfg(any(test, feature = "tls-variants"))]
pub(super) fn mov(d: u32, m: u32) -> u32 {
    0xaa0003e0 | m << 16 | d
}

#[cfg(test)]
mod tests {
    use super::*;

    // Palavras produzidas por `xcrun clang -c -arch arm64` (Xcode CLT, macOS 27.0).
    #[test]
    fn matches_the_assembler() {
        assert_eq!(stp_pre(0, LR, SP, -32), 0xa9be7be0);
        assert_eq!(stp(16, 17, SP, 16), 0xa90147f0);
        assert_eq!(ldp(16, 17, SP, 16), 0xa94147f0);
        assert_eq!(ldp_post(0, LR, SP, 32), 0xa8c27be0);
        assert_eq!(mrs_nzcv(21), 0xd53b4215);
        assert_eq!(msr_nzcv(21), 0xd51b4215);
        assert_eq!(blr(16), 0xd63f0200);
        assert_eq!(ldr(21, 0, 0).unwrap(), 0xf9400015);
        assert_eq!(str(21, 0, 0).unwrap(), 0xf9000015);
        assert_eq!(str(ZR, 0, 0).unwrap(), 0xf900001f);
        assert_eq!(ldr(16, SP, 32).unwrap(), 0xf94013f0);
        assert_eq!(str(16, SP, 32).unwrap(), 0xf90013f0);
        assert_eq!(ldr(21, 21, 2064).unwrap(), 0xf9440ab5);
        assert_eq!(movz(0, 258), 0xd2802040);
        assert_eq!(str(8, SP, 16).unwrap(), 0xf9000be8);
        assert_eq!(ldr(8, SP, 16).unwrap(), 0xf9400be8);
        assert_eq!(push(16), 0xf81f0ff0);
        assert_eq!(pop(16), 0xf84107f0);
        assert_eq!(ldr_literal(16, 4, 36).unwrap(), 0x58000110);
        assert_eq!(ldr_literal(0, 100, 0).unwrap(), 0x58fffce0);
        assert_eq!(cbz(21, false, 0, 12).unwrap(), 0xb4000075);
        assert_eq!(cbz(0, true, 0, 24).unwrap(), 0xb50000c0);
        assert_eq!(mov(0, 16), 0xaa1003e0);
    }

    #[test]
    fn rejects_unencodable_operands() {
        assert!(ldr(0, 0, 4).is_err());
        assert!(ldr(0, 0, 32768).is_err());
        assert!(ldr_literal(0, 0, 1 << 20).is_err());
        assert!(ldr_literal(0, 0, 2).is_err());
        assert!(branch(0, 1 << 27).is_err());
    }
}
