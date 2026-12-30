//! Conversão dos limites estáticos de transferência e armazenamento em bytes.
use crate::core::constants::units::{KIB, MIB};

pub(crate) const fn kibibytes(count: u64) -> u64 {
    count * KIB
}

pub(crate) const fn mebibytes(count: u64) -> u64 {
    count * MIB
}
