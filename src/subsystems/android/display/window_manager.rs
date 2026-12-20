//! The QuickCore `window` service (AET-169 G9.9.2): r1
//! `WindowManagerService` as an app reaches it while it starts.
//!
//! - `openSession` gives a process the composition started its own
//!   `IWindowSession` node, as r1 `Session` does for a process ATMS knows.
//!   The session keeps the `IWindowSessionCallback` until it is released or
//!   its process dies. Its window codes belong to
//!   [`super::window_session`], which the composition reaches with the
//!   compositor (G12.5); until then a session answers only ping and
//!   interface.
//! - `getCurrentAnimatorScale` is the animator duration scale setting.
//! - `hasNavigationBar` is false: this runtime shows no system bars.
//!
//! The rest of the interface is refused with
//! `UnsupportedOperationException` and logged as `unanswered`.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use super::window_parcels::SESSION;
use crate::subsystems::android::{
    activity::authority::App,
    binder::{
        Parcel, STATUS_CODE,
        host_service::{Call, NODE, Service, push_binder},
        wire::{Reader, Writer},
    },
};
use std::io;

pub(crate) const DESCRIPTOR: &str = "android.view.IWindowManager";

const OPEN_SESSION: u32 = 4;
const GET_CURRENT_ANIMATOR_SCALE: u32 = 41;
const HAS_NAVIGATION_BAR: u32 = 73;

/// Session nodes start here, one per `openSession`, never reused.
const FIRST_SESSION: u64 = 0x100;
const MAX_SESSIONS: usize = 16;

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

/// Whether the composition started the process with this uid and pid.
pub(crate) type KnownProcess<'a> = Box<dyn Fn(u32, u32) -> bool + Send + 'a>;

/// An r1 `Session`: its node, its process and its callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Session {
    node: u64,
    uid: u32,
    pid: u32,
    callback: u32,
}

pub(crate) struct WindowManager<'a, A: App> {
    app: &'a A,
    known: KnownProcess<'a>,
    animator_scale: f32,
    sessions: Vec<Session>,
    next_session: u64,
}

enum Refusal {
    Exception(i32, String),
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Exception(EX_BAD_PARCELABLE, "malformed request".into())
}

fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_UNSUPPORTED_OPERATION, reason.into())
}

fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

impl<'a, A: App> WindowManager<'a, A> {
    /// `animator_scale` is the `animator_duration_scale` global setting.
    pub(crate) fn new(app: &'a A, known: KnownProcess<'a>, animator_scale: f32) -> Self {
        Self {
            app,
            known,
            animator_scale,
            sessions: Vec::new(),
            next_session: FIRST_SESSION,
        }
    }

    fn session(&self, node: u64) -> Option<&Session> {
        self.sessions.iter().find(|session| session.node == node)
    }

    fn open_session(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let callback = request.handle().map_err(malformed)?;
        finish(request)?;
        if !(self.known)(call.uid, call.pid) {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                format!("Unknown pid={} uid={}", call.pid, call.uid),
            ));
        }
        if self.sessions.len() == MAX_SESSIONS {
            return Err(unanswered("too many window sessions"));
        }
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
        let node = self.next_session;
        self.next_session += 1;
        self.sessions.push(Session {
            node,
            uid: call.uid,
            pid: call.pid,
            callback,
        });
        push_binder(reply, offsets, node);
        Ok(())
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        if let Some(session) = self.session(call.node) {
            return Err(unanswered(format!(
                "session of uid {} pid {} code {}",
                session.uid, session.pid, call.code
            )));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        match call.code {
            OPEN_SESSION => self.open_session(call, &mut request, &mut reply, &mut offsets)?,
            GET_CURRENT_ANIMATOR_SCALE => {
                finish(&request)?;
                reply.f32(self.animator_scale);
            }
            HAS_NAVIGATION_BAR => {
                let _display = request.i32().map_err(malformed)?;
                finish(&request)?;
                reply.i32(0);
            }
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }
}

impl<A: App> Service for WindowManager<'_, A> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "window-manager: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(if call.node == NODE {
                    DESCRIPTOR
                } else {
                    SESSION
                });
            }
            _ => match self.dispatch(call) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "window-manager: unanswered node={} code={} uid={} exception={exception} reason={reason:?}",
                        call.node, call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn released(&mut self, node: u64) {
        let Some(index) = self.sessions.iter().position(|s| s.node == node) else {
            return;
        };
        let callback = self.sessions.swap_remove(index).callback;
        if !self.sessions.iter().any(|s| s.callback == callback)
            && let Err(error) = self.app.forget(callback, false)
        {
            eprintln!("window-manager: release callback failed: {error}");
        }
    }

    fn died(&mut self, cookie: u64) {
        let Ok(callback) = u32::try_from(cookie) else {
            return;
        };
        let count = self.sessions.len();
        self.sessions.retain(|session| session.callback != callback);
        if count != self.sessions.len()
            && let Err(error) = self.app.forget(callback, true)
        {
            eprintln!("window-manager: callback death acknowledgment failed: {error}");
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = if node == NODE {
            matches!(
                code,
                OPEN_SESSION | GET_CURRENT_ANIMATOR_SCALE | HAS_NAVIGATION_BAR | PING | INTERFACE
            )
        } else {
            // A session of a live process; its window codes come with G12.5.
            self.session(node).is_some() && matches!(code, PING | INTERFACE)
        };
        if known { 0 } else { STATUS_CODE }
    }
}

#[cfg(test)]
mod tests;
