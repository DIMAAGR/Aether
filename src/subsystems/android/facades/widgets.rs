//! `AppWidgetManager` without a host: no launcher shows a widget, so no
//! provider has an instance to update. Queries about other packages' widgets
//! and everything only a host does stay refused.
use super::*;

pub(super) const DESCRIPTOR: &str = "com.android.internal.appwidget.IAppWidgetService";
const UPDATE_IDS: u32 = 11;
const PARTIALLY_UPDATE_IDS: u32 = 14;
const UPDATE_PROVIDER: u32 = 15;
const UPDATE_PROVIDER_INFO: u32 = 16;
const NOTIFY_VIEW_DATA_CHANGED: u32 = 17;
const GET_INSTALLED_PROVIDERS: u32 = 18;
const GET_INFO: u32 = 19;
pub(super) const NOTIFY_INHERITANCE: u32 = 24;
pub(super) const GET_IDS: u32 = 25;
pub(super) const REQUEST_PIN: u32 = 27;
pub(super) const IS_REQUEST_PIN_SUPPORTED: u32 = 28;

pub(super) fn known(code: u32) -> bool {
    matches!(
        code,
        UPDATE_IDS | PARTIALLY_UPDATE_IDS
            ..=NOTIFY_VIEW_DATA_CHANGED
                | GET_INSTALLED_PROVIDERS
                | GET_INFO
                | NOTIFY_INHERITANCE
                | GET_IDS
                | REQUEST_PIN
                | IS_REQUEST_PIN_SUPPORTED
    )
}

pub(super) fn answer(
    call: &Call<'_>,
    package: &str,
    request: &mut Reader<'_>,
    reply: &mut Writer,
) -> Result<(), Refusal> {
    let owner = match call.code {
        IS_REQUEST_PIN_SUPPORTED => {
            finish(request)?;
            reply.i32(0);
            return Ok(());
        }
        // Without a host there is nothing to choose from: an empty
        // ParceledListSlice, whatever the category, profile and package.
        GET_INSTALLED_PROVIDERS => {
            reply.i32(1).i32(0);
            return Ok(());
        }
        // Only an instance inherits from another provider.
        NOTIFY_INHERITANCE => return Ok(()),
        UPDATE_PROVIDER | UPDATE_PROVIDER_INFO | GET_IDS => {
            if request.i32().map_err(malformed)? != 1 {
                return Err(Refusal::Exception(EX_NULL_POINTER, "provider".into()));
            }
            let owner = request.nullable_string().map_err(malformed)?;
            request.string().map_err(malformed)?;
            owner
        }
        _ => request.nullable_string().map_err(malformed)?,
    };
    // `SecurityPolicy.enforceCallFromPackage`.
    if owner.as_deref() != Some(package) {
        return Err(Refusal::Exception(
            EX_SECURITY,
            "widget of another package".into(),
        ));
    }
    match call.code {
        // No ids, no info of an id and no pin.
        GET_IDS | GET_INFO | REQUEST_PIN => {
            reply.i32(0);
        }
        // The views are not read: no instance shows them.
        _ => {}
    }
    Ok(())
}
