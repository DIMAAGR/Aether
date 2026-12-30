use super::*;
use crate::core::constants::android::identity::SHELL_PACKAGE;

impl<A: App> ActivityAuthority<'_, A> {
    /// The process has its thread: bind it.
    pub(super) fn attach(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let thread = request.handle().map_err(malformed)?;
        let seq = request.i64().map_err(malformed)?;
        finish(request)?;
        if self.state != State::Starting {
            return Err(out_of_order(self.state));
        }
        if thread == 0 || seq != self.start.start_seq {
            return Err(Refusal::Exception(EX_SECURITY, "unknown start".into()));
        }
        let bind = &self.start.bind;
        if !self.start.valid_target() {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "invalid binding identity".into(),
            ));
        }
        let parcel = bind
            .parcel(self.start.font_map.as_ref())
            .map_err(|error| unanswered(format!("bindApplication: {error}")))?;
        self.app
            .watch(thread)
            .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "thread unavailable".into()))?;
        self.thread = Some(thread);
        self.state = State::Attached;
        // These two come before anything that waited for the process.
        let rest = self.rest.take();
        // The outbound parcel now owns the reference through delivery.
        if self.start.spawn.is_none() {
            self.start.font_map = None;
        }
        let sent = self.send(bind::BIND_APPLICATION, parcel);
        // Keep the published endpoint for the lifetime of this task.
        // A later name lookup could resolve a different publisher.
        if self.window.is_some() {
            self.start
                .bind
                .services
                .retain(|(name, _)| name != "window");
        }
        sent?;
        self.set_process_state(PROCESS_STATE_CACHED_EMPTY)?;
        self.rest = rest;
        Ok(())
    }

    pub(super) fn launch_items(launch: Box<LaunchActivity>, token: Token) -> [Item; 2] {
        [
            Item::Launch(launch),
            Item::Resume {
                token,
                proc_state: -1,
                update_proc_state: false,
                forward: true,
                send_compat_fake_focus: false,
            },
        ]
    }

    /// `ActivityTaskSupervisor.realStartActivityLocked` for the one activity.
    pub(super) fn launch(&mut self) -> Result<(), Refusal> {
        self.opened();
        let offset = self.handoff.node() - ACTIVITY_TOKEN;
        let extras = self.start.launch.intent.extras.take();
        let mut launch = self.start.launch.clone();
        launch.intent.extras = extras;
        launch.token = self.token();
        launch.assist_token = Token::Node(ASSIST_TOKEN + offset);
        launch.shareable_activity_token = Token::Node(SHAREABLE_TOKEN + offset);
        launch.initial_caller_info_access_token = Token::Node(CALLER_INFO_TOKEN + offset);
        launch.activity_client_controller = Token::Null;
        launch.task_fragment_token = Token::Null;
        self.schedule(Self::launch_items(Box::new(launch), self.token()))?;
        self.schedule([Item::TopResumedChange {
            token: self.token(),
            on_top: true,
        }])?;
        if offset == 0 {
            self.set_process_state(PROCESS_STATE_TOP)?;
        }
        self.state = State::Resumed;
        self.close_if_asked();
        Ok(())
    }

    /// The activity's window drew its first frame, as the session
    /// authority reports it (G9.9.3b). Without shell transitions, r1 tells
    /// the app twice that its enter animation is complete: when the token
    /// becomes visible with no entrance animation, and when the legacy app
    /// transition finishes.
    pub(crate) fn window_drawn(&mut self, pid: u32) {
        if pid != self.start.pid || self.state != State::Resumed || self.window_drawn {
            return;
        }
        self.window_drawn = true;
        if self.stop_covered().is_err() {
            return;
        }
        for _ in 0..2 {
            let mut writer = Writer::default();
            let mut offsets = Vec::new();
            writer.interface(bind::DESCRIPTOR);
            push_binder(&mut writer, &mut offsets, self.handoff.node());
            if self
                .send(
                    SCHEDULE_ENTER_ANIMATION_COMPLETE,
                    Parcel::new(writer.bytes, offsets),
                )
                .is_err()
            {
                return;
            }
        }
        self.settle();
    }
}

/// ActivityRecord.computeTaskAffinity runs on the launch copy, leaving the
/// package declaration and the bound application untouched.
pub(super) fn launch_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<ActivityInfo> {
    let mut info = app_info::launcher_info(manifest, app, low_ram)?;
    scope_affinity(&mut info, app.uid);
    Ok(info)
}

pub(super) fn scope_affinity(info: &mut ActivityInfo, uid: i32) {
    if let Some(value) = &mut info.task_affinity {
        let uid = uid.to_string();
        if !value.starts_with(&uid) {
            *value = format!("{uid}:{value}");
        }
    }
}

/// First fullscreen launch on the default device. The record identity is
/// session-owned. Only the shell referrer can be disclosed in this profile,
/// after the caller has applied the package visibility check. The authority
/// installs its own Binder nodes when scheduling, never from the caller.
pub(crate) fn initial_launch(
    manifest: &Manifest,
    bind: &BindApplication,
    ident: i32,
    low_ram: bool,
    shell_visible: bool,
    override_config: Configuration,
    window: ActivityWindowInfo,
) -> io::Result<LaunchActivity> {
    if bind.package_name != manifest.package {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let info = launch_info(manifest, &bind.info, low_ram)?;
    Ok(LaunchActivity {
        intent: Intent::launcher(&info)?,
        ident,
        info,
        config: bind.config.clone(),
        override_config,
        device_id: 0,
        referrer: shell_visible.then(|| SHELL_PACKAGE.to_owned()),
        proc_state: PROCESS_STATE_CACHED_EMPTY,
        forward: true,
        launched_from_bubble: false,
        window,
        token: Token::Null,
        assist_token: Token::Null,
        activity_client_controller: Token::Null,
        shareable_activity_token: Token::Null,
        task_fragment_token: Token::Null,
        initial_caller_info_access_token: Token::Null,
    })
}
