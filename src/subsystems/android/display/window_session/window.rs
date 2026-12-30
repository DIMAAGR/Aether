//! Per-process layouts and the persistent window and producer state.
use super::*;

impl Process {
    /// The area of the windows of the Activity, in pixels of the app: the
    /// size that its configuration has, or the whole display.
    pub(super) fn extent(&self, display: DisplayConfiguration) -> Option<[i32; 2]> {
        let full = scene::app_extent(display, 1. / self.factor)?;
        let bounds = &self.layout.activity.window.bounds;
        let own = [bounds.right, bounds.bottom];
        let smaller = *bounds != self.layout.global.window.bounds
            && (0..2).all(|i| (1..=full[i]).contains(&own[i]));
        Some(if smaller { own } else { full })
    }

    /// A pending process cannot be admitted until the activity endpoint
    /// supplies its translated handle. Keep no references to the launch plan.
    pub(in super::super) fn from_start(
        start: &crate::android::activity::authority::Start,
        display: DisplayConfiguration,
    ) -> io::Result<Self> {
        if !start.valid_target() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let bind = &start.bind;
        let launch = &start.launch;
        let compat = &bind.compat;
        let layout = display.initial_layout(bind.config.clone(), launch.override_config.seq)?;
        if layout.global != bind.config
            || layout.global != launch.config
            || layout.activity != launch.override_config
            || layout.window_info() != launch.window
            || scene::compat_factor(compat.application_inverted_scale)
                != Some(compat.application_scale)
            || compat.application_density_scale != compat.application_scale
            || compat.application_density_inverted_scale != compat.application_inverted_scale
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            uid: start.uid,
            pid: start.pid,
            activity_token: Binder::Null,
            factor: compat.application_scale,
            layout,
            told: None,
            opened: false,
            see_through: false,
        })
    }
}

impl Compositor<'_, '_> {
    pub(in super::super) fn node(&mut self) -> Result<u64, Refusal> {
        let node = *self.next_node;
        *self.next_node = node
            .checked_add(1)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "no node left"))?;
        Ok(node)
    }
}

impl Window {
    /// A base that its app keeps hidden, as one that opens another Activity
    /// when it returns. It never draws, so nothing waits for it.
    pub(super) fn yields(&self) -> bool {
        self.concealed
            && !self.shown
            && self.background.is_none()
            && (self.dialog.is_none() || self.is_floating_activity())
    }

    /// A base on top that has shown nothing yet. r1 `completePause` resumes the
    /// next Activity without waiting for a frame of the one that paused.
    pub(super) fn undrawn(&self) -> bool {
        !self.shown && self.dialog.is_none() && self.background.is_none()
    }

    pub(super) fn is_popup(&self) -> bool {
        !self.is_overlay()
            && self
                .dialog_params
                .as_ref()
                .is_some_and(|attrs| dialog::is_panel(attrs))
    }

    pub(super) fn is_floating_activity(&self) -> bool {
        self.dialog.is_some()
            && self
                .dialog_params
                .as_ref()
                .is_some_and(|attrs| attrs.kind == TYPE_BASE_APPLICATION)
    }

    pub(super) fn is_overlay(&self) -> bool {
        self.dialog.is_some_and(|dialog| dialog.overlay.is_some())
    }

    pub(super) fn is_subwindow_overlay(&self) -> bool {
        self.dialog_params
            .as_deref()
            .is_some_and(dialog::is_overlay)
    }

    pub(super) fn is_inert_app(&self) -> bool {
        self.dialog_params
            .as_deref()
            .is_some_and(dialog::is_inert_app)
    }

    pub(super) fn dialog_parent_frame(&self) -> Option<Rect> {
        let layout = self.layout?;
        (self.shown
            && self.background.is_none()
            && self.dialog.is_none()
            && layout.frame == whole(layout.extent))
        .then_some(layout.frame)
    }

    pub(super) fn renew_surface(
        &mut self,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        let composer = compositor.node()?;
        let windows = &mut compositor.windows;
        let app = windows
            .open_app_window(
                &self.title,
                self.dialog_params
                    .as_ref()
                    .map_or(TYPE_BASE_APPLICATION, |attrs| attrs.kind),
                self.uid,
                self.pid,
                self.factor,
                compositor.display,
            )
            .map_err(|err| refused(EX_ILLEGAL_STATE, format!("returning window: {err:?}")))?;
        if !windows.connect(composer, self.pid, self.uid) {
            windows.close_app_window(app);
            return Err(refused(EX_ILLEGAL_STATE, "returning composer"));
        }
        windows.close_app_window(self.app);
        windows.disconnect(self.composer);
        self.app = app;
        self.composer = composer;
        Ok(())
    }

    pub(super) fn show(
        &self,
        extent: [i32; 2],
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        let sink = scene::InputSink {
            uid: self.uid,
            pid: self.pid,
            name: self.name(),
            config: 0,
            scale: 1. / self.factor,
            endpoint: scene::Endpoint::Channel(scene::Channel {
                flags: self.flags,
                extent,
                panel: self.dialog.is_some(),
                dialog: self.dialog,
                home_application: false,
                managed_popup: None,
                package: self.package.clone(),
                occlusion: 0,
                // No WindowInfo listener holds handles in this regime: the
                // dispatcher is in the same host service.
                handles: [0; 3],
                application: self.title.clone(),
                crop: self.app.container,
            }),
        };
        compositor
            .windows
            .show_app_window(self.app, sink, compositor.display)
            .map_err(|error| refused(EX_ILLEGAL_STATE, format!("show: {error:?}")))?;
        Ok(())
    }

    // The presenter requests top-left Canvas sizes inside the original
    // app bounds. No change of origin, display, compatibility scale or focus.
    pub(super) fn frame_extent(
        &self,
        params: Option<&LayoutParams>,
        requested: [i32; 2],
        bounds: [i32; 2],
        full: [i32; 2],
    ) -> Result<[i32; 2], Refusal> {
        let Some(attrs) = params else {
            return Ok(self.layout.map_or(bounds, |layout| layout.extent));
        };
        // r1 WindowLayout: MATCH_PARENT fills the bounds of the task, which
        // are the ones that the Activity has in its configuration.
        if [attrs.width, attrs.height] == [-1, -1] {
            return Ok(bounds);
        }
        const TOP_LEFT: i32 = 0x30 | 0x03;
        use crate::core::constants::android::window::FLAG_SCALED;
        // A returning window keeps the size it had when it was covered.
        if (self.layout.is_none() && !self.returning)
            || attrs.gravity != TOP_LEFT
            || attrs.x != 0
            || attrs.y != 0
            || attrs.horizontal_margin != 0.
            || attrs.vertical_margin != 0.
            || attrs.flags & FLAG_SCALED != 0
            || [attrs.width, attrs.height] != requested
            || !requested
                .into_iter()
                .zip(full)
                .all(|(length, limit)| (1..=limit).contains(&length))
        {
            // Only numeric policy inputs, as in `add`.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "unsupported window bounds: size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} limit={full:?} first={}",
                    attrs.width,
                    attrs.height,
                    attrs.x,
                    attrs.y,
                    attrs.gravity,
                    attrs.flags,
                    self.layout.is_none(),
                ),
            ));
        }
        Ok(requested)
    }
}

impl<'a, A: App> WindowSessions<'a, A> {
    pub(in super::super) fn new(app: &'a A) -> Self {
        Self {
            app,
            processes: Vec::new(),
            windows: Vec::new(),
            vacant: Vec::new(),
            // Initial state of the admitted display (r1 add reply 54).
            in_touch_mode: true,
        }
    }

    /// Only the composition admits a process. A handle belongs to this
    /// endpoint and must be kept alive independently of the request parcel.
    pub(in super::super) fn admit(&mut self, process: Process) -> io::Result<()> {
        if process.pid == 0
            || matches!(
                process.activity_token,
                Binder::Null | Binder::Local(0) | Binder::Handle(0)
            )
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self
            .processes
            .iter()
            .any(|p| p.pid == process.pid || p.activity_token == process.activity_token)
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if let Binder::Handle(handle) = process.activity_token {
            if self.owns_handle(handle) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            self.app.watch(handle)?;
        }
        self.processes.push(process);
        Ok(())
    }

    /// One fullscreen Activity per process. Never reassign a live input
    /// channel or a surface. A replacement cannot borrow a client handle.
    pub(in super::super) fn replace_activity(
        &mut self,
        previous: u32,
        next: u32,
    ) -> io::Result<()> {
        if next == 0 || self.owns_handle(next) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(previous))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        if self
            .windows
            .iter()
            .any(|w| (w.uid, w.pid) == (process.uid, process.pid))
        {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        self.app.watch(next)?;
        if let Err(error) = self.app.forget(previous, false) {
            self.app.forget(next, false)?;
            return Err(error);
        }
        process.activity_token = Binder::Handle(next);
        process.opened = false;
        Ok(())
    }

    /// The next relayout reports the new configurations. Windows, channels
    /// and surfaces stay as they are until the client replaces them.
    pub(in super::super) fn change_language(
        &mut self,
        activity: u32,
        locales: String,
        direction: i32,
        [global, sequence]: [i32; 2],
    ) -> io::Result<()> {
        use crate::android::activity::configuration::LAYOUT_DIRECTION;
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(activity))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let layout = &mut process.layout;
        if direction & !LAYOUT_DIRECTION != 0
            || global <= layout.global.seq
            || sequence <= layout.activity.seq
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        for (config, seq) in [
            (&mut layout.global, global),
            (&mut layout.activity, sequence),
        ] {
            config.locales.clone_from(&locales);
            config.screen_layout = (config.screen_layout & !LAYOUT_DIRECTION) | direction;
            config.seq = seq;
        }
        Ok(())
    }

    /// The next relayout reports the configuration of an Activity that has
    /// this size. The windows already have it.
    pub(in super::super) fn change_size(
        &mut self,
        activity: u32,
        size: [i32; 2],
        sequence: i32,
        half: bool,
    ) -> io::Result<()> {
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(activity))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let layout = &mut process.layout;
        let display = layout.global.window.bounds;
        if sequence <= layout.activity.seq || size[0] > display.right || size[1] > display.bottom {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        layout.activity = task_configuration(&layout.global, size, sequence, half)?;
        Ok(())
    }

    /// The Activity whose base window is on screen with a size that nobody
    /// told its owner yet.
    pub(in super::super) fn immersive(&self, layer: scene::LayerId) -> bool {
        (self.windows.iter()).any(|w| w.app.surface == layer && w.bars & SYSTEM_BARS != SYSTEM_BARS)
    }

    pub(in super::super) fn sized(
        &mut self,
        layer: scene::LayerId,
        size: [i32; 2],
        half: bool,
    ) -> Option<(u32, u32)> {
        let window = self.windows.iter().find(|w| {
            w.app.surface == layer
                && w.shown
                && w.dialog.is_none()
                && !w.floating
                && w.background.is_none()
        })?;
        if window.layout?.extent != size {
            return None;
        }
        let owner = (window.uid, window.pid);
        let process = (self.processes.iter_mut()).find(|p| (p.uid, p.pid) == owner)?;
        let bounds = process.layout.activity.window.bounds;
        if process
            .told
            .unwrap_or(([bounds.right, bounds.bottom], false))
            == (size, half)
        {
            return None;
        }
        process.told = Some((size, half));
        match process.activity_token {
            Binder::Handle(token) => Some((token, owner.1)),
            _ => None,
        }
    }

    /// Whether the base that just went away belongs to a live process that
    /// has no other. `Activity.recreate` removes it before adding the next.
    pub(in super::super) fn replacing_base(&self) -> bool {
        self.processes.iter().any(|p| {
            !self.windows.iter().any(|w| {
                (w.uid, w.pid) == (p.uid, p.pid) && w.background.is_none() && w.dialog.is_none()
            })
        })
    }

    pub(in super::super) fn owns_handle(&self, handle: u32) -> bool {
        self.processes
            .iter()
            .any(|p| p.activity_token == Binder::Handle(handle))
            || self
                .windows
                .iter()
                .any(|w| w.client == handle || w.background == Some(handle))
            || self.vacant.iter().any(|place| place.token == handle)
    }

    pub(in super::super) fn revoke_process(&mut self, uid: u32, pid: u32, cookie: u64) {
        let Some(index) = self
            .processes
            .iter()
            .position(|p| (p.uid, p.pid) == (uid, pid))
        else {
            return;
        };
        if let Binder::Handle(handle) = self.processes.swap_remove(index).activity_token
            && let Err(error) = self.app.forget(handle, u64::from(handle) == cookie)
        {
            eprintln!("window-session: release activity token failed: {error}");
        }
    }

    // The local compositor admits RGBX bases and RGBA overlays only.
    // A producer cannot use setOpaque to change either composition path.
    pub(in super::super) fn opacity(&self, id: scene::LayerId, uid: u32, pid: u32) -> Option<bool> {
        self.windows
            .iter()
            .find(|w| {
                w.app.surface == id
                    && w.uid == uid
                    && w.pid == pid
                    && w.layout.is_some()
                    && w.background.is_none()
            })
            .map(|w| w.dialog.is_none())
    }

    pub(in super::super) fn process(&self, uid: u32, pid: u32) -> Option<&Process> {
        self.processes
            .iter()
            .find(|process| (process.uid, process.pid) == (uid, pid))
    }

    /// Whether an open window has the focus of the keyboard.
    pub(in super::super) fn focused(&self, session: u64, client: u32) -> Option<bool> {
        self.windows
            .iter()
            .find(|window| (window.session, window.client) == (session, client))
            .map(|window| window.connection.focused())
    }

    pub(super) fn window(&mut self, session: u64, client: u32) -> Option<&mut Window> {
        self.windows
            .iter_mut()
            .find(|window| (window.session, window.client) == (session, client))
    }
}
