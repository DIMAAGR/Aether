//! `IWindowId`, what `View.getWindowId` gives an app.
//!
//! r1 `WindowState.WindowId` names a window without holding it: once the
//! window is gone it has no focus and takes no observers. The transitions of
//! AndroidX compare these names and end the process on a null one.
use super::*;

const DESCRIPTOR: &str = "android.view.IWindowId";
const REGISTER_FOCUS_OBSERVER: u32 = 1;
const UNREGISTER_FOCUS_OBSERVER: u32 = 2;
const IS_FOCUSED: u32 = 3;

const OBSERVER: &str = "android.view.IWindowFocusObserver";
const FOCUS_GAINED: u32 = 1;
const FOCUS_LOST: u32 = 2;
const MAX_OBSERVERS: usize = 256;

pub(super) struct WindowId {
    pub(super) node: u64,
    session: Session,
    client: u32,
    focused: bool,
    observers: Vec<u32>,
}

pub(super) fn answers(code: u32) -> bool {
    matches!(
        code,
        REGISTER_FOCUS_OBSERVER | UNREGISTER_FOCUS_OBSERVER | IS_FOCUSED | PING | INTERFACE
    )
}

impl<A: App> WindowManager<'_, A> {
    pub(super) fn window_id(&self, node: u64) -> Option<usize> {
        self.ids.iter().position(|id| id.node == node)
    }

    /// `IWindowSession.getWindowId`: null for a window that is not there.
    pub(super) fn name_window(
        &mut self,
        session: Session,
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Parcel, Refusal> {
        if (call.uid, call.pid) != (session.uid, session.pid) {
            return Err(Refusal::Exception(EX_SECURITY, "not the session's".into()));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(SESSION).map_err(malformed)?;
        let client = request.handle().map_err(malformed)?;
        finish(&request)?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        let Some(focused) = self.windows.focused(session.node, client) else {
            reply.null_binder();
            return Ok(Parcel::new(reply.bytes, offsets));
        };
        let known = |id: &&WindowId| (id.session.node, id.client) == (session.node, client);
        let node = match self.ids.iter().find(known) {
            Some(id) => id.node,
            None => {
                let node = compositor
                    .node()
                    .map_err(|_| unanswered("no window name left"))?;
                self.ids.push(WindowId {
                    node,
                    session,
                    client,
                    focused,
                    observers: Vec::new(),
                });
                node
            }
        };
        push_binder(&mut reply, &mut offsets, node);
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn answer_window_id(
        &mut self,
        at: usize,
        call: &Call<'_>,
    ) -> Result<Parcel, Refusal> {
        let mut reply = Writer::default();
        if call.code == INTERFACE {
            reply.string(DESCRIPTOR);
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(DESCRIPTOR).map_err(malformed)?;
        reply.i32(0);
        let id = &self.ids[at];
        let window = self.windows.focused(id.session.node, id.client);
        if call.code == IS_FOCUSED {
            finish(&request)?;
            reply.i32(i32::from(window == Some(true)));
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        let observer = request.handle().map_err(malformed)?;
        finish(&request)?;
        let held = id.observers.iter().position(|&held| held == observer);
        if call.code == UNREGISTER_FOCUS_OBSERVER {
            if let Some(held) = held {
                self.ids[at].observers.swap_remove(held);
                self.forget_observer(observer, false);
            }
        } else if held.is_none() && window.is_some() {
            if self.windows.owns_handle(observer)
                || self.sessions.iter().any(|s| s.callback == observer)
            {
                return Err(Refusal::Exception(EX_SECURITY, "observer aliases".into()));
            }
            if id.observers.len() == MAX_OBSERVERS {
                return Err(unanswered("too many focus observers"));
            }
            if !self.ids.iter().any(|id| id.observers.contains(&observer)) {
                (self.app.watch(observer)).map_err(|_| unanswered("observer not watched"))?;
            }
            self.ids[at].observers.push(observer);
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }

    /// Tell the observers about the focus that changed since the last call.
    pub(super) fn report_focus(&mut self) {
        for id in &mut self.ids {
            let focused = self.windows.focused(id.session.node, id.client) == Some(true);
            if std::mem::replace(&mut id.focused, focused) == focused {
                continue;
            }
            // The destination is outside the parcel. Every send takes ownership,
            // so the last observer can consume the original encoding.
            let Some((&last, earlier)) = id.observers.split_last() else {
                continue;
            };
            let mut request = Writer::default();
            let mut offsets = Vec::new();
            request.interface(OBSERVER);
            push_binder(&mut request, &mut offsets, id.node);
            let code = if focused { FOCUS_GAINED } else { FOCUS_LOST };
            let send = |observer, bytes, offsets| {
                if let Err(error) = self.app.send(observer, code, Parcel::new(bytes, offsets)) {
                    eprintln!("window-manager: focus observer failed: {error}");
                }
            };
            for &observer in earlier {
                send(observer, request.bytes.clone(), offsets.clone());
            }
            send(last, request.bytes, offsets);
        }
    }

    pub(super) fn release_window_id(&mut self, at: usize) {
        for observer in self.ids.swap_remove(at).observers {
            self.forget_observer(observer, false);
        }
    }

    /// A dead observer leaves every window, and the names of a process that
    /// is gone leave with it.
    pub(super) fn sweep_window_ids(&mut self, cookie: u64) {
        if let Ok(observer) = u32::try_from(cookie) {
            let mut held = false;
            for id in &mut self.ids {
                let before = id.observers.len();
                id.observers.retain(|&other| other != observer);
                held |= id.observers.len() != before;
            }
            if held {
                self.forget_observer(observer, true);
            }
        }
        // Forgetting observers cannot revoke a process. Recheck only the
        // replacement moved into this slot by release_window_id.
        let mut at = 0;
        while let Some(id) = self.ids.get(at) {
            let session = &id.session;
            if self.windows.process(session.uid, session.pid).is_some() {
                at += 1;
            } else {
                self.release_window_id(at);
            }
        }
    }

    fn forget_observer(&self, observer: u32, died: bool) {
        if !self.ids.iter().any(|id| id.observers.contains(&observer))
            && let Err(error) = self.app.forget(observer, died)
        {
            eprintln!("window-manager: release observer failed: {error}");
        }
    }
}
