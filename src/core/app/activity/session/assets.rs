//! The presenter and the hosted adapter authorize different launch modes.
//! Once authorized, both must compare the selected file with the same build.
use std::{fs, io, path::Path};
#[cfg(feature = "bundled-runtime")]
use std::{path::PathBuf, sync::OnceLock};

pub(in super::super) struct Asset {
    build: &'static str,
    expected: &'static [u8],
    #[cfg(feature = "bundled-runtime")]
    installed: Option<&'static str>,
    #[cfg(feature = "bundled-runtime")]
    path: OnceLock<PathBuf>,
}

// A literal is required by include_bytes!. Keep the expected image and
// its build path on one declaration so a key cannot verify another file.
macro_rules! asset {
    ($name:literal, installed = $installed:literal) => {
        Asset {
            build: concat!(env!("OUT_DIR"), "/", $name),
            expected: include_bytes!(concat!(env!("OUT_DIR"), "/", $name)),
            #[cfg(feature = "bundled-runtime")]
            installed: if $installed { Some($name) } else { None },
            #[cfg(feature = "bundled-runtime")]
            path: OnceLock::new(),
        }
    };
}

pub(in super::super) static WEB: Asset = asset!("aether-web.dylib", installed = true);
static WINDOW: Asset = asset!("aether-window", installed = true);
// Audit executables are build artifacts even in an instrumented bundle.
#[cfg(feature = "counter-audit")]
static COUNTER: Asset = asset!("counter-clicks", installed = false);
#[cfg(feature = "counter-audit")]
static SCRIPT: Asset = asset!("app-script", installed = false);

pub(in super::super) fn executable(counter: bool, script: bool) -> &'static Asset {
    #[cfg(feature = "counter-audit")]
    if counter {
        return &COUNTER;
    } else if script {
        return &SCRIPT;
    }
    #[cfg(not(feature = "counter-audit"))]
    let _ = (counter, script);
    &WINDOW
}

impl Asset {
    pub(in super::super) fn path(&'static self) -> &'static Path {
        #[cfg(feature = "bundled-runtime")]
        if let Some(name) = self.installed {
            return self
                .path
                .get_or_init(|| super::super::runtime_root().join("host").join(name));
        }
        Path::new(self.build)
    }

    // Cache only the path for this process generation. Recheck the file
    // on every launch so replacement is detected and repairs take effect.
    pub(in super::super) fn verified_path(&'static self) -> io::Result<&'static Path> {
        let path = self.path();
        if fs::read(path)? != self.expected {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(path)
    }
}
