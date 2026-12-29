//! Apply the current grants at dispatch, even after the broker has advertised a service.
use super::*;

impl<'a, A: App> Facades<'a, A> {
    fn dispatch(
        &mut self,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        package: &str,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<Parcel, Refusal> {
        if media_session::owns(call.node) {
            return self.media.answer_session(self.app, call, package);
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        let descriptor =
            descriptor(call.node).ok_or_else(|| unanswered(format!("node {}", call.node)))?;
        request
            .interface(descriptor)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        reply.i32(0);
        match (call.node, call.code) {
            (NOTIFICATION_NODE, code) if channels::known(code) => {
                self.channels
                    .answer(call, package, &mut request, &mut reply, present)?;
            }
            (APP_OPS_NODE, _) => app_ops::answer(
                call,
                package,
                self.all_files,
                self.install_packages,
                &mut request,
                &mut reply,
            )?,
            (DISCOVERY_NODE, _) => {
                let mut offsets = Vec::new();
                self.discovery
                    .connect(self.app, &mut request, &mut reply, &mut offsets)?;
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (node, _) if discovery::owns(node) => {
                self.discovery.answer(self.app, call, &mut request)?;
            }
            (ACCOUNT_NODE, _) => {
                accounts::answer(
                    &mut self.accounts,
                    &mut self.account_listeners,
                    &self.account_types,
                    call,
                    package,
                    &mut request,
                    &mut reply,
                )?;
            }
            (node, _) if node >= FIRST_ABSENT_NODE => {
                absent::answer(self.wake_lock, call, &mut reply)?
            }
            (SENSOR_NODE, _) => sensors::answer(call, &mut request)?,
            (MEDIA_SESSION_NODE, _) => {
                return self.media.answer(self.app, call, package, &mut request);
            }
            (SPELLING_NODE, _) => spelling::answer(call, &mut request, &mut reply)?,
            (SHORTCUT_NODE, _) => shortcuts::answer(call, package, &mut request, &mut reply)?,
            (APP_WIDGET_NODE, _) => widgets::answer(call, package, &mut request, &mut reply)?,
            (ALARM_NODE, _) => {
                let mut offsets = Vec::new();
                alarm::answer(
                    &mut self.alarms,
                    self.app,
                    call,
                    package,
                    &mut request,
                    &mut reply,
                    &mut offsets,
                )?;
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            // The listener ran. No wake lock waits for it.
            (ALARM_COMPLETE_NODE, _) => {}
            (POWER_NODE | DEVICE_IDLE_NODE | THERMAL_NODE, _) => power::answer(
                self.wake_lock,
                self.battery_optimization,
                call,
                package,
                &mut request,
                &mut reply,
            )?,
            (NOTIFICATION_NODE, _) => {
                self.text_toast(call, package, &mut request, &mut reply, present)?
            }
            (CLIPBOARD_NODE, _) => {
                self.clipboard
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (CONTENT_NODE, content::REGISTER | content::UNREGISTER) => {
                self.observer(settings, call, &mut request)?
            }
            (CONTENT_NODE, content::NOTIFY) => self.notify(call, &mut request)?,
            (INPUT_NODE, REGISTER_INPUT_DEVICES_CHANGED_LISTENER) => {
                self.register_device_listener(call, &mut request)?;
            }
            (INPUT_NODE, keyboard::DEVICE | keyboard::IDS | keyboard::HAS_KEYS) => {
                keyboard::query(call, &mut request, &mut reply)?;
            }
            (INPUT_NODE, SET_POINTER_ICON) => {
                // The Mac owns the pointer. False: no icon was applied. The only
                // object is the token of the window that asked.
                if call.objects.len() > 1 {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                reply.i32(0);
            }
            (INPUT_NODE, GET_VELOCITY_TRACKER_STRATEGY) => {
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                // The boot snapshot is immutable. Resolve only this key, on demand.
                let config = settings
                    .map(|s| &s.config)
                    .ok_or_else(|| unanswered("missing boot configuration"))?;
                match config.velocity_tracker_strategy() {
                    Some(units) => {
                        // Exception, length, UTF-16 terminator and Parcel alignment.
                        if units.len() > (super::super::binder::MAX_PARCEL - 8) / 2 - 1 {
                            return Err(unanswered("velocity strategy exceeds Binder parcel"));
                        }
                        bundle::string16(&mut reply, units);
                    }
                    None => {
                        reply.i32(-1);
                    }
                }
            }
            (AUDIO_NODE, _) => {
                self.audio
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (ACCESSIBILITY_NODE, ADD_CLIENT) => {
                request.binder_token().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if !matches!(user, 0 | USER_CURRENT | USER_CURRENT_OR_SELF) {
                    return Err(unanswered("accessibility client of another user"));
                }
                // IntPair(client state, relevant event types).
                reply.i64(0);
            }
            (ACCESSIBILITY_NODE, GET_ENABLED_ACCESSIBILITY_SERVICE_LIST) => {
                let _feedback = request.i32().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                if !matches!(user, 0 | USER_CURRENT | USER_CURRENT_OR_SELF) {
                    return Err(unanswered("accessibility services of another user"));
                }
                // r1 iterates the bound services of the resolved user. This
                // facade is offered only without configured services.
                reply.i32(0);
            }
            (ACCESSIBILITY_NODE, GET_RECOMMENDED_TIMEOUT_MILLIS) => {
                finish(&request)?;
                // IntPair(non-interactive, interactive).
                reply.i64(0);
            }
            (ACCESSIBILITY_NODE, GET_FOCUS_STROKE_WIDTH) => {
                finish(&request)?;
                reply.i32(pixel_size(FOCUS_STROKE_WIDTH_DP, self.density_dpi));
            }
            (ACCESSIBILITY_NODE, GET_FOCUS_COLOR) => {
                finish(&request)?;
                reply.i32(FOCUS_COLOR as i32);
            }
            (INPUT_METHOD_NODE, ADD_INPUT_METHOD_CLIENT) => {
                self.add_input_method_client(call, &mut request)?;
            }
            (INPUT_METHOD_NODE, START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC) => {
                self.start_input(call, &mut request)?;
            }
            (INPUT_METHOD_NODE, GET_IME_TRACKER_SERVICE) => {
                if !crate::android::binder::FixturePrincipal::matches_visual_context(
                    call.security_context,
                ) {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "tracker outside session".into(),
                    ));
                }
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                // With no selected IME there is no tracking endpoint. The r1
                // invoker owns its empty token and skips tracker notifications.
                reply.null_binder();
            }
            // The arguments select among none: a null object, or no entries.
            // An `InputMethodInfoSafeList` has to be there, with no contents.
            (INPUT_METHOD_NODE, 3 | 4) => {
                reply.i32(1).i32(-1);
            }
            (INPUT_METHOD_NODE, code) if INPUT_METHOD_LISTS.contains(&code) => {
                reply.i32(0);
            }
            (INPUT_METHOD_NODE, IS_IME_TRACE_ENABLED) => {
                finish(&request)?;
                reply.i32(0);
            }
            (CONNECTIVITY_NODE, _) => {
                self.networks
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (NETWORK_MANAGEMENT_NODE, SET_UID_CLEARTEXT_NETWORK_POLICY) => {
                let uid = request.i32().map_err(malformed)?;
                let policy = request.i32().map_err(malformed)?;
                finish(&request)?;
                // Another uid needs NETWORK_STACK; another policy, netd.
                if i64::from(uid) != i64::from(call.uid) || policy != NETWORK_POLICY_ACCEPT {
                    return Err(unanswered(
                        "cleartext policy other than the caller's default",
                    ));
                }
            }
            (node, code) => return Err(unanswered(format!("node {node} code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }

    pub(crate) fn answer_with_toast(
        &mut self,
        package: &str,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "facades: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(descriptor(call.node).unwrap_or_default());
            }
            _ => match self.dispatch(settings, call, package, present) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "facades: unanswered node={} code={} uid={} exception={exception} reason={reason:?}",
                        call.node, call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    pub(crate) fn oneway(&mut self, call: &Call<'_>, package: &str) {
        if call.node == VIBRATOR_MANAGER_NODE
            && call.code == PERFORM_HAPTIC_FEEDBACK
            && matches!(virtual_key_feedback(call, package), Ok(true))
        {
            return;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if call.node == AUDIO_NODE
            && call.code == audio::PLAY_SOUND_EFFECT
            && self.sound_effect(call).is_ok()
        {
            return;
        }
        if call.node == AUDIO_NODE && audio::told(call.code) && request.interface(AUDIO).is_ok() {
            return;
        }
        if call.node == APP_WIDGET_NODE
            && call.code == widgets::NOTIFY_INHERITANCE
            && request.interface(widgets::DESCRIPTOR).is_ok()
        {
            return;
        }
        let accepted = call.node == VOICE_INTERACTION_NODE
            && call.code == NOTIFY_ACTIVITY_EVENT_CHANGED
            && self.profile.supports(call.node)
            && request.interface(VOICE_INTERACTION).is_ok()
            && request.binder_token().is_ok()
            && request.i32().is_ok()
            && request.is_empty();
        if !accepted {
            eprintln!(
                "facades: unanswered oneway node={} code={} uid={}",
                call.node, call.code, call.uid
            );
        }
    }

    pub(crate) fn died(&mut self, cookie: u64) {
        if let Some(toast) = &mut self.toast {
            toast.died(self.app, cookie);
        }
        if let Ok(handle) = u32::try_from(cookie)
            && self.observers.remove(&handle)
        {
            self.uri_observers.retain(|known| known.handle != handle);
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead observer failed: {error}");
            }
            return;
        }
        if let Some(handle) = self.alarms.died(cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead alarm listener failed: {error}");
            }
            return;
        }
        if self.media.died(self.app, cookie)
            || self.audio.died(self.app, cookie)
            || self.networks.died(self.app, cookie)
            || self.discovery.died(self.app, cookie)
        {
            return;
        }
        if let Some(handle) = self.clipboard.died(cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead clipboard listener failed: {error}");
            }
            return;
        }
        if let Some(handle) = self.device_listener.take_if(|h| u64::from(*h) == cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead device listener failed: {error}");
            }
            return;
        }
        if let Some(index) = self
            .clients
            .iter()
            .position(|client| u64::from(client.handle) == cookie)
        {
            let client = self.clients.swap_remove(index);
            if let Err(e) = self.app.forget(client.handle, true) {
                eprintln!("facades: release dead client failed: {e}");
            }
        }
    }

    pub(crate) fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = match node {
            ACCESSIBILITY_NODE => matches!(
                code,
                ADD_CLIENT
                    | GET_ENABLED_ACCESSIBILITY_SERVICE_LIST
                    | GET_RECOMMENDED_TIMEOUT_MILLIS
                    | GET_FOCUS_STROKE_WIDTH
                    | GET_FOCUS_COLOR
            ),
            INPUT_METHOD_NODE => {
                matches!(
                    code,
                    ADD_INPUT_METHOD_CLIENT
                        | START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC
                        | IS_IME_TRACE_ENABLED
                        | GET_IME_TRACKER_SERVICE
                ) || INPUT_METHOD_LISTS.contains(&code)
            }
            CONNECTIVITY_NODE => connectivity::known(code),
            NETWORK_MANAGEMENT_NODE => code == SET_UID_CLEARTEXT_NETWORK_POLICY,
            VOICE_INTERACTION_NODE => code == NOTIFY_ACTIVITY_EVENT_CHANGED,
            INPUT_NODE => matches!(
                code,
                GET_VELOCITY_TRACKER_STRATEGY
                    | SET_POINTER_ICON
                    | keyboard::DEVICE
                    | keyboard::IDS
                    | keyboard::HAS_KEYS
                    | REGISTER_INPUT_DEVICES_CHANGED_LISTENER
            ),
            CONTENT_NODE => {
                matches!(
                    code,
                    content::REGISTER | content::UNREGISTER | content::NOTIFY
                )
            }
            AUDIO_NODE => audio::known(code),
            NOTIFICATION_NODE => {
                matches!(code, toast::ENQUEUE | toast::CANCEL) || channels::known(code)
            }
            APP_OPS_NODE => app_ops::known(code),
            JOBS_NODE => jobs::known(code),
            ALARM_NODE => alarm::known(code),
            POWER_NODE | DEVICE_IDLE_NODE | THERMAL_NODE => power::known(node, code),
            CLIPBOARD_NODE => clipboard::known(code),
            SHORTCUT_NODE => shortcuts::known(code),
            APP_WIDGET_NODE => widgets::known(code),
            URI_GRANTS_NODE => (1..=7).contains(&code),
            PERMISSION_CHECKER_NODE => code == 1,
            // An override of the declared languages is not kept.
            LOCALE_NODE => matches!(code, 1..=3 | 5),
            ALARM_COMPLETE_NODE => code == alarm::ALARM_COMPLETE,
            PERMISSION_MANAGER_NODE => super::super::activity::authority::permission_call(code),
            UI_MODE_NODE => super::super::activity::authority::ui_mode_call(code),
            SPELLING_NODE => spelling::known(code),
            SENSOR_NODE => sensors::known(code),
            MEDIA_SESSION_NODE => media_session::known(code),
            DISCOVERY_NODE => discovery::known(node, code),
            ACCOUNT_NODE => accounts::known(code),
            WEB_UPDATE_NODE => super::super::activity::authority::web_call(code),
            _ if discovery::owns(node) => discovery::known(node, code),
            _ if media_session::owns(node) => self.media.serves(node, code),
            _ if node >= FIRST_ABSENT_NODE => absent::known(node, code),
            _ => false,
        };
        if self.profile.supports(node) && (known || matches!(code, PING | INTERFACE)) {
            0
        } else {
            STATUS_CODE
        }
    }
}
