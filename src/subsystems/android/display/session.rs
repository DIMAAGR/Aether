//! The sole writer grants liveness. Readers and revocation handles never own it.
use super::*;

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
        // Closing the sole writer excludes new reservations. Every supervised
        // worker has now joined, so its Connection drop precedes this load.
        // A clean balance says nothing about delivery of individual events.
        let outcome = if failed {
            Err(io::Error::other("vsync worker panicked during collection"))
        } else if self
            .vsync_connections
            .load(std::sync::atomic::Ordering::Relaxed)
            != 0
        {
            Err(io::Error::other(
                "vsync reservations remain after collection",
            ))
        } else {
            Ok(())
        };
        *collection
            .outcome
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(outcome);
    }
}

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
