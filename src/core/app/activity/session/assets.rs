//! The presenter and the hosted adapter authorize different launch modes.
//! Once authorized, both must compare the selected file with the same build.
use crate::core::constants::units::KIB;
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

#[cfg(feature = "counter-audit")]
pub(in super::super) fn counter_schedule(
    value: &str,
    target: u16,
    low: u16,
    high: u16,
) -> io::Result<String> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid Counter delay schedule",
        )
    };
    // The caller bounds the target, but the environment can supply a very
    // long tail. Reject excess fields without allocating a list for them.
    use std::fmt::Write;
    let mut fields = value.split(',');
    let mut result = String::with_capacity(usize::from(target) * 6);
    for index in 0..target {
        let delay = fields
            .next()
            .ok_or_else(invalid)?
            .parse::<u16>()
            .map_err(|_| invalid())?;
        if !(low..=high).contains(&delay) {
            return Err(invalid());
        }
        if index != 0 {
            result.push(',');
        }
        write!(&mut result, "{delay}").expect("writing to String");
    }
    if fields.next().is_some() {
        return Err(invalid());
    }
    Ok(result)
}

#[cfg(feature = "counter-audit")]
pub(in super::super) fn counter_load(command: &mut std::process::Command) -> io::Result<()> {
    let flag = |name: &str| std::env::var(name).as_deref() == Ok("1");
    let target = std::env::var("AETHER_COUNTER_TARGET")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|n| (2..=200).contains(n));
    let gap = std::env::var("AETHER_COUNTER_GAP_MS")
        .ok()
        .and_then(|value| {
            let (low, high) = value.split_once(',')?;
            let (low, high) = (low.parse::<u16>().ok()?, high.parse::<u16>().ok()?);
            (low <= high && high <= 2000).then_some((low, high))
        });
    let settle = flag("AETHER_COUNTER_SETTLE");
    if settle {
        command.env("AETHER_TEST_COUNTER_SETTLE", "1");
    }
    if flag("AETHER_COUNTER_PREPARE") {
        command.env("AETHER_TEST_PREPARE_HIDDEN", "1");
    }
    if flag("AETHER_COUNTER_DISPLAY_SYNC") {
        command.env("AETHER_TEST_DISPLAY_SYNC", "1");
    }
    if let Some(target) = target {
        command.env("AETHER_TEST_COUNTER_TARGET", target.to_string());
    }
    if let Some((low, high)) = gap {
        command.env("AETHER_TEST_COUNTER_GAP_MS", format!("{low},{high}"));
    }
    if let Some(schedule) = std::env::var_os("AETHER_COUNTER_DELAYS_MS") {
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid Counter delay schedule",
            )
        };
        let target = target.ok_or_else(invalid)?;
        let (low, high) = gap.ok_or_else(invalid)?;
        if settle {
            return Err(invalid());
        }
        let schedule = counter_schedule(schedule.to_str().ok_or_else(invalid)?, target, low, high)?;
        command.env("AETHER_TEST_COUNTER_DELAYS_MS", schedule);
    }
    Ok(())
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
        self.verify(path).map_err(|error| {
            let reason = match error.kind() {
                io::ErrorKind::NotFound => "ausente",
                io::ErrorKind::InvalidData => "incompatível",
                _ => return error,
            };
            let name = self.build.rsplit('/').next().unwrap_or_default();
            let repair = if path == Path::new(self.build) {
                "restaure o auxiliar da mesma build no OUT_DIR do Cargo"
            } else {
                "restaure o auxiliar da mesma build na instalação do Aether"
            };
            io::Error::new(
                error.kind(),
                format!("{name} {reason} para este build do Aether ({error}). {repair}"),
            )
        })?;
        Ok(path)
    }

    fn verify(&self, path: &Path) -> io::Result<()> {
        use std::{io::Read, os::unix::fs::OpenOptionsExt};
        // A replaced helper must not stall launch on a FIFO or determine
        // our allocation size. Compare exactly the embedded image plus EOF.
        let mut file = fs::File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() != self.expected.len() as u64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut buffer = [0; 16 * KIB as usize];
        for chunk in self.expected.chunks(buffer.len()) {
            let block = &mut buffer[..chunk.len()];
            if let Err(e) = file.read_exact(block) {
                return Err(if e.kind() == io::ErrorKind::UnexpectedEof {
                    io::ErrorKind::InvalidData.into()
                } else {
                    e
                });
            }
            if block != chunk {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        match file.read_exact(&mut buffer[..1]) {
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(()),
            Err(e) => Err(e),
            Ok(()) => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}
