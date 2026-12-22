//! `TextServicesManager` without a spell checker installed. As in r1, the
//! setting stays on and there is no checker to connect to, so text fields
//! simply do not check their text.
use super::*;

pub(super) const DESCRIPTOR: &str = "com.android.internal.textservice.ITextServicesManager";
pub(super) const GET_CURRENT_SPELL_CHECKER: u32 = 1;
pub(super) const GET_CURRENT_SPELL_CHECKER_SUBTYPE: u32 = 2;
pub(super) const IS_SPELL_CHECKER_ENABLED: u32 = 5;
pub(super) const GET_ENABLED_SPELL_CHECKERS: u32 = 6;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        GET_CURRENT_SPELL_CHECKER
            | GET_CURRENT_SPELL_CHECKER_SUBTYPE
            | IS_SPELL_CHECKER_ENABLED
            | GET_ENABLED_SPELL_CHECKERS
    )
}

pub(super) fn answer(
    call: &Call<'_>,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    let user = request.i32().map_err(malformed)?;
    match call.code {
        GET_CURRENT_SPELL_CHECKER => {
            request.nullable_string().map_err(malformed)?; // unused locale
        }
        GET_CURRENT_SPELL_CHECKER_SUBTYPE => {
            request.i32().map_err(malformed)?;
        }
        _ => {}
    }
    finish(request)?;
    if user != 0 {
        return Err(unanswered("spell checker of another user"));
    }
    // A null checker, a null subtype and an empty list are all zero.
    reply.i32(i32::from(call.code == IS_SPELL_CHECKER_ENABLED));
    Ok(())
}
