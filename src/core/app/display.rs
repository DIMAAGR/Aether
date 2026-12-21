//! Session composition of an offscreen logical display.
use crate::subsystems::android::display::{DisplayConfiguration, PrivateDisplay};
use std::io;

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
}
