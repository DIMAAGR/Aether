//! Aether: compatibilidade Android para desktop.
//!
//! Primeiro marco: carregar uma biblioteca ELF Android ARM64 de 16 KiB e
//! chamar uma função exportada em um processo filho no macOS ARM64.

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
compile_error!("o primeiro marco do Aether suporta apenas macOS ARM64");

mod core;

/// Unidade binária compartilhada com a CLI.
pub mod units {
    pub use crate::core::constants::units::MIB;
}

/// Chaves de ambiente compartilhadas pelo executável e pelos processos do Core.
#[doc(hidden)]
pub mod launch_keys {
    pub use crate::core::constants::environment::{
        LAUNCHER_CONTROL, LAUNCHER_PACKAGE, TEST_ACTIVATION_TRACE, TEST_ARTIFACT_IO,
    };
}

mod platforms;
mod shared;
mod subsystems;

#[cfg(feature = "alloc-profile")]
pub use platforms::alloc_profile;
#[cfg(feature = "rust-window")]
#[doc(hidden)]
pub fn run_window(
    arguments: impl IntoIterator<Item = std::ffi::OsString>,
) -> std::process::ExitCode {
    platforms::run_window(arguments)
}
#[cfg(feature = "keystore")]
pub use core::app::activity;
#[cfg(feature = "keystore")]
pub use core::app::admission_check;
#[doc(hidden)]
pub use core::app::installed_app::{INSTALLED_LIBRARIES, INSTALLED_SPLITS, PUBLIC_LIBRARIES};
pub use core::app::{display, doctor, probe, supervisor};
pub use core::foundation::FailureClass;
#[cfg(feature = "keystore")]
#[doc(hidden)]
pub use shared::codecs::json::quoted as quoted_json;
/// Let the CLI append binary icon data to its existing JSON buffer. The
/// public facade keeps the digest module and its hashing API private.
#[cfg(feature = "keystore")]
#[doc(hidden)]
pub fn append_hex(output: &mut Vec<u8>, bytes: &[u8]) {
    shared::algorithms::digest::append_hex(output, bytes);
}
pub use subsystems::{android, environment};
/// Capacidades de execução e entradas públicas do processo convidado.
pub mod execution {
    pub use crate::subsystems::execution::{abi, runner, tls};

    /// Preparação, medição e execução do processo de prova.
    pub mod process {
        pub use crate::core::app::worker::{
            Artifact, bootstrap_worker, launch_worker, launch_worker_with_trace,
            measure_original_prefix, probe,
        };
        pub use crate::platforms::process::follow_parent;
        pub use crate::subsystems::execution::process::{
            BIONIC_BOOTSTRAP_INTERP, BIONIC_INTERP, PROBE_INTERP, art_file_relro,
            measure_thread_pointer,
        };
    }
}
pub use platforms::stages;
pub use subsystems::execution::runner;
pub use subsystems::linux;
