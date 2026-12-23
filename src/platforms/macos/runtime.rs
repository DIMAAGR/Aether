//! Installed binaries never consult the build tree, current directory or HOME
//! for executable code. Resolve once before workers enter confinement.
use std::path::Path;

#[cfg(not(feature = "bundled-runtime"))]
pub fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[cfg(feature = "bundled-runtime")]
pub fn root() -> &'static Path {
    use std::{path::PathBuf, sync::OnceLock};
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        // A link in the PATH is not the bundle.
        let exe = std::env::current_exe()
            .and_then(|exe| exe.canonicalize())
            .expect("cannot locate Aether CLI");
        exe.parent()
            .and_then(Path::parent)
            .expect("invalid Aether bundle")
            .join("Resources/Runtime")
    })
}
