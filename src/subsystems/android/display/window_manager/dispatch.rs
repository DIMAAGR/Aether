//! Route control and session calls, then release grants on withdrawal or death.
use super::*;
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};

impl<'a, A: App> WindowManager<'a, A> {
    fn dispatch(
        &mut self,
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Parcel, Refusal> {
        if let Some(at) = self.window_id(call.node) {
            return self.answer_window_id(at, call);
        }
        if let Some(session) = self.session(call.node).copied() {
            return self.name_window(session, call, compositor);
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if matches!(
            call.code,
            REPLACE_ACTIVITY
                | PUSH_ACTIVITY
                | PUSH_SEE_THROUGH
                | POP_ACTIVITY
                | POP_SEE_THROUGH
                | CHANGE_LANGUAGE
                | CHANGE_SIZE
        ) {
            let denied = || Refusal::Exception(EX_SECURITY, "invalid activity transfer".into());
            if call.node != self.root
                || Some(call.pid) != self.publisher_pid
                || call.uid != SYSTEM_UID
                || call.security_context != SYSTEM_SERVER_CONTEXT
            {
                return Err(denied());
            }
            request.interface(OFFER_DESCRIPTOR).map_err(|_| denied())?;
            let first = request.position();
            let previous = request.handle().map_err(malformed)?;
            if call.code == CHANGE_SIZE {
                let [width, height, sequence] = [(); 3].map(|()| request.i32());
                let size = [width.map_err(malformed)?, height.map_err(malformed)?];
                let sequence = sequence.map_err(malformed)?;
                let half = !request.is_empty();
                if half
                    && (request.i32().map_err(malformed)? != 1
                        || compositor
                            .display
                            .desktop_extent()
                            .is_none_or(|d| d[2] != 2))
                {
                    return Err(denied());
                }
                finish(&request)?;
                if call.objects != [first] {
                    return Err(denied());
                }
                self.windows
                    .change_size(previous, size, sequence, half)
                    .map_err(|_| denied())?;
                return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
            }
            if call.code == CHANGE_LANGUAGE {
                let locales = request.string().map_err(malformed)?;
                let [direction, global, activity] = [(); 3].map(|()| request.i32());
                let (direction, sequences) = (
                    direction.map_err(malformed)?,
                    [global.map_err(malformed)?, activity.map_err(malformed)?],
                );
                finish(&request)?;
                if call.objects != [first] {
                    return Err(denied());
                }
                self.windows
                    .change_language(previous, locales, direction, sequences)
                    .map_err(|_| denied())?;
                return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
            }
            let second = request.position();
            let next = request.handle().map_err(malformed)?;
            finish(&request)?;
            if call.objects != [first, second] || self.sessions.iter().any(|s| s.callback == next) {
                return Err(denied());
            }
            match call.code {
                REPLACE_ACTIVITY => self.windows.replace_activity(previous, next),
                _ => self.windows.switch_activity(
                    previous,
                    next,
                    match call.code {
                        POP_ACTIVITY => Switch::Back { stayed: false },
                        POP_SEE_THROUGH => Switch::Back { stayed: true },
                        code => Switch::Over {
                            see_through: code == PUSH_SEE_THROUGH,
                        },
                    },
                    compositor,
                ),
            }
            .map_err(|error| match error.kind() {
                io::ErrorKind::PermissionDenied => denied(),
                _ => Refusal::Exception(EX_ILLEGAL_STATE, format!("activity transfer: {error}")),
            })?;
            return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
        }
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        match call.code {
            OPEN_SESSION => {
                self.open_session(call, &mut request, &mut reply, &mut offsets, compositor)?
            }
            GET_CURRENT_ANIMATOR_SCALE => {
                finish(&request)?;
                reply.f32(self.animator_scale);
            }
            SET_IN_TOUCH_MODE | IS_IN_TOUCH_MODE => {
                let change = (call.code == SET_IN_TOUCH_MODE)
                    .then(|| request.i32())
                    .transpose()
                    .map_err(malformed)?;
                let display = request.i32().map_err(malformed)?;
                finish(&request)?;
                if self.windows.process(call.uid, call.pid).is_none() {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "unknown touch mode caller".into(),
                    ));
                }
                if display != 0 {
                    return Err(unanswered(format!("touch mode display {display}")));
                }
                if let Some(value) = change {
                    self.windows
                        .set_touch_mode(compositor.windows, call.uid, call.pid, value != 0)
                        .map_err(|e| {
                            Refusal::Exception(EX_ILLEGAL_STATE, format!("touch mode: {e}"))
                        })?;
                } else {
                    reply.i32(i32::from(self.windows.in_touch_mode()));
                }
            }
            // The lock screen is the one of the Mac.
            IS_KEYGUARD_LOCKED => {
                finish(&request)?;
                reply.i32(0);
            }
            HAS_NAVIGATION_BAR => {
                let _display = request.i32().map_err(malformed)?;
                finish(&request)?;
                reply.i32(0);
            }
            // For `WindowMetrics`. The same as a window hears of when added,
            // before any compat scale, and no bar consumes them by force.
            GET_WINDOW_INSETS => {
                let display = request.i32().map_err(malformed)?;
                request.nullable_handle().map_err(malformed)?;
                finish(&request)?;
                if display != 0 {
                    return Err(unanswered(format!("insets of display {display}")));
                }
                let screen = compositor.display;
                reply.i32(0).i32(1);
                super::super::window_parcels::InsetsState::for_display(
                    screen.width as i32,
                    screen.height as i32,
                    1.0,
                )
                .write(&mut reply);
            }
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(in super::super) fn answer(
        &mut self,
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Answer {
        if let Some(session) = self.session(call.node).copied()
            && !matches!(call.code, PING | INTERFACE | window_session::GET_WINDOW_ID)
            && self.reply_flags(call.node, call.code) == 0
        {
            let answer = self
                .windows
                .answer((session.uid, session.pid), call, compositor);
            if let Some(pid) = answer.drawn
                && let Some(process) = self.windows.process(session.uid, pid)
                && let crate::android::binder::wire::Binder::Handle(token) = process.activity_token
                && let Err(error) = self.app.send(
                    token,
                    crate::android::activity::authority::WINDOW_DRAWN,
                    Parcel::new(pid.to_le_bytes().to_vec(), Vec::new()),
                )
            {
                crate::android::binder::refusal::report_io("window-first-draw", &error);
            }
            self.report_focus();
            return answer;
        }
        let parcel = self.control(call, compositor);
        self.report_focus();
        Answer {
            parcel,
            drawn: None,
        }
    }

    fn control(&mut self, call: &Call<'_>, compositor: &mut Compositor<'_, '_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            crate::android::binder::refusal::notice("window-manager", call.code);
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE if self.window_id(call.node).is_none() => {
                reply.string(if call.node == self.root {
                    DESCRIPTOR
                } else {
                    SESSION
                });
            }
            _ => match self.dispatch(call, compositor) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    crate::android::binder::refusal::write_refusal(
                        &mut reply,
                        "window-manager",
                        call.code,
                        exception,
                        &reason,
                    );
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    pub(in super::super) fn released(&mut self, node: u64, windows: &mut WindowAuthority<'_>) {
        if let Some(at) = self.window_id(node) {
            return self.release_window_id(at);
        }
        let Some(index) = self.sessions.iter().position(|s| s.node == node) else {
            return;
        };
        self.windows.released(node, windows);
        let callback = self.sessions.swap_remove(index).callback;
        self.forget_last(callback, false);
    }

    fn forget_last(&self, callback: u32, died: bool) {
        if !self.sessions.iter().any(|s| s.callback == callback)
            && let Err(error) = self.app.forget(callback, died)
        {
            crate::android::binder::refusal::report_io("window-release-callback", &error);
        }
    }

    pub(in super::super) fn revoke(&mut self, windows: &mut WindowAuthority<'_>) {
        self.windows.revoke_all(windows);
        while !self.ids.is_empty() {
            self.release_window_id(0);
        }
        while let Some(session) = self.sessions.pop() {
            self.forget_last(session.callback, false);
        }
    }

    pub(in super::super) fn died(&mut self, cookie: u64, windows: &mut WindowAuthority<'_>) {
        self.windows.died(cookie, windows);
        if let Some(s) = self
            .sessions
            .iter()
            .find(|s| u64::from(s.callback) == cookie)
        {
            self.windows.revoke_process(s.uid, s.pid, cookie);
        }
        // A dead window or callback retires every session of the process.
        // Release each distinct callback once, acknowledging only its own death.
        // Revocation is complete. Releasing windows and forgetting callbacks
        // leave the live prefix valid, but swap_remove brings in an unchecked session.
        let mut index = 0;
        while let Some(s) = self.sessions.get(index) {
            if self.windows.process(s.uid, s.pid).is_some() {
                index += 1;
                continue;
            }
            let session = self.sessions.swap_remove(index);
            self.windows.released(session.node, windows);
            self.forget_last(session.callback, u64::from(session.callback) == cookie);
        }
        self.sweep_window_ids(cookie);
    }

    pub(in super::super) fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = if node == self.root {
            matches!(
                code,
                OPEN_SESSION
                    | REPLACE_ACTIVITY
                    | PUSH_ACTIVITY
                    | PUSH_SEE_THROUGH
                    | POP_ACTIVITY
                    | POP_SEE_THROUGH
                    | CHANGE_LANGUAGE
                    | CHANGE_SIZE
                    | GET_CURRENT_ANIMATOR_SCALE
                    | SET_IN_TOUCH_MODE
                    | IS_IN_TOUCH_MODE
                    | HAS_NAVIGATION_BAR
                    | GET_WINDOW_INSETS
                    | IS_KEYGUARD_LOCKED
                    | PING
                    | INTERFACE
            )
        } else if self.window_id(node).is_some() {
            window_id::answers(code)
        } else {
            self.session(node).is_some()
                && matches!(
                    code,
                    PING | INTERFACE
                        | window_session::ADD_TO_DISPLAY_AS_USER
                        | window_session::REMOVE
                        | window_session::RELAYOUT
                        | window_session::RELAYOUT_ASYNC
                        | window_session::FINISH_DRAWING
                        | window_session::GET_WINDOW_ID
                        | window_session::SET_ON_BACK_INVOKED_CALLBACK_INFO
                        | window_session::UPDATE_REQUESTED_VISIBLE_TYPES
                        | window_session::ON_RECTANGLE_ON_SCREEN_REQUESTED
                        | window_session::REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED
                )
        };
        if known { 0 } else { STATUS_CODE }
    }
}
