//! Publish the service and acquire session authority from the admitted process.
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use super::*;

/// Called once by the authorized activity endpoint before attachment.
/// Neither endpoint assumes the other endpoint's handle numbers.
pub(crate) fn publish(publisher: &HostService) -> io::Result<HeldHandle<'_>> {
    let mut request = Writer::default();
    let mut objects = Vec::new();
    request.interface(OFFER_DESCRIPTOR);
    push_binder(
        &mut request,
        &mut objects,
        crate::android::activity::authority::ACTIVITY_TOKEN,
    );
    publisher.publish_child(
        super::super::surface_flinger::NAME,
        OFFER_WINDOW,
        &Parcel::new(request.bytes, objects),
        "window",
    )
}

impl HostedWindows {
    pub(crate) fn prepare(
        start: &crate::android::activity::authority::Start,
        display: super::super::DisplayConfiguration,
        animator_scale: f32,
    ) -> io::Result<Self> {
        if !animator_scale.is_finite() || animator_scale < 0. {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            animator_scale,
            publisher_pid: std::process::id(),
            process: Process::from_start(start, display)?,
        })
    }
}

impl<'a, A: App> WindowManager<'a, A> {
    /// `animator_scale` is the `animator_duration_scale` global setting.
    pub(in super::super) fn new(app: &'a A, root: u64, animator_scale: f32) -> Self {
        Self {
            app,
            root,
            windows: WindowSessions::new(app),
            animator_scale,
            sessions: Vec::new(),
            ids: Vec::new(),
            publisher_pid: None,
        }
    }

    /// Receive the activity binder from the admitted publisher. The watch
    /// pins it before the incoming buffer is released by HostService.
    pub(in super::super) fn offer(
        app: &'a A,
        root: u64,
        call: &Call<'_>,
        pending: &mut Option<Box<HostedWindows>>,
        display: super::super::DisplayConfiguration,
    ) -> io::Result<(Self, Parcel)> {
        let plan = pending.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        if call.pid == 0
            || call.pid != plan.publisher_pid
            || !plan.process.layout.matches(display)
            || call.uid != SYSTEM_UID
            || call.security_context != SYSTEM_SERVER_CONTEXT
            || call.objects.len() != 1
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(OFFER_DESCRIPTOR)?;
        let token = request.handle()?;
        if token == 0 || !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut manager = Self::new(app, root, plan.animator_scale);
        manager.publisher_pid = Some(plan.publisher_pid);
        let mut process = pending.take().ok_or(io::ErrorKind::NotConnected)?.process;
        process.activity_token = crate::android::binder::wire::Binder::Handle(token);
        manager.admit(process)?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        push_binder(&mut reply, &mut offsets, root);
        Ok((manager, Parcel::new(reply.bytes, offsets)))
    }

    pub(in super::super) fn admit(&mut self, process: Process) -> io::Result<()> {
        if let crate::android::binder::wire::Binder::Handle(handle) = process.activity_token
            && self.sessions.iter().any(|s| s.callback == handle)
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.windows.admit(process)
    }

    pub(in super::super) fn shown_connections(
        &mut self,
    ) -> impl Iterator<Item = &mut super::super::input_dispatcher::Connection> {
        self.windows.shown_connections()
    }

    pub(in super::super) fn target_connection(
        &mut self,
        target: &super::super::scene::InputWindow,
    ) -> io::Result<&mut super::super::input_dispatcher::Connection> {
        self.windows.target_connection(target)
    }

    pub(in super::super) fn opacity(
        &self,
        id: super::super::scene::LayerId,
        uid: u32,
        pid: u32,
    ) -> Option<bool> {
        self.windows.opacity(id, uid, pid)
    }

    pub(in super::super) fn has_session(&self, uid: u32, pid: u32) -> bool {
        self.sessions
            .iter()
            .any(|session| (session.uid, session.pid) == (uid, pid))
            && self.windows.process(uid, pid).is_some()
    }

    pub(in super::super) fn owns(&self, node: u64) -> bool {
        node == self.root || self.session(node).is_some() || self.window_id(node).is_some()
    }

    pub(super) fn session(&self, node: u64) -> Option<&Session> {
        self.sessions.iter().find(|session| session.node == node)
    }

    pub(super) fn open_session(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        let callback = request.handle().map_err(malformed)?;
        finish(request)?;
        if call.pid == 0 || self.windows.process(call.uid, call.pid).is_none() {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                format!("Unknown pid={} uid={}", call.pid, call.uid),
            ));
        }
        if self.windows.owns_handle(callback) {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "callback aliases a window binder".into(),
            ));
        }
        if self.sessions.len() == MAX_SESSIONS {
            return Err(unanswered("too many window sessions"));
        }
        let node = compositor
            .node()
            .map_err(|_| unanswered("no session node left"))?;
        if let Some(existing) = self.sessions.iter().find(|s| s.callback == callback) {
            if (existing.uid, existing.pid) != (call.uid, call.pid) {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "callback belongs to another process".into(),
                ));
            }
        } else if let Err(error) = self.app.watch(callback) {
            eprintln!("window-manager: session callback watch failed: {error}");
            return Err(unanswered("callback not watched"));
        }
        self.sessions.push(Session {
            node,
            uid: call.uid,
            pid: call.pid,
            callback,
        });
        push_binder(reply, offsets, node);
        Ok(())
    }

    pub(in super::super) fn replacing_base(&self) -> bool {
        self.windows.replacing_base()
    }

    pub(in super::super) fn waits(&self) -> bool {
        self.windows.waits()
    }

    pub(in super::super) fn covered_dialog(&self, layer: super::super::scene::LayerId) -> bool {
        self.windows.covered_dialog(layer)
    }

    /// Whether this window asked to hide the system bars.
    pub(in super::super) fn immersive(&self, layer: super::super::scene::LayerId) -> bool {
        self.windows.immersive(layer)
    }

    pub(in super::super) fn unannounced(&self) -> bool {
        self.windows.unannounced()
    }

    /// Tell the activity owner that its base window can be covered.
    pub(in super::super) fn announce(&mut self, compositor: &Compositor<'_, '_>) {
        self.report_focus();
        if let Some((token, pid)) = self.windows.announce(compositor)
            && let Err(error) = self.app.send(
                token,
                crate::android::activity::authority::WINDOW_PRESENTED,
                Parcel::new(pid.to_le_bytes().to_vec(), Vec::new()),
            )
        {
            eprintln!("window-manager: presentation notice failed: {error}");
        }
    }

    /// Tell the activity owner which size of its window is on screen, once.
    pub(in super::super) fn sized(
        &mut self,
        layer: super::super::scene::LayerId,
        size: [i32; 2],
        half: bool,
    ) {
        let Some((token, pid)) = self.windows.sized(layer, size, half) else {
            return;
        };
        // WINDOW_SIZED omits the fourth word for a full-size window.
        let mut bytes = Vec::with_capacity(if half { 16 } else { 12 });
        bytes.extend_from_slice(&pid.to_le_bytes());
        for edge in size {
            bytes.extend_from_slice(&edge.to_le_bytes());
        }
        if half {
            bytes.extend_from_slice(&1i32.to_le_bytes());
        }
        if let Err(error) = self.app.send(
            token,
            crate::android::activity::authority::WINDOW_SIZED,
            Parcel::new(bytes, Vec::new()),
        ) {
            eprintln!("window-manager: size notice failed: {error}");
        }
    }

    pub(in super::super) fn reveal_waiting(&mut self, compositor: &mut Compositor<'_, '_>) -> bool {
        self.windows.reveal_waiting(compositor)
    }
}
