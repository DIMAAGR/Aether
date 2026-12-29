use super::*;

/// Eligibility rules for silent updates (`UPDATE_PACKAGES_WITHOUT_USER_ACTION`)
/// per Android 15 r1 and ADR 107. First installations are never silent.
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn silent_update_eligible(
    caller_declares_request_install: bool,
    caller_declares_update_without_action: bool,
    user_allowed_unknown_sources: bool,
    target_already_installed: bool,
    same_installer_or_update_owner: bool,
    same_signature: bool,
    require_user_action: i32,
    caller_target_sdk: i32,
) -> bool {
    caller_declares_request_install
        && caller_declares_update_without_action
        && user_allowed_unknown_sources
        && target_already_installed
        && same_installer_or_update_owner
        && same_signature
        && require_user_action == USER_ACTION_NOT_REQUIRED
        && caller_target_sdk >= 31
}
