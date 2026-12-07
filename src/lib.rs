//! Aether: compatibilidade Android para desktop.
//!
//! Primeiro marco: carregar uma biblioteca ELF Android ARM64 de 16 KiB e
//! chamar uma função exportada em um processo filho no macOS ARM64.

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("o primeiro marco do Aether suporta apenas macOS ARM64");

mod core;
mod platforms;
mod shared;
mod subsystems;

pub use core::app::{doctor, probe, supervisor};
pub use core::foundation::FailureClass;
pub use subsystems::android;
pub use subsystems::execution;
pub use subsystems::execution::runner;
pub use subsystems::linux;
