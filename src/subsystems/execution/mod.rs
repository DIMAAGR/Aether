//! Leitura de ELF, carregamento e chamada de código convidado.

pub mod abi;
pub(crate) mod elf;
pub(crate) mod loader;
pub mod process;
pub mod runner;
pub mod tls;
