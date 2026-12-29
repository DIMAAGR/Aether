use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// `setServiceForegroundInnerLocked`. The Mac keeps the process alive
    /// by itself, so only what the caller can observe is applied.
    pub(super) fn set_foreground(
        &mut self,
        class: &str,
        token: u64,
        id: i32,
        notification: bool,
        [flags, wanted]: [i32; 2],
    ) -> Result<bool, Refusal> {
        const PERMISSION: &str = "android.permission.FOREGROUND_SERVICE";
        let uid = self.start.uid;
        let target = self.start.bind.info.target_sdk_version;
        let permitted = (self.start.permissions)
            .check(Some(PERMISSION), uid, 0, uid)
            .is_ok_and(|result| result == 0);
        let Some(record) = (self.services.find(token)).filter(|record| record.class == class)
        else {
            return Ok(false);
        };
        if id == 0 {
            if record.foreground.take().is_some() {
                let at = (self.services.live.iter()).position(|r| r.token == token);
                let at = at.expect("found above");
                if flags & STOP_FOREGROUND_REMOVE != 0 {
                    self.end_service(at, true);
                } else {
                    // Without a flag the notification still leaves with the
                    // service, but no longer as the one of a running service.
                    let notice = self.services.live[at].notice;
                    self.end_service(at, false);
                    if flags & STOP_FOREGROUND_DETACH == 0 {
                        self.services.live[at].notice = notice;
                    }
                }
            }
            return Ok(false);
        }
        if !notification {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "null notification".into(),
            ));
        }
        if !permitted {
            return Err(denied("startForeground requires FOREGROUND_SERVICE"));
        }
        let declared = record.info.foreground_service_type;
        if wanted != TYPE_MANIFEST && wanted & !declared != 0 {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                format!("foregroundServiceType {wanted:#x} is not a subset of {declared:#x}"),
            ));
        }
        let kind = if wanted == TYPE_MANIFEST {
            declared
        } else {
            wanted
        };
        if kind == 0 && target >= UPSIDE_DOWN_CAKE {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                "a foreground service without a type from target 34".into(),
            ));
        }
        record.foreground = Some(kind);
        Ok(true)
    }

    pub(super) fn post_service(
        &mut self,
        token: u64,
        id: i32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some(at) = (self.services.live.iter()).position(|r| r.token == token) else {
            return Ok(());
        };
        if self.services.live[at].notice != id {
            self.end_service(at, true);
            self.services.live[at].notice = id;
        }
        let allowed = self.notifications_allowed();
        let resumed = self.state == State::Resumed;
        let Some(facades) = &mut self.facades else {
            return Ok(());
        };
        facades.allow_notifications(allowed);
        facades
            .post_service(id, request, |action| {
                tell_mac(&mut self.start.actions, resumed, action)
            })
            .map_err(|(code, reason)| Refusal::Exception(code, reason))
    }

    /// `cancelForegroundNotificationLocked`, unless another service shows the
    /// same one.
    pub(super) fn end_service(&mut self, at: usize, remove: bool) {
        let id = std::mem::take(&mut self.services.live[at].notice);
        let shared = |r: &Record| r.foreground.is_some() && r.notice == id;
        if id == 0 || self.services.live.iter().any(shared) {
            return;
        }
        let resumed = self.state == State::Resumed;
        if let Some(facades) = &mut self.facades {
            facades.end_service(id, remove, |action| {
                tell_mac(&mut self.start.actions, resumed, action)
            });
        }
    }

    /// `serviceDoneExecuting`, one-way.
    pub(in super::super) fn service_done(&mut self, request: &mut Reader<'_>) -> bool {
        let Ok(token) = self.service_token(request) else {
            return false;
        };
        let (Ok(kind), Ok(start), Ok(result)) = (request.i32(), request.i32(), request.i32())
        else {
            return false;
        };
        const REDELIVER_INTENT: i32 = 3;
        const STICKY: [i32; 2] = [0, 1];
        if kind == DONE_START
            && let Some(record) = self.services.find(token)
        {
            if result != REDELIVER_INTENT {
                record.delivered.retain(|item| item.id != start);
            }
            if record.last_start == start || STICKY.contains(&result) {
                record.sticky = STICKY.contains(&result);
            }
        }
        token < FIRST_SERVICE_NODE + self.services.issued
    }
}
