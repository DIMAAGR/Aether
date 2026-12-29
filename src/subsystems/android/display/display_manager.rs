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

/// r1 `DisplayInfo.writeToParcel` for the built-in display.
/// `appWidth` and `appHeight` are the part of the display that apps have: here
/// the window. What asks for no Activity, like the resources of the application
/// after a WebView joined them, measures the screen by them.
fn write_display_info(writer: &mut Writer, config: DisplayConfiguration, app: [i32; 2]) {
    let (width, height) = (config.width as i32, config.height as i32);
    let dpi = config.density_dpi;
    let hz = config.refresh.hz();
    writer
        .i32(0) // layer stack
        .i32(FLAGS)
        .i32(TYPE_INTERNAL)
        .i32(DEFAULT_DISPLAY)
        .i32(0) // display group
        .string("android.view.DisplayAddress$Physical")
        .i64(0) // physical display id
        .i32(-1) // no device product info
        .string8(Some(NAME));
    // App size, smallest and largest nominal app sizes, logical size.
    writer
        .i32(app[0])
        .i32(app[1])
        .i32(width.min(height))
        .i32(width.min(height))
        .i32(width.max(height))
        .i32(width.max(height))
        .i32(width)
        .i32(height);
    writer
        .i32(-1) // no cutout
        .i32(0) // rotation
        .i32(MODE_ID)
        .f32(0.0) // render frame rate
        .i32(MODE_ID) // default mode
        .i32(-1); // no user preferred mode
    // The supported modes, then the modes apps may pick.
    for _ in 0..2 {
        writer
            .i32(1)
            .i32(MODE_ID)
            .i32(width)
            .i32(height)
            .f32(hz)
            .f32(hz)
            .i32(0) // not synthetic
            .i32(0) // alternative refresh rates
            .i32(0); // HDR types
    }
    writer
        .i32(0) // color mode default
        .i32(1)
        .i32(0) // supported color modes
        .i32(-1) // no HDR capabilities
        .i32(0) // no minimal post-processing
        .i32(dpi as i32)
        .f32(dpi as f32)
        .f32(dpi as f32)
        .i64(0) // app vsync offset
        .i64(0) // presentation deadline
        .i32(STATE_ON)
        .i32(STATE_ON)
        .i32(0) // owner uid
        .string8(None)
        .string8(Some(UNIQUE_ID))
        .i32(0) // remove mode
        .f32(0.0); // refresh rate override
    // Brightness: minimum, maximum and the default setting 102 of 1–255.
    writer.f32(0.0).f32(1.0).f32(101.0 / 254.0);
    writer
        .i32(1)
        .i32(0) // no rounded corners
        .i32(0) // user disabled HDR types
        .i32(0); // install orientation
    let shape = format!("M0,0 L{width},0 L{width},{height} L0,{height} Z");
    writer
        .i32(1)
        .string8(Some(&shape))
        .i32(width)
        .i32(height)
        .f32(1.0) // physical pixel ratio
        .i32(0) // rotation
        .i32(0) // offset x
        .i32(0) // offset y
        .f32(1.0); // scale
    writer
        .i32(0) // no layout limited refresh rate
        .f32(f32::NAN) // HDR/SDR ratio
        .i32(0) // thermal refresh rate throttling
        .string8(Some("default"));
}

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

impl<'a, A: App> DisplayManager<'a, A> {
    pub(crate) fn new(app: &'a A, config: DisplayConfiguration) -> Self {
        Self {
            app,
            config,
            app_size: (config.initial_task).unwrap_or([config.width as i32, config.height as i32]),
            info: None,
            callbacks: Vec::new(),
        }
    }

    pub(crate) fn release(&mut self) -> io::Result<()> {
        self.info = None;
        let mut result = Ok(());
        for callback in self.callbacks.drain(..) {
            result = result.and(self.app.forget(callback.handle, false));
        }
        result
    }

    /// The window has another size: r1 tells who listens to the display.
    pub(crate) fn resize(&mut self, size: [i32; 2]) {
        if self.app_size == size {
            return;
        }
        self.app_size = size;
        self.info = None;
        // The event carries no per-listener fields. Each send owns its bytes,
        // so move the original encoding to the last subscribed process.
        let mut listeners = self
            .callbacks
            .iter()
            .filter(|callback| callback.events & EVENT_FLAG_DISPLAY_CHANGED != 0);
        let Some(last) = listeners.next_back() else {
            return;
        };
        let mut event = Writer::default();
        (event.interface(CALLBACK_DESCRIPTOR))
            .i32(DEFAULT_DISPLAY)
            .i32(EVENT_DISPLAY_CHANGED);
        let send = |callback: &Callback, bytes| {
            let parcel = Parcel::new(bytes, Vec::new());
            if let Err(error) = self.app.send(callback.handle, ON_DISPLAY_EVENT, parcel) {
                eprintln!("display-manager: display event not sent: {error}");
            }
        };
        for callback in listeners {
            send(callback, event.bytes.clone());
        }
        send(last, event.bytes);
    }

    fn register(&mut self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let handle = request.nullable_handle().map_err(malformed)?;
        let events = request.i64().map_err(malformed)?;
        finish(request)?;
        let Some(handle) = handle else {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "listener must not be null".into(),
            ));
        };
        if events & !UNPRIVILEGED_EVENTS != 0 {
            return Err(unanswered("display events that need MANAGE_DISPLAYS"));
        }
        // A process keeps its first callback; a new mask replaces the old.
        if let Some(callback) = self.callbacks.iter_mut().find(|c| c.pid == call.pid) {
            callback.events = events;
            return Ok(());
        }
        if self.callbacks.len() == MAX_CALLBACKS {
            return Err(unanswered("too many display callbacks"));
        }
        if let Err(error) = self.app.watch(handle) {
            eprintln!("display-manager: callback watch failed: {error}");
            return Err(unanswered("callback not watched"));
        }
        self.callbacks.push(Callback {
            pid: call.pid,
            handle,
            events,
        });
        Ok(())
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        if call.code == GET_DISPLAY_INFO {
            if !call.objects.is_empty() {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            let display = request.i32().map_err(malformed)?;
            finish(&request)?;
            if display != DEFAULT_DISPLAY {
                return Ok(Parcel::new(vec![0; 8], Vec::new()));
            }
            let bytes = self.info.get_or_insert_with(|| {
                let mut reply = Writer::default();
                reply.i32(0).i32(1);
                write_display_info(&mut reply, self.config, self.app_size);
                reply.bytes.into_boxed_slice()
            });
            // The transport owns each reply. No references or handles are shared.
            return Ok(Parcel::new(bytes.to_vec(), Vec::new()));
        }
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            REGISTER_CALLBACK_WITH_EVENT_MASK => self.register(call, &mut request)?,
            GET_DISPLAY_IDS => {
                request.i32().map_err(malformed)?; // disabled ones too
                finish(&request)?;
                reply.i32(1).i32(DEFAULT_DISPLAY);
            }
            GET_WIFI_DISPLAY_STATUS => {
                finish(&request)?;
                // Present, unavailable, not scanning, not connected, with no
                // active display, none known and an empty session.
                reply.i32(1).i32(0).i32(0).i32(0).i32(0).i32(0);
                reply.i32(1).i32(0).string("").string("").string("");
            }
            GET_STABLE_DISPLAY_SIZE => {
                finish(&request)?;
                // The natural size of this display, which never rotates.
                (reply.i32(1))
                    .i32(self.config.width as i32)
                    .i32(self.config.height as i32);
            }
            GET_PREFERRED_WIDE_GAMUT_COLOR_SPACE_ID => {
                finish(&request)?;
                reply.i32(SRGB);
            }
            GET_OVERLAY_SUPPORT => {
                finish(&request)?;
                // Present, with a native object: the stable parcelable of
                // `gui::OverlayProperties`, sized, with no combination and
                // no mixed color spaces.
                reply.i32(1).i32(1).i32(12).i32(0).i32(0);
            }
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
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
