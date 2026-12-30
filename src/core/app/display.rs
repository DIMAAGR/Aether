//! Session composition of an offscreen logical display.
use crate::core::services::configuration::{self, PreferenceError};
use crate::subsystems::android::display::{DisplayConfiguration, PrivateDisplay};
use std::io;

/// Display preference shared by the CLI, Settings and interactive sessions.
pub const ZOOM_LEVELS: [u32; 4] = [100, 125, 150, 200];
const ZOOM_FILE: &[u8] = b"display-zoom";
const GRAPHICS_FILE: &[u8] = b"graphics-engine";

const SHAPE_FILE: &[u8] = b"window-shape";

pub use crate::core::contracts::graphics::GraphicsEngine;

/// The shape of the first window of an app that accepts both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowShape {
    #[default]
    Wide,
    Tall,
}

impl WindowShape {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wide => "16:9",
            Self::Tall => "9:16",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        [Self::Wide, Self::Tall]
            .into_iter()
            .find(|shape| shape.as_str() == raw)
    }
}

// Keep the existing CLI diagnostic while retaining the typed cause for
// callers that distinguish malformed UTF-8 from an unsupported value.
impl std::fmt::Display for PreferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&io::ErrorKind::InvalidData, f)
    }
}

impl std::error::Error for PreferenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Encoding(error) => Some(error),
            _ => None,
        }
    }
}

fn read_preference<T>(
    dir: &std::fs::File,
    file: &[u8],
    limit: usize,
    fallback: T,
    parse: impl FnOnce(&str) -> Option<T>,
) -> io::Result<T> {
    let input = match crate::platforms::private_files::read_object(dir, file, limit) {
        Ok((bytes, _)) => Some(bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    configuration::preference(input.as_deref(), limit, fallback, parse)
        .map_err(|cause| io::Error::new(io::ErrorKind::InvalidData, cause))
}

fn read_window_shape(dir: &std::fs::File) -> io::Result<WindowShape> {
    read_preference(dir, SHAPE_FILE, 8, WindowShape::default(), WindowShape::parse)
}

pub fn window_shape() -> io::Result<WindowShape> {
    match std::fs::File::open(preference_dir()?) {
        Ok(dir) => read_window_shape(&dir),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(WindowShape::default()),
        Err(e) => Err(e),
    }
}

pub fn set_window_shape(shape: WindowShape) -> io::Result<()> {
    let dir = writable_preferences()?;
    crate::platforms::private_files::publish(&dir, SHAPE_FILE, shape.as_str().as_bytes(), true)?;
    Ok(())
}

/// The title bar of a window.
const TITLE: u32 = 28;

/// The size in points of the first window of a session. `kept` is what the
/// user left in this app, and counts while it fits in the main screen. An app
/// that only takes one orientation opens in it, as
/// `TaskLaunchParamsModifier.resolveOrientation` does in r1.
#[cfg(feature = "keystore")]
pub(crate) fn opening(
    shape: WindowShape,
    orientation: i32,
    kept: Option<[u32; 2]>,
    screen: Option<[u32; 2]>,
) -> [u32; 2] {
    let [width, height] = screen.unwrap_or([1280, 800]);
    let height = height.saturating_sub(TITLE);
    if let Some(kept) = kept.filter(|[w, h]| *w <= width && *h <= height) {
        return kept;
    }
    // CoreGraphics extents can span the full u32 range. Scale before
    // narrowing so the window bounds, not arithmetic overflow, cap the size.
    let (width, height) = (u64::from(width), u64::from(height));
    // ActivityInfo: portrait, sensorPortrait, reversePortrait, userPortrait
    // and the same four of landscape.
    let shape = match orientation {
        1 | 7 | 9 | 12 => WindowShape::Tall,
        0 | 6 | 8 | 11 => WindowShape::Wide,
        _ => shape,
    };
    // A document window of the Mac leaves the desktop in sight around it.
    match shape {
        WindowShape::Wide => {
            let w = (width * 2 / 3).min(height * 3 / 4 * 16 / 9).clamp(432, 1280) as u32;
            [w, w * 9 / 16]
        }
        WindowShape::Tall => {
            let h = (height * 3 / 4).min(width * 16 / 9).clamp(432, 800) as u32;
            [h * 9 / 16, h]
        }
    }
}

fn preference_dir() -> io::Result<std::path::PathBuf> {
    Ok(std::env::home_dir()
        .ok_or(io::ErrorKind::NotFound)?
        .join(crate::core::constants::paths::APPLICATION_SUPPORT))
}

/// Only a write creates the directory. Reading an absent one has a default.
fn writable_preferences() -> io::Result<std::fs::File> {
    let path = preference_dir()?;
    std::fs::create_dir_all(&path)?;
    std::fs::File::open(path)
}

fn read_graphics_engine(dir: &std::fs::File) -> io::Result<GraphicsEngine> {
    read_preference(
        dir,
        GRAPHICS_FILE,
        16,
        GraphicsEngine::Legacy,
        GraphicsEngine::parse,
    )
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
    let dir = writable_preferences()?;
    write_graphics_engine(&dir, engine)
}

pub fn zoom() -> io::Result<u32> {
    let dir = match preference_dir().and_then(std::fs::File::open) {
        Ok(dir) => dir,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(100),
        Err(e) => return Err(e),
    };
    read_preference(&dir, ZOOM_FILE, 8, 100, |raw| {
        raw.trim().parse().ok().filter(|n| ZOOM_LEVELS.contains(n))
    })
}

pub fn set_zoom(percent: u32) -> io::Result<()> {
    if !ZOOM_LEVELS.contains(&percent) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let dir = writable_preferences()?;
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

    #[cfg(feature = "keystore")]
    #[test]
    fn a_window_opens_in_its_shape_or_as_the_user_left_it() {
        use WindowShape::{Tall, Wide};
        let mac = Some([1470, 956]);
        assert_eq!(opening(Wide, -1, None, mac), [980, 551]);
        assert_eq!(opening(Tall, -1, None, mac), [391, 696]);
        assert_eq!(opening(Wide, -1, None, Some([3840, 2160])), [1280, 720]);
        for portrait in [1, 7, 9, 12] {
            assert_eq!(opening(Wide, portrait, None, mac), [391, 696]);
        }
        for landscape in [0, 6, 8, 11] {
            assert_eq!(opening(Tall, landscape, None, mac), [980, 551]);
        }
        assert_eq!(opening(Wide, 1, Some([700, 500]), mac), [700, 500]);
        // The monitor where it was that large has left.
        assert_eq!(opening(Wide, -1, Some([1900, 900]), mac), [980, 551]);
        assert_eq!(opening(Wide, -1, Some([900, 940]), mac), [980, 551]);
        for screen in [None, mac, Some([640, 480]), Some([1080, 1920])] {
            for shape in [Wide, Tall] {
                let [w, h] = opening(shape, -1, None, screen);
                let [width, height] = screen.unwrap_or([1280, 800]);
                assert!((240..=width).contains(&w) && (240..=height - TITLE).contains(&h));
            }
        }
    }

    #[test]
    fn the_window_shape_is_one_of_two() {
        assert_eq!(WindowShape::default(), WindowShape::Wide);
        for shape in [WindowShape::Wide, WindowShape::Tall] {
            assert_eq!(WindowShape::parse(shape.as_str()), Some(shape));
        }
        for bad in ["", "16x9", "16:9 ", "4:3"] {
            assert_eq!(WindowShape::parse(bad), None);
        }
    }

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
