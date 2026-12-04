//! Primitivas do hospedeiro por capacidade.

pub mod macos;

// A seleção do backend de memória fica nesta fronteira.
pub(crate) use macos::memory;
