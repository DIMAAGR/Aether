use super::*;
use crate::core::constants::android::intent as intent_keys;
use crate::core::constants::android::parcel as parcel_types;
use crate::core::constants::android::parcel::INTENT_CLASS;

/// Builds an Android `Bundle` carrying `PackageInstaller` status extras for
/// `IntentSender` delivery (`Intent.fillIn`).
pub(in super::super) fn status_fill_intent(
    session_id: i32,
    status: i32,
    message: Option<&str>,
    package_name: Option<&str>,
    preapproval: Option<i32>,
) -> Option<Intent> {
    use crate::core::constants::android::parcel::VAL_BOOLEAN;
    use crate::core::constants::android::parcel::VAL_INTEGER;
    use crate::core::constants::android::parcel::VAL_STRING;
    let count = 2
        + i32::from(message.is_some())
        + i32::from(package_name.is_some())
        + 2 * i32::from(preapproval.is_some());
    let mut body = Writer::default();
    body.i32(count);
    body.string(EXTRA_SESSION_ID)
        .i32(VAL_INTEGER)
        .i32(session_id);
    body.string(EXTRA_STATUS).i32(VAL_INTEGER).i32(status);
    if let Some(msg) = message {
        body.string(EXTRA_STATUS_MESSAGE)
            .i32(VAL_STRING)
            .string(msg);
    }
    if let Some(pkg) = package_name {
        body.string(EXTRA_PACKAGE_NAME).i32(VAL_STRING).string(pkg);
    }
    if let Some(legacy) = preapproval {
        body.string(EXTRA_LEGACY_STATUS)
            .i32(VAL_INTEGER)
            .i32(legacy);
        body.string(EXTRA_PRE_APPROVAL).i32(VAL_BOOLEAN).i32(1);
    }
    // The local body has no Binder objects. Apply the body and size checks
    // directly, without wrapping and reading a second parcel.
    let extras = PrivateExtras::from_body_with_objects(&body.bytes, &[]).ok()?;
    Some(Intent {
        extras: Some(extras),
        ..Default::default()
    })
}

/// The same for a session that needs the user, whom `question` leads to.
pub(super) fn question_fill_intent(session_id: i32, question: &Intent) -> Option<Intent> {
    let mut object = Writer::default();
    object.string(INTENT_CLASS);
    question.write(&mut object);
    let mut body = Writer::default();
    body.i32(3);
    body.string(EXTRA_SESSION_ID).i32(1).i32(session_id);
    body.string(EXTRA_STATUS)
        .i32(1)
        .i32(STATUS_PENDING_USER_ACTION);
    body.string(intent_keys::EXTRA_INTENT)
        .i32(bundle::VAL_PARCELABLE);
    body.i32(i32::try_from(object.bytes.len()).ok()?);
    body.bytes.extend_from_slice(&object.bytes);
    Some(Intent {
        extras: Some(PrivateExtras::of(body.bytes)),
        ..Default::default()
    })
}

impl SessionParams {
    /// Reads `PackageInstaller.SessionParams.writeToParcel` (`android-15.0.0_r1`).
    pub(super) fn read(request: &mut Reader<'_>) -> Result<Self, Refusal> {
        if request.i32().map_err(malformed)? == 0 {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "params must not be null".into(),
            ));
        }
        let mode = request.i32().map_err(malformed)?;
        let install_flags = request.i32().map_err(malformed)?;
        let install_location = request.i32().map_err(malformed)?;
        let install_reason = request.i32().map_err(malformed)?;
        let install_scenario = request.i32().map_err(malformed)?;
        let size_bytes = request.i64().map_err(malformed)?;
        let app_package_name = request.nullable_string().map_err(malformed)?;
        // Read to its end and left out: no launcher shows a session.
        match request.nullable_string().map_err(malformed)?.as_deref() {
            None => {}
            Some(parcel_types::BITMAP_CLASS) => skip_bitmap(request).map_err(malformed)?,
            Some(_) => return Err(malformed(io::ErrorKind::InvalidData.into())),
        }
        let app_label = request.nullable_string().map_err(malformed)?;
        let originating_uri = PlainUri::read(request)?;
        let originating_uid = request.i32().map_err(malformed)?;
        let referrer_uri = PlainUri::read(request)?;
        let _abi_override = request.nullable_string().map_err(malformed)?;
        let _volume_uuid = request.nullable_string().map_err(malformed)?;
        // mPermissionStates (Map) — only null or empty accepted.
        let map_len = request.i32().map_err(malformed)?;
        if map_len > 0 {
            return Err(unanswered("SessionParams.mPermissionStates"));
        }
        if map_len < -1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let whitelisted_restricted_permissions = read_string_list(request)?;
        let auto_revoke_permissions_mode = request.i32().map_err(malformed)?;
        let _installer_package_name = request.nullable_string().map_err(malformed)?;
        let is_multi_package = request.i32().map_err(malformed)? != 0;
        let is_staged = request.i32().map_err(malformed)? != 0;
        let force_queryable_override = request.i32().map_err(malformed)? != 0;
        let _required_installed_version_code = request.i64().map_err(malformed)?;
        // dataLoaderParams (DataLoaderParamsParcel)
        if request.nullable_string().map_err(malformed)?.is_some() {
            return Err(unanswered("SessionParams.dataLoaderParams"));
        }
        let rollback_data_policy = request.i32().map_err(malformed)?;
        let rollback_lifetime_millis = request.i64().map_err(malformed)?;
        let rollback_impact_level = request.i32().map_err(malformed)?;
        let require_user_action = request.i32().map_err(malformed)?;
        let package_source = request.i32().map_err(malformed)?;
        let application_enabled_setting_persistent = request.i32().map_err(malformed)? != 0;
        let _development_install_flags = request.i32().map_err(malformed)?;
        let _unarchive_id = request.i32().map_err(malformed)?;
        let _dexopt_compiler_filter = request.nullable_string().map_err(malformed)?;
        Ok(Self {
            mode,
            install_flags,
            install_location,
            install_reason,
            install_scenario,
            size_bytes,
            app_package_name,
            app_label,
            originating_uri,
            originating_uid,
            referrer_uri,
            whitelisted_restricted_permissions,
            auto_revoke_permissions_mode,
            is_multi_package,
            is_staged,
            force_queryable_override,
            rollback_data_policy,
            rollback_lifetime_millis,
            rollback_impact_level,
            require_user_action,
            package_source,
            application_enabled_setting_persistent,
        })
    }
}

/// An icon has no HDR part, which would be another picture.
fn no_gainmap(request: &mut Reader<'_>) -> io::Result<()> {
    if request.i32()? != 0 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(())
}

/// `Bitmap.writeToParcel`. Pixels in shared memory were withheld on the way,
/// and their descriptor is zeros here.
pub(super) fn skip_bitmap(request: &mut Reader<'_>) -> io::Result<()> {
    const IN_PLACE: i32 = 0;
    const FILE_OBJECT: usize = 24;
    let array = |request: &mut Reader<'_>| -> io::Result<()> {
        if let Ok(length) = usize::try_from(request.i32()?) {
            let padded = length
                .checked_next_multiple_of(4)
                .ok_or(io::ErrorKind::InvalidData)?;
            request.take(padded)?;
        }
        Ok(())
    };
    request.take(12)?; // mutable, color type and alpha type
    array(request)?; // color space
    request.take(16)?; // width, height, row bytes and density
    if request.i32()? == IN_PLACE {
        array(request)?;
        return no_gainmap(request);
    }
    request.take(4)?; // size
    if request.i32()? != 0 {
        request.take(4 + FILE_OBJECT)?;
    }
    no_gainmap(request)
}

/// `PreapprovalDetails.writeToParcel`: what a store says the app will be.
pub(super) fn read_preapproval_details(request: &mut Reader<'_>) -> io::Result<()> {
    const PLAIN: i32 = 1;
    const HAS_ICON: i32 = 1;
    let missing = || io::Error::from(io::ErrorKind::InvalidData);
    if request.i32()? != 1 {
        return Err(missing());
    }
    if request.i32()? & HAS_ICON != 0 {
        skip_bitmap(request)?;
    }
    if request.i32()? != PLAIN {
        return Err(io::ErrorKind::Unsupported.into());
    }
    for _ in ["label", "locale", "package"] {
        request.string8()?.ok_or_else(missing)?;
    }
    Ok(())
}

/// A `Uri` as `writeParcelable` has it, told back as it came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlainUri {
    class: String,
    kind: i32,
    pub(super) text: String,
}

impl PlainUri {
    fn read(request: &mut Reader<'_>) -> Result<Option<Self>, Refusal> {
        let Some(class) = request.nullable_string().map_err(malformed)? else {
            return Ok(None);
        };
        let kind = request.i32().map_err(malformed)?;
        let text = request.string8().map_err(malformed)?;
        match text {
            Some(text) if class.starts_with("android.net.Uri$") && (1..=3).contains(&kind) => {
                Ok(Some(Self { class, kind, text }))
            }
            _ => Err(malformed(io::ErrorKind::InvalidData.into())),
        }
    }

    pub(super) fn write(uri: Option<&Self>, reply: &mut Writer) {
        match uri {
            Some(uri) => reply
                .string(&uri.class)
                .i32(uri.kind)
                .string8(Some(&uri.text)),
            None => reply.i32(-1),
        };
    }
}

fn read_string_list(request: &mut Reader<'_>) -> Result<Option<Vec<String>>, Refusal> {
    let count = request.i32().map_err(malformed)?;
    if count == -1 {
        return Ok(None);
    }
    if !(0..=128).contains(&count) {
        return Err(malformed(io::ErrorKind::InvalidData.into()));
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        out.push(request.string().map_err(malformed)?);
    }
    Ok(Some(out))
}

#[cfg(test)]
pub(super) fn write_nullable_string(reply: &mut Writer, value: Option<&str>) {
    match value {
        Some(text) => {
            reply.string(text);
        }
        None => {
            reply.i32(-1);
        }
    }
}
