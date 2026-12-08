//! Session composition of an offscreen logical display.
use crate::subsystems::android::display::{DisplayConfiguration, PrivateDisplay};
use std::io;

/// Create the sole grant for a session. Only the compositor selects the
/// configuration and the endpoint to which this value will be moved.
pub fn private_display(configuration: DisplayConfiguration) -> io::Result<PrivateDisplay> {
    let mut identity = [0; 16];
    crate::platforms::process::entropy(&mut identity)?;
    let lifetime = crate::platforms::fd_events::pipe(true)?;
    Ok(PrivateDisplay::new(configuration, identity, lifetime))
}
