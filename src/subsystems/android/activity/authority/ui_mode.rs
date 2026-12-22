//! r1 `UiModeManagerService` for one app: a normal device whose night state
//! is the one the process configuration already has. The answers without a
//! state of their own are those of the reference on 2026-12-22.
use super::*;

const ADD_CALLBACK: u32 = 1;
const GET_CURRENT_MODE_TYPE: u32 = 5;
const SET_NIGHT_MODE: u32 = 6;
const GET_NIGHT_MODE: u32 = 7;
const IS_UI_MODE_LOCKED: u32 = 13;
const IS_NIGHT_MODE_LOCKED: u32 = 14;
const GET_CUSTOM_NIGHT_MODE_START: u32 = 17;
const GET_CUSTOM_NIGHT_MODE_END: u32 = 19;
const GET_CONTRAST: u32 = 27;

const UI_MODE_NIGHT_MASK: i32 = 0x30;
const UI_MODE_NIGHT_YES: i32 = 0x20;
const HOUR_US: i64 = 3_600_000_000;

pub(crate) fn known(code: u32) -> bool {
    matches!(
        code,
        ADD_CALLBACK
            | GET_CURRENT_MODE_TYPE
            | SET_NIGHT_MODE
            | GET_NIGHT_MODE
            | IS_UI_MODE_LOCKED
            | IS_NIGHT_MODE_LOCKED
            | GET_CUSTOM_NIGHT_MODE_START
            | GET_CUSTOM_NIGHT_MODE_END
            | GET_CONTRAST
    )
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn answer_ui_mode(&self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        reply.i32(0);
        if let Err(Refusal::Exception(code, reason)) = self.ui_mode(call, &mut reply) {
            eprintln!(
                "activity-authority: unanswered uimode code={} reason={reason:?}",
                call.code
            );
            reply = Writer::default();
            reply.i32(code).string(&reason).i32(0);
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn ui_mode(&self, call: &Call<'_>, reply: &mut Writer) -> Result<(), Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        (request.interface(facades::UI_MODE)).map_err(malformed)?;
        match call.code {
            // Only the contrast is announced to it, and that never changes.
            ADD_CALLBACK => {
                request.nullable_handle().map_err(malformed)?;
            }
            // The night mode is locked, so r1 drops the request of an app.
            SET_NIGHT_MODE => {
                let mode = request.i32().map_err(malformed)?;
                if !(0..=3).contains(&mode) {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Unknown mode: {mode}"),
                    ));
                }
            }
            GET_CURRENT_MODE_TYPE | IS_NIGHT_MODE_LOCKED => {
                reply.i32(1);
            }
            GET_NIGHT_MODE => {
                let night = self.start.bind.config.ui_mode & UI_MODE_NIGHT_MASK;
                reply.i32(if night == UI_MODE_NIGHT_YES { 2 } else { 1 });
            }
            IS_UI_MODE_LOCKED | GET_CONTRAST => {
                reply.i32(0);
            }
            GET_CUSTOM_NIGHT_MODE_START => {
                reply.i64(22 * HOUR_US);
            }
            GET_CUSTOM_NIGHT_MODE_END => {
                reply.i64(6 * HOUR_US);
            }
            // Car mode, projection and a night mode of the app alone.
            code => return Err(unanswered(format!("uimode code {code}"))),
        }
        finish(&request)
    }
}
