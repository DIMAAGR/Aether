//! Session composition of an offscreen logical display.
use crate::subsystems::android::display::{DisplayConfiguration, PrivateDisplay};
use std::io;

/// Display preference shared by the CLI, Settings and interactive sessions.
pub const ZOOM_LEVELS: [u32; 4] = [100, 125, 150, 200];
const ZOOM_FILE: &[u8] = b"display-zoom";
const GRAPHICS_FILE: &[u8] = b"graphics-engine";

pub use crate::core::contracts::graphics::GraphicsEngine;

fn preference_dir() -> io::Result<std::path::PathBuf> {
    Ok(std::env::home_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join("Library/Application Support/Aether"))
}

fn read_graphics_engine(dir: &std::fs::File) -> io::Result<GraphicsEngine> {
    match crate::platforms::private_files::read_object(dir, GRAPHICS_FILE, 16) {
        Ok((bytes, _)) => std::str::from_utf8(&bytes)
            .ok()
            .and_then(GraphicsEngine::parse)
            .ok_or_else(|| io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(GraphicsEngine::Legacy),
        Err(e) => Err(e),
    }
}

fn write_graphics_engine(dir: &std::fs::File, engine: GraphicsEngine) -> io::Result<()> {
    crate::platforms::private_files::publish(
        dir,
        GRAPHICS_FILE,
        engine.as_str().as_bytes(),
        true,
    )?;
    Ok(())
}

pub fn graphics_engine() -> io::Result<GraphicsEngine> {
    match std::fs::File::open(preference_dir()?) {
        Ok(dir) => read_graphics_engine(&dir),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(GraphicsEngine::Legacy),
        Err(e) => Err(e),
    }
}

pub fn set_graphics_engine(engine: GraphicsEngine) -> io::Result<()> {
    let path = preference_dir()?;
    std::fs::create_dir_all(&path)?;
    let dir = std::fs::File::open(path)?;
    write_graphics_engine(&dir, engine)
}

pub fn zoom() -> io::Result<u32> {
    let read = || {
        let dir = std::fs::File::open(preference_dir()?)?;
        crate::platforms::private_files::read_object(&dir, ZOOM_FILE, 8)
    };
    match read() {
        Ok((bytes, _)) => std::str::from_utf8(&bytes).ok()
            .and_then(|s| s.trim().parse().ok())
            .filter(|n| ZOOM_LEVELS.contains(n))
            .ok_or(io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(100),
        Err(e) => Err(e),
    }
}

pub fn set_zoom(percent: u32) -> io::Result<()> {
    if !ZOOM_LEVELS.contains(&percent) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let path = preference_dir()?;
    std::fs::create_dir_all(&path)?;
    let dir = std::fs::File::open(path)?;
    crate::platforms::private_files::publish(&dir, ZOOM_FILE, percent.to_string().as_bytes(), true)?;
    Ok(())
}

/// Native width, height and logical density of the hosted product.
/// Independent of the per-app compatibility scale and device density.
pub fn visual_configuration() -> io::Result<DisplayConfiguration> {
    parse_display(include_str!("display.profile"))
}

fn parse_display(profile: &str) -> io::Result<DisplayConfiguration> {
    let mut fields = profile.split_ascii_whitespace();
    let mut next = || {
        fields
            .next()
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse().ok())
            .ok_or(io::ErrorKind::InvalidData)
    };
    let display = DisplayConfiguration::new(next()?, next()?, next()?)?;
    if fields.next().is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(display)
}

/// Create the sole grant for a session. Only the compositor selects the
/// configuration and the endpoint to which this value will be moved.
pub fn private_display(configuration: DisplayConfiguration) -> io::Result<PrivateDisplay> {
    let mut identity = [0; 16];
    crate::platforms::process::entropy(&mut identity)?;
    let lifetime = crate::platforms::fd_events::pipe(true)?;
    Ok(PrivateDisplay::new(configuration, identity, lifetime))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn the_visual_product_uses_one_complete_logical_display() {
        assert_eq!(
            visual_configuration().unwrap(),
            DisplayConfiguration::new(1080, 2400, 420).unwrap()
        );
        assert_eq!(
            parse_display("1600 900 240").unwrap(),
            DisplayConfiguration::new(1600, 900, 240).unwrap()
        );
        for malformed in [
            "",
            "720 1280",
            "0 1280 320",
            "720 +1280 320",
            "720 1280 1281",
            "720 1280 320 1",
            "16385 900 160",
        ] {
            assert!(parse_display(malformed).is_err());
        }
    }

    #[test]
    fn preview_is_single_use_and_cannot_cross_a_display_generation() -> io::Result<()> {
        let configuration = DisplayConfiguration::new(1080, 2400, 420)?;
        let first = private_display(configuration)?;
        let token = first.descriptor()[..16].try_into().unwrap();
        let other = private_display(configuration)?;
        assert!(first.owns(&token));
        assert!(!other.owns(&token));
        let revoke = first.revocation();
        let (socket, _peer) = UnixStream::pair()?;
        let bound = first.with_preview(socket, None)?;
        assert!(bound.with_preview(UnixStream::pair()?.0, None).is_err());
        let renewed = private_display(configuration)?;
        revoke.revoke();
        assert!(other.active() && renewed.active() && !renewed.owns(&token));
        renewed.revocation().revoke();
        assert!(renewed.with_preview(UnixStream::pair()?.0, None).is_err());
        assert!(other.active());
        Ok(())
    }

    #[test]
    fn graphics_engine_preference_defaults_legacy_roundtrips_and_rejects_invalid() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("aether-gfx-pref-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir(&path)?;
        let dir = std::fs::File::open(&path)?;
        assert_eq!(read_graphics_engine(&dir)?, GraphicsEngine::Legacy);
        write_graphics_engine(&dir, GraphicsEngine::Zephyr)?;
        assert_eq!(read_graphics_engine(&dir)?, GraphicsEngine::Zephyr);
        write_graphics_engine(&dir, GraphicsEngine::Legacy)?;
        assert_eq!(read_graphics_engine(&dir)?, GraphicsEngine::Legacy);
        crate::platforms::private_files::publish(&dir, GRAPHICS_FILE, b"unknown", true)?;
        assert_eq!(
            read_graphics_engine(&dir).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        std::fs::remove_dir_all(&path)
    }
}
