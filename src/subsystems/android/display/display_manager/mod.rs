//! The QuickCore `display` service (AET-169 G9.9): r1
//! `DisplayManagerService` for the one built-in display of the session, as
//! an app reads it while it starts.
//!
//! - `getDisplayInfo` describes the display from its configuration. The
//!   other fields are what r1 reports for the built-in display over this
//!   runtime's SurfaceFlinger: one mode, no cutout, HDR or rounded corners,
//!   always on.
//! - `registerCallbackWithEventMask` keeps one callback per process, as r1
//!   does, until the process dies. Only the size of the window changes
//!   the display during a session.
//! - The preferred wide gamut color space is sRGB, and the overlay support
//!   is SurfaceFlinger's: no combination and no mixed color spaces.
//!
//! The rest of the interface is refused with
//! `UnsupportedOperationException` and logged as `unanswered`.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
use super::DisplayConfiguration;
use crate::subsystems::android::{
    activity::authority::App,
    binder::{
        Parcel, STATUS_CODE,
        host_service::{Call, NODE, Service},
        wire::{Reader, Writer},
    },
};
use std::io;

mod callbacks;
mod projection;

pub(crate) const DESCRIPTOR: &str = "android.hardware.display.IDisplayManager";

const GET_DISPLAY_INFO: u32 = 1;
const GET_DISPLAY_IDS: u32 = 2;
const REGISTER_CALLBACK_WITH_EVENT_MASK: u32 = 5;
const GET_WIFI_DISPLAY_STATUS: u32 = 14;
const GET_STABLE_DISPLAY_SIZE: u32 = 26;
const GET_PREFERRED_WIDE_GAMUT_COLOR_SPACE_ID: u32 = 41;
const GET_OVERLAY_SUPPORT: u32 = 55;

/// `Display.DEFAULT_DISPLAY`, the only one.
const DEFAULT_DISPLAY: i32 = 0;
/// `Display.FLAG_TRUSTED | Display.FLAG_ROTATES_WITH_CONTENT`.
const FLAGS: i32 = 1 << 7 | 1 << 14;
const TYPE_INTERNAL: i32 = 1;
const STATE_ON: i32 = 2;
const MODE_ID: i32 = 1;
/// `R.string.display_manager_built_in_display_name`.
const NAME: &str = "Built-in Screen";
const UNIQUE_ID: &str = "local:0";
/// `ColorSpace.Named.SRGB`.
const SRGB: i32 = 0;
/// `DisplayManager.EVENT_FLAG_DISPLAY_CONNECTION_CHANGED` needs
/// `MANAGE_DISPLAYS`; the events below it do not.
const UNPRIVILEGED_EVENTS: i64 = (1 << 5) - 1;
const EVENT_FLAG_DISPLAY_CHANGED: i64 = 1 << 2;
/// `DisplayManagerGlobal.EVENT_DISPLAY_CHANGED`.
const EVENT_DISPLAY_CHANGED: i32 = 2;
const CALLBACK_DESCRIPTOR: &str = "android.hardware.display.IDisplayManagerCallback";
const ON_DISPLAY_EVENT: u32 = 1;
/// Processes with a callback at once.
const MAX_CALLBACKS: usize = 32;

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

/// An `IDisplayManagerCallback`, one per process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Callback {
    pid: u32,
    handle: u32,
    events: i64,
}

pub(crate) struct DisplayManager<'a, A: App> {
    app: &'a A,
    config: DisplayConfiguration,
    /// The size of the window, the part of the display that apps have.
    app_size: [i32; 2],
    // Retired when the window changes its size.
    info: Option<Box<[u8]>>,
    callbacks: Vec<Callback>,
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

impl<A: App> Service for DisplayManager<'_, A> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "display-manager: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            _ => match self.dispatch(call) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "display-manager: unanswered code={} uid={} exception={exception} reason={reason:?}",
                        call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn died(&mut self, cookie: u64) {
        if let Some(index) = self
            .callbacks
            .iter()
            .position(|callback| u64::from(callback.handle) == cookie)
        {
            let callback = self.callbacks.swap_remove(index);
            if let Err(error) = self.app.forget(callback.handle, true) {
                eprintln!("display-manager: release dead callback failed: {error}");
            }
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = matches!(
            code,
            GET_DISPLAY_INFO
                | GET_DISPLAY_IDS
                | REGISTER_CALLBACK_WITH_EVENT_MASK
                | GET_WIFI_DISPLAY_STATUS
                | GET_STABLE_DISPLAY_SIZE
                | GET_PREFERRED_WIDE_GAMUT_COLOR_SPACE_ID
                | GET_OVERLAY_SUPPORT
                | PING
                | INTERFACE
        );
        if node == NODE && known {
            0
        } else {
            STATUS_CODE
        }
    }
}

#[cfg(test)]
mod tests;
