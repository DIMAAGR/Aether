//! `ShortcutManager` without a launcher: nothing publishes, pins or lists a
//! shortcut. r1 tells the app so through `isRequestPinItemSupported`, and
//! `setDynamicShortcuts` answers false when a publication is not accepted.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.content.pm.IShortcutService";
const SET: u32 = 1;
const ADD: u32 = 2;
const REMOVE: u32 = 3;
const REMOVE_ALL: u32 = 4;
const UPDATE: u32 = 5;
const DISABLE: u32 = 8;
const ENABLE: u32 = 9;
const MAX_PER_ACTIVITY: u32 = 10;
const RESET_TIME: u32 = 12;
const ICON_SIZE: u32 = 13;
const REPORT_USED: u32 = 14;
const PIN_SUPPORTED: u32 = 19;
const REMOVE_LONG_LIVED: u32 = 22;
const GET: u32 = 23;
const PUSH: u32 = 24;

/// `ShortcutService.DEFAULT_MAX_SHORTCUTS_PER_ACTIVITY` and the icon size of
/// a device that is not low on memory.
const MAX_SHORTCUTS: i32 = 15;
const ICON_DIMENSION: i32 = 96;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        SET..=UPDATE
            | DISABLE..=REPORT_USED
            | PIN_SUPPORTED
            | REMOVE_LONG_LIVED..=PUSH
    )
}

pub(super) fn answer(
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    if call.code == PIN_SUPPORTED {
        let user = request.i32().map_err(malformed)?;
        let _kind = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered("shortcuts of another user"));
        }
        reply.i32(0);
        return Ok(());
    }
    if request.nullable_string().map_err(malformed)?.as_deref() != Some(package) {
        return Err(Refusal::Exception(
            EX_SECURITY,
            "Calling package name mismatch".into(),
        ));
    }
    match call.code {
        // What it would publish is not read: nobody shows it.
        SET | ADD | UPDATE => {
            note(format_args!(
                "shortcuts: not published, the session has no launcher"
            ));
            reply.i32(0);
        }
        PUSH => note(format_args!(
            "shortcuts: not published, the session has no launcher"
        )),
        REMOVE | REMOVE_ALL | DISABLE | ENABLE | REPORT_USED | REMOVE_LONG_LIVED => {}
        GET => {
            let _flags = request.i32().map_err(malformed)?;
            reply.i32(1).i32(0);
        }
        RESET_TIME => {
            reply.i64(0);
        }
        MAX_PER_ACTIVITY => {
            reply.i32(MAX_SHORTCUTS);
        }
        ICON_SIZE => {
            reply.i32(ICON_DIMENSION);
        }
        // No call of the rate limit is left.
        _ => {
            reply.i32(0);
        }
    }
    Ok(())
}
