use super::*;
use crate::core::constants::android::permission as permission_names;

impl App for HostService {
    fn change_activity(
        &self,
        change: WindowChange,
        window: Option<&HeldHandle<'_>>,
        old: u64,
        new: u64,
    ) -> io::Result<()> {
        use crate::android::display::window_manager::{
            OFFER_DESCRIPTOR, POP_ACTIVITY, POP_SEE_THROUGH, PUSH_ACTIVITY, PUSH_SEE_THROUGH,
            REPLACE_ACTIVITY,
        };
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, old);
        push_binder(&mut request, &mut objects, new);
        self.call_void(
            window,
            match change {
                WindowChange::Replace => REPLACE_ACTIVITY,
                WindowChange::Push => PUSH_ACTIVITY,
                WindowChange::PushSeeThrough => PUSH_SEE_THROUGH,
                WindowChange::Pop => POP_ACTIVITY,
                WindowChange::PopSeeThrough => POP_SEE_THROUGH,
            },
            &Parcel::new(request.bytes, objects),
        )
    }

    fn change_language(
        &self,
        window: Option<&HeldHandle<'_>>,
        activity: u64,
        global: &Configuration,
        sequence: i32,
    ) -> io::Result<()> {
        use crate::android::{
            activity::configuration::LAYOUT_DIRECTION,
            display::window_manager::{CHANGE_LANGUAGE, OFFER_DESCRIPTOR},
        };
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, activity);
        request
            .string(&global.locales)
            .i32(global.screen_layout & LAYOUT_DIRECTION)
            .i32(global.seq)
            .i32(sequence);
        self.call_void(
            window,
            CHANGE_LANGUAGE,
            &Parcel::new(request.bytes, objects),
        )
    }

    fn change_size(
        &self,
        window: Option<&HeldHandle<'_>>,
        activity: u64,
        [width, height]: [i32; 2],
        sequence: i32,
        half: bool,
    ) -> io::Result<()> {
        use crate::android::display::window_manager::{CHANGE_SIZE, OFFER_DESCRIPTOR};
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, activity);
        request.i32(width).i32(height).i32(sequence);
        if half {
            request.i32(1);
        }
        self.call_void(window, CHANGE_SIZE, &Parcel::new(request.bytes, objects))
    }

    fn watch(&self, handle: u32) -> io::Result<()> {
        HostService::watch(self, handle, handle.into())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        HostService::forget(self, handle, handle.into(), died)
    }

    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        self.notify_parcel(handle, code, parcel)
    }

    fn ask(
        &self,
        handle: u32,
        code: u32,
        parcel: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        HostService::ask(self, handle, code, parcel, expected)
    }
}

impl DrainedActivity {
    pub(crate) fn matches(&self, pid: u32, sequence: u64) -> bool {
        self.pid == pid
            && crate::core::contracts::activity::start_sequence(sequence) == Some(self.sequence)
    }
}

impl FinishRequest {
    pub(crate) fn request(&mut self, pid: u32) -> io::Result<()> {
        if pid != self.pid || self.requested {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        write_marker(self.writer.as_fd())?;
        self.requested = true;
        Ok(())
    }
}

impl ActivityAuthority<'_, HostService> {
    /// A transport disconnect also ends the Binder loop. Only the matching
    /// destroy acknowledgement makes the activity drain successful.
    pub(crate) fn run_until_destroyed(mut self) -> io::Result<DrainedActivity> {
        if self.drain.is_none() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let service = self.app;
        let result = service.run(&mut self);
        let drained = self.drained();
        result.and(drained)
    }

    pub(crate) fn publish_window(&mut self, timeout: Duration) -> io::Result<()> {
        if self.state != State::Starting {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.start.check_window_start()?;
        self.start.wait_for_compositor(timeout)?;
        self.start.check_display()?;
        let window = crate::android::display::window_manager::publish(self.app)?;
        self.start
            .bind
            .services
            .push(("window".into(), Binder::Handle(window.handle())));
        self.window = Some(window);
        Ok(())
    }
}

impl<'a, A: App> ActivityAuthority<'a, A> {
    pub(crate) fn new(app: &'a A, mut start: Start) -> Self {
        Self {
            app,
            documents: std::mem::take(&mut start.documents),
            cursors: cursor::Cursors::default(),
            observed: None,
            start,
            picker: None,
            away: None,
            language_due: false,
            sizes: sizes::Sizes::default(),
            requests: Default::default(),
            state: State::Starting,
            thread: None,
            handoff: Default::default(),
            task: Default::default(),
            ancestors: Vec::new(),
            next_token: handoff::NEXT + 4,
            window_drawn: false,
            window_presented: false,
            windowless: false,
            settings_issued: false,
            providers_published: false,
            providers: Vec::new(),
            drain: None,
            storage: None,
            display: None,
            facades: None,
            senders: Default::default(),
            released: Default::default(),
            services: Default::default(),
            jobs: Default::default(),
            installer: Default::default(),
            companions: Default::default(),
            rest: None,
            neighbors: Default::default(),
            accounts: Default::default(),
            broadcasts: Default::default(),
            window: None,
        }
    }

    // The already reserved display serves this process only. Keep the
    // callback list empty until the client registers its first listener.
    pub(super) fn offer_display(&mut self) -> io::Result<()> {
        if self.state != State::Starting
            || self.display.is_some()
            || self
                .start
                .bind
                .services
                .iter()
                .any(|(name, _)| name == "display")
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let config = self
            .start
            .display
            .as_ref()
            .and_then(|(view, _)| view.configuration())
            .ok_or(io::ErrorKind::NotConnected)?;
        if let Some(profile) = self.start.profile {
            let (uid, target) = (self.start.uid, self.start.bind.info.target_sdk_version);
            let holds = |name| self.start.holds(name, uid);
            // AlarmManager's changes start at S and, for USE_EXACT_ALARM, T.
            let exact = facades::ExactAlarms {
                restricted: target >= 31,
                granted: target >= 33 && holds(permission_names::USE_EXACT_ALARM),
            };
            let wake_lock = holds(permission_names::WAKE_LOCK);
            // Nobody needed the permission before Q.
            let full_screen = target < 29 || holds(permission_names::USE_FULL_SCREEN_INTENT);
            self.facades = Some(
                Facades::new(self.app, config.density_dpi(), profile)
                    .with_grants(exact, wake_lock)
                    .with_full_screen_intents(full_screen)
                    .with_all_files(self.start.permissions.all_files(uid))
                    .with_install_packages(
                        self.start.permissions.install_packages(uid) == Some(true),
                    )
                    .with_battery_optimization(
                        self.start.permissions.battery_optimization(uid) == Some(true),
                    )
                    .with_network(facades::NetworkGrants {
                        access: holds(permission_names::ACCESS_NETWORK_STATE),
                        change: holds(permission_names::CHANGE_NETWORK_STATE),
                        internet: holds(permission_names::INTERNET),
                    }),
            );
        }
        self.display = Some(DisplayManager::new(self.app, config));
        self.start
            .bind
            .services
            .push(("display".into(), Binder::Local(DISPLAY_NODE)));
        Ok(())
    }

    pub(crate) fn arm_finish(&mut self, timeout: Duration) -> io::Result<FinishRequest> {
        if self.state != State::Starting
            || self.drain.is_some()
            || timeout.is_zero()
            || !self.start.valid_target()
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let [reader, writer] = pipe(true)?;
        self.drain = Some(Drain {
            reader,
            timeout,
            deadline: None,
        });
        Ok(FinishRequest {
            writer,
            pid: self.start.pid,
            requested: false,
        })
    }

    /// The app itself, in the process of the Activity or in another.
    pub(super) fn own_process(&self, call: &Call<'_>) -> bool {
        call.uid == self.start.uid
            && (call.pid == self.start.pid || self.companions.contains(call.pid))
    }

    pub(super) fn session_client(&self, call: &Call<'_>) -> bool {
        self.active() && self.start.check_display().is_ok() && self.own_process(call)
    }

    // Binder strips the sender PID on one-way transactions. These nodes
    // request the sender SID and belong to one private visual domain.
    pub(super) fn session_notification(&self, call: &Call<'_>) -> bool {
        self.active()
            && self.start.check_display().is_ok()
            && call.pid == 0
            && call.uid == self.start.uid
            && FixturePrincipal::matches_visual_context(call.security_context)
    }

    pub(super) fn release_thread(&mut self, died: bool) -> io::Result<()> {
        if let Some(thread) = self.thread.take() {
            self.app.forget(thread, died)?;
        }
        Ok(())
    }

    // Transport EOF alone never certifies an orderly activity drain.
    /// The app changed one of its components and did not ask to stay.
    pub(super) fn ends_app(&self) -> bool {
        (self.start.packages.as_ref()).is_some_and(|packages| packages.ends_app)
    }

    pub(super) fn drained(mut self) -> io::Result<DrainedActivity> {
        let callbacks = self
            .display
            .as_mut()
            .map(DisplayManager::release)
            .transpose();
        let clients = self.facades.as_mut().map(Facades::release).transpose();
        self.neighbors.close(self.app);
        self.services.close(self.app);
        self.companions.close(self.app);
        // Each successful watch owns a distinct cookie. Do not retry a
        // failed release or skip unrelated watches because one failed.
        let mut released = Ok(());
        for (_, provider) in std::mem::take(&mut self.providers) {
            released = released.and(self.app.forget(provider, false));
        }
        released.and(self.release_thread(false))?;
        callbacks?;
        clients?;
        if self.state != State::Destroyed {
            self.state = State::Lost;
            if self.ends_app() {
                return Err(io::Error::other(CHANGED));
            }
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(DrainedActivity {
            pid: self.start.pid,
            sequence: self.start.start_seq,
        })
    }

    pub(super) fn send(&mut self, code: u32, parcel: Parcel) -> Result<(), Refusal> {
        if self.rest.is_some() {
            return self.hold(code, parcel);
        }
        let Some(thread) = self.thread else {
            self.state = State::Lost;
            return Err(out_of_order(self.state));
        };
        self.app.send(thread, code, parcel).map_err(|error| {
            self.state = State::Lost;
            eprintln!("activity-authority: send code={code} failed: {error}");
            Refusal::Exception(EX_ILLEGAL_STATE, "application thread unavailable".into())
        })
    }

    pub(super) fn set_process_state(&mut self, state: i32) -> Result<(), Refusal> {
        let mut writer = Writer::default();
        writer.interface(bind::DESCRIPTOR).i32(state);
        self.send(SET_PROCESS_STATE, Parcel::new(writer.bytes, Vec::new()))
    }

    /// The items go away with the message, so nothing of them is copied.
    pub(super) fn schedule(
        &mut self,
        items: impl IntoIterator<Item = Item>,
    ) -> Result<(), Refusal> {
        let (bytes, offsets) = transaction::schedule(&self.with_process(items));
        self.send(
            transaction::SCHEDULE_TRANSACTION,
            Parcel::new(bytes, offsets),
        )
    }

    pub(super) fn token(&self) -> Token {
        Token::Node(self.handoff.node())
    }

    /// References that no Intent keeps any more. Between two calls, because a
    /// call may bring the same one back, and the broker only watches it again
    /// after it told that the last watch ended.
    pub(super) fn let_go(&mut self) {
        for handle in self.released.take() {
            self.services.release(self.app, handle);
        }
    }

    /// The session ends: the activity loses the top and pauses as finishing.
    pub(crate) fn finish(&mut self) -> io::Result<()> {
        // Without an Activity there is nothing to pause.
        if self.start.background && matches!(self.state, State::Starting | State::Attached) {
            self.window = None;
            self.state = State::Destroyed;
            return Ok(());
        }
        if self.state == State::Pausing
            && let Some(done) = self.finish_paused()
        {
            self.window = None;
            return done.map_err(|_| io::ErrorKind::BrokenPipe.into());
        }
        // The window goes once, after both Activities have their place.
        if self.state == State::Pausing || (self.state == State::Resumed && self.in_between()) {
            self.task.close = true;
            return Ok(());
        }
        if self.state != State::Resumed {
            eprintln!(
                "activity-authority: close asked while {:?}, {}",
                self.state,
                self.handoff.name()
            );
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.window = None;
        self.pause(true)
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    pub(super) fn pause(&mut self, finishing: bool) -> Result<(), Refusal> {
        self.pause_for(finishing, !finishing)
    }

    pub(super) fn pause_for(&mut self, finishing: bool, user_leaving: bool) -> Result<(), Refusal> {
        self.state = State::Pausing;
        self.schedule([
            Item::TopResumedChange {
                token: self.token(),
                on_top: false,
            },
            Item::Pause {
                token: self.token(),
                finished: finishing,
                user_leaving,
                dont_report: false,
                auto_entering_pip: false,
            },
        ])
    }
}
