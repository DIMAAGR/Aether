//! What r1 hands the ART of an app process before any app code runs
//! (AET-170 step 6). `ZygoteHooks.nativePostForkChild` takes the hidden-API
//! policy from `--runtime-flags`: 2 (enabled) for a user app, 0 for a
//! platform-signed one. `RuntimeInit.applicationInit` then sets the target SDK
//! and the app's disabled compat changes.

/// ART option for the policy that `--runtime-flags` selects for a user app.
pub const USER_APP_HIDDEN_API_POLICY: &str = "-Xhidden-api-policy:enabled";

/// The compat changes ART itself consults (art/runtime/hidden_api.cc), as
/// the pinned `libcore-platform-compat-config.xml` of the ART APEX declares
/// them: an enabling target SDK, or `None` for a `@Disabled` change.
const ART_CHANGES: [(u64, Option<u16>); 4] = [
    (142_365_358, Some(30)), // PREVENT_META_REFLECTION_BLOCKLIST_ACCESS
    (149_994_052, Some(30)), // HIDE_MAXTARGETSDK_Q_HIDDEN_APIS
    (149_997_251, Some(29)), // HIDE_MAXTARGETSDK_P_HIDDEN_APIS
    (166_236_554, None),     // ALLOW_TEST_API_ACCESS
];

/// The subset of the app's disabled changes that ART consults, in increasing
/// order, as `CompatConfig.getDisabledChanges` reports them without
/// overrides. The guest's own list is not used.
pub fn art_disabled_changes(target_sdk: u16) -> Vec<u64> {
    ART_CHANGES
        .iter()
        .filter(|(_, since)| since.is_none_or(|since| target_sdk < since))
        .map(|&(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_disabled_changes_follow_the_target_sdk() {
        assert_eq!(art_disabled_changes(36), [166_236_554]);
        assert_eq!(art_disabled_changes(35), [166_236_554]);
        assert_eq!(art_disabled_changes(30), [166_236_554]);
        assert_eq!(
            art_disabled_changes(29),
            [142_365_358, 149_994_052, 166_236_554]
        );
        assert_eq!(
            art_disabled_changes(28),
            [142_365_358, 149_994_052, 149_997_251, 166_236_554]
        );
        assert!(ART_CHANGES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
