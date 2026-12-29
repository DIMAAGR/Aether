//! Logical Android display owned by the session compositor. No pixel storage,
//! host display ID or window handle is part of this capability.
mod geometry;
mod session;

mod compatibility;
pub(crate) mod display_manager;
mod fullscreen;
pub(crate) use fullscreen::{process_configuration, task_configuration};
mod input_dispatcher;
mod input_message;

/// Android ReservedInputDeviceId for injected events in the hosted session.
pub(super) const VIRTUAL_KEYBOARD_ID: i32 = -1;
mod scene;
mod scene_wire;
mod surface_flinger;
mod vsync;
mod window_authority;
mod window_focus;
pub(crate) mod window_manager;
pub(crate) mod window_parcels;
mod window_session;
pub(crate) use surface_flinger::serve;
pub(crate) use window_session::MAX_WINDOWS;

use std::{
    fs::File,
    io,
    os::fd::OwnedFd,
    os::unix::net::UnixStream,
    sync::{Arc, Mutex, Weak, atomic::AtomicUsize},
    thread::JoinHandle,
};

type DisplayLifetime = Mutex<DisplayState>;

struct DisplayState {
    writer: Option<OwnedFd>,
    // Only the directly supervised display owns the thread completions.
    vsync_workers: Option<VsyncCollection>,
}

struct VsyncCollection {
    workers: Vec<JoinHandle<()>>,
    failed: bool,
    outcome: Arc<Mutex<Option<io::Result<()>>>>,
}

// The composition keeps only the result, never a strong display reference.
#[cfg(any(feature = "keystore", test))]
pub(crate) struct VsyncReceipt(Arc<Mutex<Option<io::Result<()>>>>);

/// Immutable native orientation and logical density in Android units.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DisplayConfiguration {
    width: u32,
    height: u32,
    density_dpi: u32,
    refresh: vsync::Refresh,
    initial_task: Option<[i32; 2]>,
    desktop_scale: u32,
}

/// One startup handoff. Registration only signals when to try the
/// authorized Binder lookup. It conveys no object or access right.
pub(crate) struct WindowPublication {
    pub(crate) app: super::admission::AdmittedApp,
    // The broker must be running for installd to admit the worker.
    // The single sender belongs to that opening, never to a guest.
    pub(crate) plan: std::sync::mpsc::Receiver<Box<window_manager::HostedWindows>>,
    pub(crate) registered: std::sync::mpsc::SyncSender<()>,
}

#[cfg(all(target_os = "macos", feature = "keystore"))]
pub(crate) use crate::platforms::iosurface_hub::Slot as SharedSlot;

/// Without the host window nothing registers a picture in GPU memory.
#[cfg(not(all(target_os = "macos", feature = "keystore")))]
#[derive(Debug)]
pub(crate) enum SharedSlot {}

#[cfg(not(all(target_os = "macos", feature = "keystore")))]
impl SharedSlot {
    pub(crate) fn pixels(&self, _stride: i32) -> io::Result<Arc<File>> {
        match *self {}
    }
}

/// Unique, non-cloneable grant. Moving it into the authenticated endpoint
/// binds its lifetime to that channel, including an incomplete handshake.
pub struct PrivateDisplay {
    // Moved once into the compositor after broker authorization.
    pub(crate) windows: Option<Box<WindowPublication>>,
    pub(crate) preview: Option<(UnixStream, Option<UnixStream>)>,
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    pub(crate) iosurface: Option<Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
    identity: [u8; 16],
    configuration: DisplayConfiguration,
    disconnection: Arc<File>,
    // Closing the only writer on grant revocation wakes every duplicate reader.
    lifetime: Arc<DisplayLifetime>,
    vsync_connections: Arc<AtomicUsize>,
}

/// Host-only authority to withdraw one compositor-created display.
pub struct DisplayRevocation(Weak<DisplayLifetime>);

/// Read-only access to the display the host already owns. The service cannot
/// keep the grant alive, change its configuration or recreate a revoked display.
pub(crate) struct DisplayView {
    disconnection: Weak<File>,
    vsync_connections: Weak<AtomicUsize>,
    configuration: DisplayConfiguration,
    lifetime: Weak<DisplayLifetime>,
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    pub(crate) iosurface: Option<Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
}
