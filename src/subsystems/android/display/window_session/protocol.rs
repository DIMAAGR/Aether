//! Validate credentials and route one complete window request.
use super::*;

impl Window {
    /// r1 `WindowState` names: the identity hash, then the title.
    pub(super) fn name(&self) -> String {
        format!("{:x} {}", self.token, self.title)
    }
}

pub(super) fn refused(exception: i32, reason: impl Into<String>) -> Refusal {
    Refusal {
        exception,
        reason: reason.into(),
    }
}

pub(super) fn malformed(error: io::Error) -> Refusal {
    if error.kind() == io::ErrorKind::Unsupported {
        refused(EX_UNSUPPORTED_OPERATION, "unsupported parcel content")
    } else {
        refused(EX_BAD_PARCELABLE, "malformed request")
    }
}

pub(super) fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

pub(super) fn client(request: &mut Reader<'_>) -> Result<u32, Refusal> {
    match request.binder().map_err(malformed)? {
        Binder::Handle(handle) => Ok(handle),
        _ => Err(refused(EX_ILLEGAL_ARGUMENT, "window is not the app's")),
    }
}

pub(super) fn layout_params(request: &mut Reader<'_>) -> Result<Option<LayoutParams>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(None),
        1 => LayoutParams::read(request).map(Some).map_err(malformed),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

pub(super) fn whole(extent: [i32; 2]) -> Rect {
    Rect {
        left: 0,
        top: 0,
        right: extent[0],
        bottom: extent[1],
    }
}

impl<'a, A: App> WindowSessions<'a, A> {
    /// The manager resolved the owner of call.node. context_transport
    /// supplies pid zero only for one-way calls. Keep the owner's pid for
    /// the actual window operations, including the drawn notification.
    pub(in super::super) fn answer(
        &mut self,
        owner: (u32, u32),
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Answer {
        let session = call.node;
        let one_way = matches!(
            call.code,
            FINISH_DRAWING
                | SET_ON_BACK_INVOKED_CALLBACK_INFO
                | RELAYOUT_ASYNC
                | UPDATE_REQUESTED_VISIBLE_TYPES
                | ON_RECTANGLE_ON_SCREEN_REQUESTED
                | REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED
        );
        let expected_pid = if one_way { 0 } else { owner.1 };
        let result = if owner.1 == 0 || call.uid != owner.0 || call.pid != expected_pid {
            Err(refused(EX_SECURITY, "not the session's process"))
        } else {
            self.dispatch(session, owner, call, compositor)
        };
        result.unwrap_or_else(|Refusal { exception, reason }| {
            let mut reply = Writer::default();
            crate::android::binder::refusal::write_refusal(
                &mut reply,
                "window-session",
                call.code,
                exception,
                &reason,
            );
            Answer {
                parcel: Parcel::new(reply.bytes, Vec::new()),
                drawn: None,
            }
        })
    }

    fn dispatch(
        &mut self,
        session: u64,
        owner: (u32, u32),
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Answer, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(SESSION)
            .map_err(|_| refused(EX_SECURITY, "interface"))?;
        let mut drawn = None;
        let parcel = match call.code {
            ADD_TO_DISPLAY_AS_USER => self.add(session, owner, &mut request, compositor)?,
            RELAYOUT | RELAYOUT_ASYNC => self.relayout(
                session,
                &mut request,
                compositor,
                call.code == RELAYOUT_ASYNC,
            )?,
            FINISH_DRAWING => {
                drawn = self.finish_drawing(session, &mut request, compositor)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            // No system bar is drawn over a window. A player hides them.
            UPDATE_REQUESTED_VISIBLE_TYPES => {
                let client = client(&mut request)?;
                let bars = request.i32().map_err(malformed)?;
                finish(&request)?;
                match self.window(session, client) {
                    Some(window) => window.bars = bars,
                    // r1 ignores one that is not there yet.
                    None => {
                        use std::io::Write as _;
                        let _ = writeln!(
                            std::io::stderr(),
                            "window-session: bars of an unknown window"
                        );
                    }
                }
                Parcel::new(Vec::new(), Vec::new())
            }
            // r1 only tells the magnification of accessibility, which the
            // session does not have.
            ON_RECTANGLE_ON_SCREEN_REQUESTED => {
                client(&mut request)?;
                if request.i32().map_err(malformed)? != 0 {
                    for _ in 0..4 {
                        request.i32().map_err(malformed)?;
                    }
                }
                finish(&request)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            // The Mac has no gesture on the edges of a window to give way to
            // these areas.
            REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED => {
                client(&mut request)?;
                for _ in 0..request.i32().map_err(malformed)?.max(0) {
                    if request.i32().map_err(malformed)? != 0 {
                        for _ in 0..4 {
                            request.i32().map_err(malformed)?;
                        }
                    }
                }
                finish(&request)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            SET_ON_BACK_INVOKED_CALLBACK_INFO => {
                let client = client(&mut request)?;
                let back = BackCallback::read(&mut request).map_err(malformed)?;
                finish(&request)?;
                let window = self
                    .window(session, client)
                    .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
                window.back = back;
                Parcel::new(Vec::new(), Vec::new())
            }
            REMOVE => {
                let client = client(&mut request)?;
                finish(&request)?;
                if let Some(at) = self
                    .windows
                    .iter()
                    .position(|window| (window.session, window.client) == (session, client))
                {
                    let mut window = self.windows.remove(at);
                    // Only the dialog on top hands the focus over. A dialog-themed
                    // Activity leaves its covered parent paused until POP_ACTIVITY.
                    let restore = if window.is_floating_activity() {
                        None
                    } else {
                        window.dialog.filter(|dialog| {
                            window.shown
                                && !window.is_overlay()
                                && self.holder(dialog.base).is_none_or(|next| next < at)
                        })
                    };
                    let mut parents = vec![window.app.surface];
                    while let Some(i) = self
                        .windows
                        .iter()
                        .position(|w| w.dialog.is_some_and(|d| parents.contains(&d.base)))
                    {
                        let child = self.windows.remove(i);
                        parents.push(child.app.surface);
                        self.close(child, compositor.windows, false);
                    }
                    self.vacate(&mut window, at);
                    self.close(window, compositor.windows, false);
                    self.sweep_vacant();
                    if let Some(dialog) = restore {
                        self.focus_holder(dialog.base, compositor)?;
                    }
                }
                Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new())
            }
            code => return Err(refused(EX_UNSUPPORTED_OPERATION, format!("code {code}"))),
        };
        Ok(Answer { parcel, drawn })
    }
}
