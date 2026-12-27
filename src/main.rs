//! Ponto de entrada do executável Aether.

use std::process::ExitCode;

#[cfg(feature = "keystore")]
mod hosted;
mod interfaces;

#[cfg(feature = "alloc-profile")]
#[global_allocator]
static ALLOC: aether::alloc_profile::TrackingAlloc = aether::alloc_profile::TrackingAlloc;

fn main() -> ExitCode {
    #[cfg(feature = "alloc-profile")]
    aether::alloc_profile::init();
    #[cfg(feature = "rust-window")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|mode| mode == "__window")
    {
        return aether::run_window(std::env::args_os().skip(2));
    }
    #[cfg(feature = "keystore")]
    let entry = aether::activity::startup::entry();
    #[cfg(feature = "bundled-runtime")]
    let _ = aether::activity::runtime_root();
    #[cfg(feature = "keystore")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("__hosted")) {
        return hosted::run();
    }
    let code = interfaces::cli::run(
        #[cfg(feature = "keystore")]
        entry,
    );
    #[cfg(feature = "alloc-profile")]
    aether::alloc_profile::finish();
    code
}
