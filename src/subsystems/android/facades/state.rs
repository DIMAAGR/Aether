//! One mutable set of grants and listeners per app, shared by dispatch and teardown.
use super::*;

// IVibratorManagerService.aidl r1, one-way. ActivityAuthority validated the
// session UID and SID. The attribution in the parcel grants no authority.
// With no actuator there is no vibration to start, retain or cancel.
pub(super) fn virtual_key_feedback(call: &Call<'_>, package: &str) -> io::Result<bool> {
    let mut request = Reader::new(call.parcel);
    request.interface(VIBRATOR_MANAGER)?;
    if !call.objects.is_empty()
        || u32::try_from(request.i32()?).ok() != Some(call.uid)
        || request.i32()? != 0 // default device
        || request.string()? != package
        || request.i32()? != VIRTUAL_KEY
        || !matches!(request.i32()?, 0 | 1)
    // always
    {
        return Ok(false);
    }
    request.nullable_string()?; // caller's diagnostic reason, never logged
    Ok(request.i32()? == 0 && request.is_empty()) // not an IME
}

/// `InputBindResult.NO_IME` and the sequence of the start it answers.
fn no_ime(start_input_seq: i32) -> Parcel {
    let mut writer = Writer::default();
    writer
        .interface(INPUT_METHOD_CLIENT)
        .i32(1)
        .i32(ERROR_NO_IME);
    // No input method: a null strong binder.
    writer.null_binder();
    // No accessibility sessions, no channel, no id, sequence -1, and the
    // spell checker is not suppressed.
    writer.i32(-1).i32(0).i32(-1).i32(-1).i32(0);
    writer.i32(start_input_seq);
    Parcel::new(writer.bytes, Vec::new())
}

impl<'a, A: App> Facades<'a, A> {
    pub(crate) fn new(app: &'a A, density_dpi: u32, profile: Profile) -> Self {
        Self {
            app,
            profile,
            density_dpi,
            clients: Vec::new(),
            device_listener: None,
            toast: None,
            channels: Default::default(),
            alarms: Default::default(),
            wake_lock: false,
            all_files: false,
            install_packages: false,
            battery_optimization: false,
            observers: Default::default(),
            uri_observers: Vec::new(),
            authorities: Default::default(),
            clipboard: Default::default(),
            media: Default::default(),
            audio: Default::default(),
            networks: Default::default(),
            discovery: Default::default(),
            accounts: Default::default(),
            account_listeners: Default::default(),
            account_types: Default::default(),
        }
    }

    /// What the installed permissions let the package ask for.
    pub(crate) fn with_grants(mut self, exact_alarms: ExactAlarms, wake_lock: bool) -> Self {
        self.alarms.exact = exact_alarms;
        self.wake_lock = wake_lock;
        self
    }

    pub(crate) fn with_full_screen_intents(mut self, allowed: bool) -> Self {
        self.channels.full_screen = allowed;
        self
    }

    /// The user allowed `MANAGE_EXTERNAL_STORAGE` before the session.
    pub(crate) fn with_all_files(mut self, allowed: bool) -> Self {
        self.all_files = allowed;
        self
    }

    /// The user allowed `REQUEST_INSTALL_PACKAGES` ("Permitir desta fonte").
    pub(crate) fn with_install_packages(mut self, allowed: bool) -> Self {
        self.install_packages = allowed;
        self
    }

    /// The user exempted this app from battery optimizations ("Sem restrições").
    pub(crate) fn with_battery_optimization(mut self, allowed: bool) -> Self {
        self.battery_optimization = allowed;
        self
    }

    pub(crate) fn with_network(mut self, grants: NetworkGrants) -> Self {
        self.discovery.allowed = grants.internet;
        self.networks.grants = grants;
        self
    }

    /// Tell the callbacks of the app what changed in its network.
    pub(crate) fn tell_network_callbacks(&mut self) {
        self.networks.tell(self.app);
    }

    /// Whether the network of now has what is asked.
    pub(crate) fn network_has(&self, asked: &Capabilities) -> bool {
        self.networks.has(asked)
    }

    /// The network, as the app may be told of it.
    pub(crate) fn network_id(&self) -> Option<i32> {
        self.networks.shown()
    }

    /// Hear of the changes of the network for the jobs too.
    pub(crate) fn follow_network(&mut self, wanted: bool) {
        self.networks.follow(wanted);
    }

    /// Ready when the network may have changed. None when nobody asked.
    pub(crate) fn network_signal(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.networks.signal()
    }

    /// Tell the listeners whose alarm is due and return the PendingIntents.
    pub(crate) fn due_alarms(&mut self) -> io::Result<Vec<u64>> {
        let mut senders = Vec::new();
        for target in self.alarms.due(alarm::Now::read()?) {
            match target {
                alarm::Target::Sender(node) => senders.push(node),
                alarm::Target::Listener(handle) => alarm::notify(self.app, handle),
            }
        }
        Ok(senders)
    }

    pub(crate) fn next_alarm(&self) -> io::Result<Option<std::time::Instant>> {
        Ok(self.alarms.next(alarm::Now::read()?))
    }

    /// `areNotificationsEnabled`, which follows a live permission.
    pub(crate) fn allow_notifications(&mut self, allowed: bool) {
        self.channels.allowed = allowed;
    }

    /// The notification of a service that runs in the foreground.
    pub(crate) fn post_service(
        &mut self,
        id: i32,
        request: &mut Reader<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), (i32, String)> {
        (self.channels.post_service(id, request, present))
            .map_err(|Refusal::Exception(code, reason)| (code, reason))
    }

    pub(crate) fn end_service(
        &mut self,
        id: i32,
        remove: bool,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) {
        self.channels.end_service(id, remove, present);
    }

    /// The sender behind what the user did with a notification.
    pub(crate) fn notice_answered(&mut self, reply: Reply) -> Option<u64> {
        self.channels.answered(reply)
    }

    /// The user allowed `MANAGE_EXTERNAL_STORAGE`.
    pub(crate) fn allow_all_files(&mut self) {
        self.all_files = true;
    }

    pub(crate) fn set_install_packages(&mut self, allowed: bool) {
        self.install_packages = allowed;
    }

    pub(crate) fn set_battery_optimization(&mut self, allowed: bool) {
        self.battery_optimization = allowed;
    }

    pub(crate) fn allow_exact_alarms(&mut self) {
        self.alarms.exact.granted = true;
    }

    pub(crate) fn release(&mut self) -> io::Result<()> {
        let mut result = match self.device_listener.take() {
            Some(handle) => self.app.forget(handle, false),
            None => Ok(()),
        };
        if let Some(toast) = self.toast.take() {
            result = result.and(toast.release(self.app));
        }
        result = result.and(self.clipboard.release(self.app));
        result = result.and(self.media.release(self.app));
        result = result.and(self.audio.release(self.app));
        result = result.and(self.networks.release(self.app));
        result = result.and(self.discovery.release(self.app));
        self.alarms.clear(self.app);
        self.uri_observers.clear();
        for handle in std::mem::take(&mut self.observers) {
            result = result.and(self.app.forget(handle, false));
        }
        for client in self.clients.drain(..) {
            result = result.and(self.app.forget(client.handle, false));
        }
        result
    }

    pub(super) fn register_device_listener(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let offset = request.position();
        let handle = request.nullable_handle().map_err(malformed)?;
        finish(request)?;
        let handle = handle.ok_or_else(|| {
            Refusal::Exception(EX_NULL_POINTER, "listener must not be null".into())
        })?;
        if handle == 0 || call.objects != [offset] {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        if self.device_listener.is_some() {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "The calling process has already registered an InputDevicesChangedListener.".into(),
            ));
        }
        self.app.watch(handle).map_err(|error| {
            note(format_args!(
                "facades: device listener watch failed: {error}"
            ));
            unanswered("device listener not watched")
        })?;
        self.device_listener = Some(handle);
        Ok(())
    }

    pub(super) fn add_input_method_client(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let handle = request.handle().map_err(malformed)?;
        let _input_connection = request.nullable_binder_token().map_err(malformed)?;
        let _self_reported_display_id = request.i32().map_err(malformed)?;
        finish(request)?;
        if self.clients.iter().any(|client| client.handle == handle) {
            return Err(unanswered("client already added"));
        }
        if self.clients.len() == MAX_CLIENTS {
            return Err(unanswered("too many input method clients"));
        }
        if let Err(error) = self.app.watch(handle) {
            note(format_args!(
                "facades: input method client watch failed: {error}"
            ));
            return Err(unanswered("client not watched"));
        }
        self.clients.push(Client {
            uid: call.uid,
            pid: call.pid,
            handle,
        });
        Ok(())
    }

    /// The editor and the input connections are not read: no input method
    /// receives them. What decides the answer is at both ends.
    pub(super) fn start_input(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let _reason = request.i32().map_err(malformed)?;
        let handle = request.handle().map_err(malformed)?;
        let window = request.nullable_binder_token().map_err(malformed)?;
        let _start_input_flags = request.i32().map_err(malformed)?;
        let _soft_input_mode = request.i32().map_err(malformed)?;
        let _window_flags = request.i32().map_err(malformed)?;
        let editor = request.i32().map_err(malformed)? != 0;
        let between = request
            .remaining()
            .checked_sub(START_INPUT_TAIL)
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
        request.take(between).map_err(malformed)?;
        let _target_sdk = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let dispatcher = request.i32().map_err(malformed)?;
        let receiver = request.i32().map_err(malformed)?;
        request.binder_token().map_err(malformed)?;
        let start_input_seq = request.i32().map_err(malformed)?;
        finish(request)?;
        if dispatcher != 1 || receiver != 1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let client = Client {
            uid: call.uid,
            pid: call.pid,
            handle,
        };
        if !self.clients.contains(&client) {
            return Err(unanswered("unknown input method client"));
        }
        // Other users, a missing window and a missing editor take other
        // r1 paths.
        if user != 0 || !window || !editor {
            return Err(unanswered("start input without window, editor or user 0"));
        }
        if let Err(error) = self
            .app
            .send(handle, ON_START_INPUT_RESULT, no_ime(start_input_seq))
        {
            note(format_args!("facades: onStartInputResult failed: {error}"));
        }
        Ok(())
    }

    pub(super) fn sound_effect(&self, call: &Call<'_>) -> Result<(), Refusal> {
        let mut request = Reader::new(call.parcel);
        request.interface(AUDIO).map_err(malformed)?;
        let effect = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !call.objects.is_empty()
            || !matches!(user, USER_CURRENT | 0)
            || !(0..NUM_SOUND_EFFECTS).contains(&effect)
        {
            return Err(unanswered("sound effect outside the visual profile"));
        }
        if self.profile.sound_effects {
            // A one-way request has no success reply. Keep the missing
            // output capability visible without starting an audio stack.
            note(format_args!(
                "audio: no output for UI effect={effect} uid={}",
                call.uid
            ));
        }
        Ok(())
    }
}
