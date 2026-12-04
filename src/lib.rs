//! Aether: compatibilidade Android para desktop.
//!
//! Primeiro marco: carregar uma biblioteca ELF Android ARM64 de 16 KiB e
//! chamar uma função exportada em um processo filho no macOS ARM64.

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("o primeiro marco do Aether suporta apenas macOS ARM64");

pub mod execution;
pub mod platform;
pub mod runner;
pub mod supervisor;
