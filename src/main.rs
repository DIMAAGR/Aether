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
    // The window consumes the untouched argument tail. For other modes
    // release that vector before startup and keep only the dispatch decision.
    #[cfg(feature = "rust-window")]
    let _hosted = {
        let mut args = std::env::args_os();
        let mode = args.nth(1);
        if mode.as_deref() == Some(std::ffi::OsStr::new("__window")) {
            return aether::run_window(args);
        }
        cfg!(feature = "keystore") && mode.is_some_and(|arg| arg == "__hosted")
    };
    #[cfg(feature = "keystore")]
    let entry = aether::activity::startup::entry();
    #[cfg(feature = "bundled-runtime")]
    let _ = aether::activity::runtime_root();
    #[cfg(all(feature = "keystore", not(feature = "rust-window")))]
    let _hosted = std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "__hosted");
    #[cfg(feature = "keystore")]
    if _hosted {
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
