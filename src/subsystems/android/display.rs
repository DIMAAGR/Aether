//! Logical Android display owned by the session compositor. No pixel storage,
//! host display ID or window handle is part of this capability.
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

#[cfg(any(feature = "keystore", test))]
impl VsyncReceipt {
    pub(crate) fn finish(self) -> io::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
            .ok_or_else(|| io::Error::other("vsync collection not completed"))?
    }
}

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

impl DisplayConfiguration {
    /// `opens` is the first size of the window, in points of the Mac.
    pub(crate) fn desktop(
        points: Option<[u32; 2]>,
        zoom: u32,
        opens: [u32; 2],
    ) -> io::Result<Self> {
        // Choose once, never during a drag. Keep dp per point unchanged
        // when a full Retina drawable would exceed one GL transfer.
        let points = points.unwrap_or([1920, 1280]);
        let scale = if points.iter().all(|&axis| axis <= 2048) {
            2
        } else {
            1
        };
        let [width, height] = points.map(|p| p.min(4096) * scale);
        if width < 240 || height < 240 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Reserve coordinates, not buffers. Displays may be attached after
        // launch. Each frame still needs the compositor's exact size grant.
        let mut display = Self::new(4096, 4096, 120 * scale * zoom / 100)?;
        display.desktop_scale = scale;
        let [w, h] = opens.map(|side| side.clamp(240, 4096) * scale);
        display.initial_task = Some([w.min(width) as i32, h.min(height) as i32]);
        Ok(display)
    }

    pub(crate) fn desktop_extent(self) -> Option<[u32; 3]> {
        self.initial_task
            .map(|_| [self.width, self.height, self.desktop_scale])
    }

    /// The size the window opens with, in points.
    pub(crate) fn opening(self) -> Option<[u32; 2]> {
        let size = self.initial_task?;
        Some(size.map(|side| side.unsigned_abs() / self.desktop_scale))
    }

    pub(super) fn density_dpi(self) -> u32 {
        self.density_dpi
    }
    pub fn new(width: u32, height: u32, density_dpi: u32) -> io::Result<Self> {
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || !(1..=1280).contains(&density_dpi)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            width,
            height,
            density_dpi,
            refresh: vsync::Refresh::DEFAULT,
            initial_task: None,
            desktop_scale: 0,
        })
    }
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

impl PrivateDisplay {
    pub(crate) fn new(
        configuration: DisplayConfiguration,
        identity: [u8; 16],
        [reader, writer]: [OwnedFd; 2],
    ) -> Self {
        Self {
            identity,
            configuration,
            preview: None,
            #[cfg(all(target_os = "macos", feature = "keystore"))]
            iosurface: None,
            windows: None,
            disconnection: Arc::new(reader.into()),
            lifetime: Arc::new(Mutex::new(DisplayState {
                writer: Some(writer),
                vsync_workers: None,
            })),
            vsync_connections: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The direct supervisor requires the display's workers to be joined
    /// when the owner leaves its Binder endpoint. Select before publication.
    #[cfg(any(feature = "keystore", test))]
    pub(crate) fn collect_vsync_on_drop(&mut self) -> io::Result<VsyncReceipt> {
        let mut state = self
            .lifetime
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if state.writer.is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        if state.vsync_workers.is_some()
            || self
                .vsync_connections
                .load(std::sync::atomic::Ordering::Relaxed)
                != 0
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let outcome = Arc::new(Mutex::new(None));
        state.vsync_workers = Some(VsyncCollection {
            workers: Vec::new(),
            failed: false,
            outcome: Arc::clone(&outcome),
        });
        Ok(VsyncReceipt(outcome))
    }

    /// Bind a host-only presentation endpoint before handing off this display.
    /// No endpoint is installed on ordinary launches.
    pub fn with_preview(
        mut self,
        endpoint: std::os::unix::net::UnixStream,
        input: Option<UnixStream>,
    ) -> std::io::Result<Self> {
        if self.preview.is_some() || !self.active() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        endpoint.set_nonblocking(true)?;
        if let Some(socket) = &input {
            socket.set_nonblocking(true)?;
        }
        self.preview = Some((endpoint, input));
        Ok(self)
    }

    #[cfg(all(target_os = "macos", feature = "keystore"))]
    pub(crate) fn with_iosurface_hub(
        mut self,
        hub: Arc<crate::platforms::iosurface_hub::IosurfaceHub>,
    ) -> Self {
        self.iosurface = Some(hub);
        self
    }

    /// Retain host control after binding this grant to its worker. The handle
    /// cannot extend the worker lifetime, create a replacement or grant access.
    pub fn revocation(&self) -> DisplayRevocation {
        DisplayRevocation(Arc::downgrade(&self.lifetime))
    }

    pub(crate) fn view(&self) -> DisplayView {
        DisplayView {
            configuration: self.configuration,
            disconnection: Arc::downgrade(&self.disconnection),
            vsync_connections: Arc::downgrade(&self.vsync_connections),
            lifetime: Arc::downgrade(&self.lifetime),
            #[cfg(all(target_os = "macos", feature = "keystore"))]
            iosurface: self.iosurface.clone(),
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.lifetime
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .writer
            .is_some()
    }

    pub(crate) fn disconnection(&self) -> &File {
        &self.disconnection
    }

    pub(crate) fn connect_vsync(&self) -> io::Result<UnixStream> {
        if !self.active() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        vsync::connect(
            self.disconnection.try_clone()?,
            Arc::downgrade(&self.lifetime),
            self.configuration.refresh,
            &self.vsync_connections,
            None,
        )
    }

    /// The nearest whole rate, for a reader that takes no fraction.
    pub(crate) fn refresh_hz(&self) -> Option<u32> {
        self.active()
            .then(|| self.configuration.refresh.hz().round() as u32)
    }

    pub(crate) fn descriptor(&self) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[..16].copy_from_slice(&self.identity);
        // Android's DEFAULT_DISPLAY has ID 0 in each isolated display namespace.
        for (field, value) in bytes[16..].chunks_exact_mut(4).zip([
            0,
            self.configuration.width,
            self.configuration.height,
            self.configuration.density_dpi,
        ]) {
            field.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    pub(crate) fn owns(&self, identity: &[u8; 16]) -> bool {
        self.identity == *identity
    }
}

impl Drop for PrivateDisplay {
    fn drop(&mut self) {
        let collection = {
            let mut lifetime = self.lifetime.lock().unwrap_or_else(|e| e.into_inner());
            let Some(collection) = lifetime.vsync_workers.take() else {
                return;
            };
            // Workers awaken on this writer's closure and may still need
            // the lifetime mutex to leave a pending send. Join outside it.
            lifetime.writer.take();
            collection
        };
        let mut failed = collection.failed;
        for worker in collection.workers {
            if worker.join().is_err() {
                failed = true;
            }
        }
        *collection
            .outcome
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(if failed {
            Err(io::Error::other("vsync worker panicked during collection"))
        } else {
            Ok(())
        });
    }
}

/// Host-only authority to withdraw one compositor-created display.
pub struct DisplayRevocation(Weak<DisplayLifetime>);

impl DisplayRevocation {
    /// Close the sole writer. Subscribers observe HUP even if Android remains alive.
    pub fn revoke(&self) {
        if let Some(lifetime) = self.0.upgrade() {
            lifetime
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .writer
                .take();
        }
    }
}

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

impl DisplayView {
    /// Sharing the read end grants no control over the sole writer.
    pub(crate) fn disconnect_reader(&self) -> io::Result<Arc<File>> {
        self.disconnection
            .upgrade()
            .ok_or(io::ErrorKind::NotConnected.into())
    }

    pub(crate) fn alive(&self) -> bool {
        self.lifetime.strong_count() != 0
    }

    pub(crate) fn configuration(&self) -> Option<DisplayConfiguration> {
        let lifetime = self.lifetime.upgrade()?;
        lifetime
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .writer
            .as_ref()?;
        Some(self.configuration)
    }
}
