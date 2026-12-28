//! The size in points in which the user left the window of an installed app,
//! as `LaunchParamsPersister` keeps the bounds in r1. It lives in the `.aet`
//! of the app, so an update keeps it and a removal takes it.
use super::container;
use crate::{
    android::admission::AdmittedApp,
    platforms::private_files,
};
use std::{fs::File, io};

const RECORD: &[u8] = b"window-v1";
const SIDES: std::ops::RangeInclusive<u32> = 240..=4096;

fn parse(bytes: &[u8]) -> Option<[u32; 2]> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (width, height) = text.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    (encode(size) == text && size.iter().all(|side| SIDES.contains(side))).then_some(size)
}

fn encode([width, height]: [u32; 2]) -> String {
    format!("{width}x{height}")
}

pub(super) fn load(container: &File) -> io::Result<Option<[u32; 2]>> {
    match private_files::read_object(container, RECORD, 16) {
        Ok((bytes, _)) => parse(&bytes).map(Some).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "tamanho de janela ilegível")
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What an opening starts from. A damaged record only costs the size.
pub(in crate::core::app::activity) fn kept(app: AdmittedApp) -> Option<[u32; 2]> {
    container::checked_directory(app)
        .and_then(|container| load(&container))
        .unwrap_or_else(|error| {
            eprintln!("{} · {error}, abre no inicial", app.package());
            None
        })
}

/// Eight bytes that the window writes over: both sides, little endian. Zeros
/// say that the user never changed the size.
pub(in crate::core::app::activity) fn keep(app: AdmittedApp, bytes: [u8; 8]) -> io::Result<()> {
    let [a, b, c, d, e, f, g, h] = bytes;
    let size = [[a, b, c, d], [e, f, g, h]].map(u32::from_le_bytes);
    if size == [0, 0] {
        return Ok(());
    }
    if !size.iter().all(|side| SIDES.contains(side)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let container = container::checked_directory(app)?;
    private_files::publish(&container, RECORD, encode(size).as_bytes(), true).map(drop)
}

/// The size of the window of an installed app, or `None` for the initial one.
pub fn window_size(package: &str) -> io::Result<Option<[u32; 2]>> {
    load(&container::located(package)?)
}

/// The next opening goes back to the initial size.
pub fn reset_window_size(package: &str) -> io::Result<()> {
    match private_files::remove(&container::located(package)?, RECORD) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_size_that_a_window_takes_is_read() {
        assert_eq!(parse(b"980x551"), Some([980, 551]));
        for bad in [
            &b""[..], b"980", b"980x", b"980x551\n", b"0980x551", b"+980x551", b"100x551",
            b"980x9000", b"980x551x2", b"\xff",
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }
}
