//! Ponto de entrada do executável Aether.

use std::process::ExitCode;

#[cfg(feature = "keystore")]
mod hosted;
mod interfaces;

fn main() -> ExitCode {
    #[cfg(feature = "keystore")]
    let entry = aether::activity::startup::entry();
    #[cfg(feature = "bundled-runtime")]
    let _ = aether::activity::runtime_root();
    #[cfg(feature = "keystore")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("__hosted")) {
        return hosted::run();
    }
    interfaces::cli::run(
        #[cfg(feature = "keystore")]
        entry,
    )
}
