use super::*;

/// What a facade asks of the Mac: a toast over the window, or a notification
/// through the launcher of the app.
pub(super) fn tell_mac(
    actions: &mut Option<crate::platforms::window_actions::WindowActions>,
    resumed: bool,
    action: facades::ToastAction<'_>,
) -> io::Result<bool> {
    use facades::ToastAction::{Hide, Notify, Show, Withdraw};
    let Some(actions) = actions else {
        return Ok(false);
    };
    match action {
        Show(text, long) if resumed => actions.toast(text, long),
        Show(..) => Ok(false),
        Hide => actions.hide_toast(),
        Notify(id, notice, alert) => {
            let buttons = notice.actions.iter().map(|(title, _)| title);
            let texts = [&notice.title, &notice.text];
            actions.notify(id, alert, notice.sticky(), texts, buttons)
        }
        Withdraw(id) => actions.withdraw(id),
    }
}

pub(super) fn malformed(_: io::Error) -> Refusal {
    Refusal::Exception(EX_BAD_PARCELABLE, "malformed request".into())
}

pub(super) fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_UNSUPPORTED_OPERATION, reason.into())
}

pub(super) fn out_of_order(state: State) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_STATE, format!("activity is {state:?}"))
}

pub(super) fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn activity(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        match request.nullable_local_binder().map_err(malformed)? {
            Some(node) if node == self.handoff.node() => Ok(()),
            _ => Err(Refusal::Exception(EX_SECURITY, "unknown activity".into())),
        }
    }

    pub(super) fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        if !self.active() {
            return Err(out_of_order(self.state));
        }
        let own = self.own_process(call);
        match (call.node, call.code) {
            // An update of that package would end this process. None happens
            // while the session has it open.
            (ACTIVITY_MANAGER_NODE, pages::ADD_PACKAGE_DEPENDENCY) if own => {}
            (
                ACTIVITY_MANAGER_NODE,
                ATTACH_APPLICATION | PUBLISH_CONTENT_PROVIDERS | FINISH_ATTACH_APPLICATION,
            ) if own && call.pid != self.start.pid => {
                self.companion_call(call, &mut request)?;
            }
            (
                ACTIVITY_MANAGER_NODE,
                GET_INTENT_SENDER_WITH_FEATURE | CANCEL_INTENT_SENDER | GET_INFO_FOR_INTENT_SENDER,
            ) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                if !self.session_client(call) {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "PendingIntent outside the admitted session".into(),
                    ));
                }
                if call.code == CANCEL_INTENT_SENDER {
                    self.senders.cancel(&mut request)?;
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                let bind = &self.start.bind;
                if call.code == GET_INFO_FOR_INTENT_SENDER {
                    (self.senders).describe(
                        &bind.package_name,
                        call.uid,
                        &mut request,
                        &mut reply,
                    )?;
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                let target = bind.info.target_sdk_version;
                match (self.senders).get(&bind.package_name, target, &mut request)? {
                    Some(node) => push_binder(&mut reply, &mut offsets, node),
                    None => reply.null_binder(),
                }
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (ACTIVITY_MANAGER_NODE, CHECK_PERMISSION_FOR_DEVICE) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let permission = request.nullable_string().map_err(malformed)?;
                // The visual profile has no process-specific denials or guest
                // system_server PID. The parcel PID never identifies the caller.
                let _pid = request.i32().map_err(malformed)?;
                let uid = request.i32().map_err(malformed)?;
                let device = request.i32().map_err(malformed)?;
                finish(&request)?;
                let uid = u32::try_from(uid).map_err(|_| unanswered("negative uid"))?;
                if call.uid == self.start.uid
                    && let Some(others) = &mut self.start.others
                    && others.package(uid).is_some()
                {
                    let granted = permission.is_some() && others.admits(uid, permission.as_deref());
                    reply.i32(if granted { 0 } else { -1 });
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                if uid == self.start.uid
                    && call.uid == uid
                    && let Some(permission) = &permission
                {
                    self.refresh_for(permission);
                }
                let result = self
                    .start
                    .permissions
                    .check(permission.as_deref(), uid, device, call.uid)
                    // Internal diagnostics can name an app hidden from the caller.
                    .map_err(|_| unanswered("permission check outside the admitted profile"))?;
                reply.i32(result);
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (ACTIVITY_MANAGER_NODE, code) if neighbors::providers::answers(code) => {
                self.provider_call(call, &mut request, &mut reply)?;
            }
            _ if !own => {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "not the started app".into(),
                ));
            }
            (ACTIVITY_MANAGER_NODE, SEND_INTENT_SENDER) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                reply.i32(self.send_sender(&mut request)?);
            }
            (ACTIVITY_MANAGER_NODE, code) if processes::answers(code) => {
                self.process_call(call, &mut request, &mut reply)?
            }
            (ACTIVITY_MANAGER_NODE, code) if broadcasts::answers(code) => {
                self.broadcast_call(call, &mut request, &mut reply)?;
            }
            (ACTIVITY_MANAGER_NODE, code) if services::answers(code) => {
                self.service_call(call, &mut request, &mut reply, &mut offsets)?;
            }
            (MOUNT_NODE, _) => self.storage_call(call, &mut request, &mut reply)?,
            (STORAGE_STATS_NODE, _) => self.storage_stats_call(call, &mut request, &mut reply)?,
            (USER_NODE, GET_PROFILE_IDS) => {
                request.interface(USER_MANAGER).map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                request.i32().map_err(malformed)?; // only enabled ones
                finish(&request)?;
                if user != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                reply.i32(1).i32(0); // user 0 alone, without a work profile
            }
            (USER_NODE, IS_USER_UNLOCKING_OR_UNLOCKED | IS_USER_UNLOCKED) => {
                request
                    .interface(USER_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user != 0 || !call.objects.is_empty() {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                // The only runnable user is 0. Its CE storage has already
                // passed prepareUserStorage. Never infer this from a path.
                self.storage
                    .ok_or_else(|| unanswered("no CE lease"))?
                    .check()
                    .map_err(|_| out_of_order(self.state))?;
                reply.i32(1);
            }
            (ACTIVITY_MANAGER_NODE, ATTACH_APPLICATION) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.attach(&mut request)?;
            }
            (ACTIVITY_MANAGER_NODE, PUBLISH_CONTENT_PROVIDERS) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.publish_providers(call, &mut request)?;
            }
            (ACTIVITY_MANAGER_NODE, FINISH_ATTACH_APPLICATION) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let seq = request.i64().map_err(malformed)?;
                let _created = request.i64().map_err(malformed)?;
                finish(&request)?;
                if self.state != State::Attached
                    || seq != self.start.start_seq
                    || self.start.bind.providers.is_empty() == self.providers_published
                {
                    return Err(out_of_order(self.state));
                }
                if !self.start.background {
                    self.launch()?;
                }
                if self.rested()? {
                    self.show_screens();
                } else {
                    self.admit_neighbors();
                }
            }
            (ACTIVITY_MANAGER_NODE, GET_CONTENT_PROVIDER) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.content_provider(call, &mut request, &mut reply, &mut offsets)?;
            }
            (ACTIVITY_TASK_MANAGER_NODE, START_ACTIVITY) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                reply.i32(self.start_activity(call, &mut request)?);
            }
            (ACTIVITY_TASK_MANAGER_NODE, GET_ACTIVITY_CLIENT_CONTROLLER) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                finish(&request)?;
                push_binder(&mut reply, &mut offsets, CONTROLLER_NODE);
            }
            (ACTIVITY_TASK_MANAGER_NODE, GET_DEVICE_CONFIGURATION_INFO) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                finish(&request)?;
                let config = &self.start.bind.config;
                // INPUT_FEATURE_FIVE_WAY_NAV for a d-pad or a trackball, and
                // INPUT_FEATURE_HARD_KEYBOARD for one that has keys.
                let features = i32::from(matches!(config.navigation, 2 | 3)) << 1
                    | i32::from(!matches!(config.keyboard, 0 | 1));
                reply.i32(1).i32(config.touchscreen).i32(config.keyboard);
                reply
                    .i32(config.navigation)
                    .i32(features)
                    .i32(GL_ES_VERSION);
            }
            (CONTROLLER_NODE, code) => {
                if !FixturePrincipal::matches_visual_context(call.security_context)
                    || self.start.check_display().is_err()
                {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "inactive Activity controller".into(),
                    ));
                }
                request
                    .interface(CLIENT_CONTROLLER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                match code {
                    FINISH_ACTIVITY => {
                        self.finish_activity(call, &mut request)?;
                        reply.i32(1);
                    }
                    FINISH_ACTIVITY_AFFINITY => {
                        self.finish_affinity(call, &mut request)?;
                        reply.i32(1);
                    }
                    WILL_ACTIVITY_BE_VISIBLE => {
                        let token = self.task_member(call, &mut request)?;
                        finish(&request)?;
                        reply.i32(i32::from(token.is_some_and(|t| self.will_be_visible(t))));
                    }
                    GET_CALLING_ACTIVITY | GET_CALLING_PACKAGE => {
                        let token = self.task_member(call, &mut request)?;
                        finish(&request)?;
                        let caller = token
                            .and_then(|token| self.result_caller(token))
                            .map(|launch| &launch.info.component.item);
                        let other = token.and_then(|token| self.screen_caller(token));
                        let package = (caller.and_then(|item| item.package_name.as_deref()))
                            .or(other.map(|(package, _)| package));
                        let class = (caller.and_then(|item| item.name.as_deref()))
                            .or(other.map(|(_, class)| class));
                        match (code, package, class) {
                            (GET_CALLING_PACKAGE, Some(package), _) => {
                                reply.string(package);
                            }
                            (GET_CALLING_PACKAGE, None, _) => {
                                reply.i32(-1);
                            }
                            (_, Some(package), Some(class)) => {
                                reply.i32(1).string(package).string(class);
                            }
                            _ => {
                                reply.i32(0);
                            }
                        }
                    }
                    // A stopped one asks too, when it recreates itself, and
                    // so does one that is already gone.
                    GET_DISPLAY_ID => {
                        self.task_member(call, &mut request)?;
                        finish(&request)?;
                        reply.i32(0);
                    }
                    GET_TASK_FOR_ACTIVITY => {
                        let token = self.task_member(call, &mut request)?;
                        let only_root = request.i32().map_err(malformed)? != 0;
                        finish(&request)?;
                        let id = token.filter(|token| !only_root || self.is_root(*token));
                        reply.i32(id.map_or(-1, |_| TASK_ID));
                    }
                    // The host owns the window of the task. It stays in
                    // front, which r1 answers for a pinned task.
                    MOVE_ACTIVITY_TASK_TO_BACK => {
                        self.task_member(call, &mut request)?;
                        request.i32().map_err(malformed)?;
                        finish(&request)?;
                        reply.i32(0);
                    }
                    // The task description only colours recents, which this
                    // runtime does not show. The window of an Activity that is
                    // gone may still send its last one.
                    SET_TASK_DESCRIPTION => {
                        self.task_member(call, &mut request)?;
                    }
                    // One Activity takes the place of another at once here, so
                    // there is no animation to replace.
                    OVERRIDE_PENDING_TRANSITION => {
                        self.task_member(call, &mut request)?;
                    }
                    SET_REQUESTED_ORIENTATION => self.request_orientation(call, &mut request)?,
                    GET_REQUESTED_ORIENTATION => {
                        reply.i32(self.requested_orientation(call, &mut request)?);
                    }
                    ACTIVITY_TOP_RESUMED_STATE_LOST => finish(&request)?,
                    ACTIVITY_PAUSED => {
                        if call.objects != [request.position()] {
                            return Err(Refusal::Exception(
                                EX_SECURITY,
                                "invalid pause token".into(),
                            ));
                        }
                        self.activity(&mut request)?;
                        finish(&request)?;
                        self.paused()?;
                    }
                    code => return Err(unanswered(format!("controller code {code}"))),
                }
            }
            (node, code) => return Err(unanswered(format!("node {node} code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }
}
