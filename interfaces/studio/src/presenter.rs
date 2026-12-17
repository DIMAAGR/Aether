//! Brings an application window forward. The window belongs to the host
//! presenter of the session. Closing it there is what ends the session.
use aether_admin::{host, sessions::Session};
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

/// The presenter, only while the recorded process is the same one.
pub fn window(session: &Session) -> Option<i32> {
    session
        .running()
        .find(|w| w.name == "preview" && host::alive(w.pid, w.start))
        .map(|w| w.pid)
}

pub fn show(session: &Session) -> bool {
    let Some(pid) = window(session) else {
        return false;
    };
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_some_and(|app| {
        app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows)
    })
}
