//! System services of what this session does not offer an app. A device
//! without the feature still publishes the service, and apps use it without
//! checking for null. Every answer is a constant that r1 gives without the
//! feature, and none claims something that does not exist. The codes and the
//! replies were checked on the reference on 2026-12-22.
use super::*;

struct Absent {
    name: &'static str,
    descriptor: &'static str,
    /// Transaction code and the words after "no exception".
    answers: &'static [(u32, &'static [i32])],
}

const WIFI_INFO: u32 = 42;
const ACQUIRE_WIFI_LOCK: u32 = 61;
const RELEASE_WIFI_LOCK: u32 = 63;

const FALSE: &[i32] = &[0];
const TRUE: &[i32] = &[1];
/// The length of a null string.
const NULL: i32 = -1;
/// A null typed object, an empty array or an empty list.
const NOTHING: &[i32] = &[0];
const NULL_LIST: &[i32] = &[-1];
/// A `Bundle` that is present and has no entries.
const EMPTY_BUNDLE: &[i32] = &[1, 0];

const SERVICES: [Absent; 18] = [
    Absent {
        name: "trust",
        descriptor: "android.app.trust.ITrustManager",
        // No lock screen of its own: isDeviceLocked and isDeviceSecure.
        answers: &[(10, FALSE), (11, FALSE)],
    },
    Absent {
        name: "batteryproperties",
        descriptor: "android.os.IBatteryPropertiesRegistrar",
        // Always plugged in, as PowerManager says: status, property, 100%.
        answers: &[(1, &[0, 1, 100, 0, -1])],
    },
    Absent {
        name: "batterystats",
        descriptor: "com.android.internal.app.IBatteryStats",
        // isCharging, and no estimate of the remaining time.
        answers: &[(17, &[1]), (19, &[-1, -1])],
    },
    Absent {
        name: "device_policy",
        descriptor: "android.app.admin.IDevicePolicyManager",
        // No administrator, no owner and nothing disabled.
        answers: &[
            (2, FALSE),
            (54, FALSE),
            (56, FALSE),
            (62, FALSE),
            (64, FALSE),
            (65, NULL_LIST),
            (66, FALSE),
            (79, NOTHING),
            (86, NOTHING),
        ],
    },
    Absent {
        name: "restrictions",
        descriptor: "android.content.IRestrictionsManager",
        answers: &[(1, EMPTY_BUNDLE), (2, NOTHING), (3, FALSE)],
    },
    Absent {
        name: "location",
        descriptor: "android.location.ILocationManager",
        // Location is off and there are no providers.
        answers: &[
            (1, NOTHING),
            (17, NULL_LIST),
            (36, FALSE),
            (37, NOTHING),
            (38, NOTHING),
            (39, NULL_LIST),
            (41, FALSE),
            (47, FALSE),
            (48, FALSE),
        ],
    },
    Absent {
        name: "role",
        descriptor: "android.app.role.IRoleManager",
        answers: &[(1, FALSE), (2, FALSE), (3, NOTHING), (23, FALSE)],
    },
    Absent {
        name: "search",
        descriptor: "android.app.ISearchManager",
        // Nothing searchable and no application that searches.
        answers: &[
            (1, NOTHING),
            (2, NOTHING),
            (3, NOTHING),
            (4, NOTHING),
            (5, NOTHING),
        ],
    },
    Absent {
        name: "usb",
        descriptor: "android.hardware.usb.IUsbManager",
        answers: &[(1, EMPTY_BUNDLE), (3, NOTHING)],
    },
    Absent {
        name: "wallpaper",
        descriptor: "android.app.IWallpaperManager",
        // Not supported, so there is nothing to read or change.
        answers: &[
            (9, NULL_LIST),
            (10, NOTHING),
            (16, FALSE),
            (17, FALSE),
            (21, FALSE),
            (22, FALSE),
            (23, FALSE),
            (24, NOTHING),
            (27, &[]),
            (28, &[]),
        ],
    },
    Absent {
        name: "auth",
        descriptor: "android.hardware.biometrics.IAuthService",
        // BIOMETRIC_ERROR_NO_HARDWARE.
        answers: &[(6, &[12]), (8, FALSE)],
    },
    Absent {
        name: "fingerprint",
        descriptor: "android.hardware.fingerprint.IFingerprintService",
        answers: &[
            (3, NOTHING),
            (4, NOTHING),
            (18, FALSE),
            (19, FALSE),
            (22, FALSE),
            (23, FALSE),
        ],
    },
    Absent {
        name: "netstats",
        descriptor: "android.net.INetworkStatsService",
        answers: &[],
    },
    Absent {
        name: "media_router",
        descriptor: "android.media.IMediaRouterService",
        // No remote route: a client is told of none, plays on none and
        // changes the volume of none.
        answers: &[
            (1, &[]),
            (2, &[]),
            (3, &[]),
            (4, &[1, 0]),
            (5, FALSE),
            (6, &[]),
            (7, &[]),
            (8, &[]),
            (9, &[]),
            (10, &[]),
        ],
    },
    Absent {
        name: "wifi",
        descriptor: "android.net.wifi.IWifiManager",
        // The Mac owns the radio, so the app sees Wi-Fi turned off: no
        // network, no scan and no band. Its network comes from
        // `connectivity`. A lock is accepted and has nothing to hold.
        answers: &[
            (1, &[0, 0]),
            (9, &[1, 0]),
            (35, FALSE),
            (36, &[1, 0]),
            (WIFI_INFO, &[1]),
            // WIFI_STATE_DISABLED.
            (44, &[1]),
            (53, FALSE),
            (54, FALSE),
            (55, FALSE),
            (56, FALSE),
            (57, FALSE),
            (58, &[1, 0, 0, 0, 0, 0, 0, 0]),
            (60, FALSE),
            (ACQUIRE_WIFI_LOCK, TRUE),
            (62, &[]),
            (RELEASE_WIFI_LOCK, TRUE),
            (66, &[]),
            (67, &[]),
            // WIFI_AP_STATE_DISABLED.
            (84, &[11]),
            (100, &[0]),
            (133, &[]),
            (134, &[]),
        ],
    },
    Absent {
        name: "crossprofileapps",
        descriptor: "android.content.pm.ICrossProfileApps",
        // Single-profile host (user 0, zero managed profiles). Transaction
        // codes verified against pinned Android 15 `framework.jar`.
        answers: &[
            (3, NOTHING), // getTargetUserProfiles -> empty List<UserHandle>
            (4, FALSE),   // canInteractAcrossProfiles
            (5, FALSE),   // canRequestInteractAcrossProfiles
            (7, FALSE),   // canConfigureInteractAcrossProfiles
            (8, FALSE),   // canUserAttemptToConfigureInteractAcrossProfiles
        ],
    },
    Absent {
        name: "telephony.registry",
        descriptor: "com.android.internal.telephony.ITelephonyRegistry",
        // No cellular modem, subscriptions, or radio state changes on desktop.
        // Transaction codes verified against pinned Android 15 `framework.jar`.
        answers: &[
            (1, &[]), // addOnSubscriptionsChangedListener
            (2, &[]), // addOnOpportunisticSubscriptionsChangedListener
            (3, &[]), // removeOnSubscriptionsChangedListener
            (4, &[]), // listenWithEventList
        ],
    },
    Absent {
        name: "rollback",
        descriptor: "android.content.rollback.IRollbackManager",
        // `ROLLBACK_CALLS` refuses each of these.
        answers: &[(1, &[]), (2, &[]), (3, &[])],
    },
];

fn service(node: u64) -> Option<&'static Absent> {
    SERVICES.get(usize::try_from(node.checked_sub(FIRST_ABSENT_NODE)?).ok()?)
}

pub(super) fn offers() -> impl Iterator<Item = (&'static str, u64)> {
    (FIRST_ABSENT_NODE..)
        .zip(&SERVICES)
        .map(|(node, service)| (service.name, node))
}

pub(super) fn descriptor(node: u64) -> Option<&'static str> {
    service(node).map(|service| service.descriptor)
}

fn words(service: &Absent, code: u32) -> Option<&'static [i32]> {
    service
        .answers
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, words)| *words)
}

pub(super) fn known(node: u64, code: u32) -> bool {
    service(node).and_then(|entry| words(entry, code)).is_some()
}

/// `WifiServiceImpl` asks for the same permission as a wake lock.
fn needs_wake_lock(service: &Absent, code: u32) -> bool {
    service.name == "wifi" && matches!(code, ACQUIRE_WIFI_LOCK | RELEASE_WIFI_LOCK)
}

/// `RollbackManagerServiceImpl.enforceManageRollbacks`. r1 grants these
/// permissions only to the platform and to its verifier.
const ROLLBACK_CALLS: [&str; 3] = [
    "getAvailableRollbacks",
    "getRecentlyCommittedRollbacks",
    "commitRollback",
];

fn rollback_call(service: &Absent, code: u32) -> Option<&'static str> {
    if service.name != "rollback" {
        return None;
    }
    let index = usize::try_from(code.checked_sub(1)?).ok()?;
    ROLLBACK_CALLS.get(index).copied()
}

/// The arguments cannot change a constant, so they are not read.
pub(super) fn answer(wake_lock: bool, call: &Call<'_>, reply: &mut Writer) -> Result<(), Refusal> {
    // Transaction codes overlap. Check permissions and choose the reply
    // against the same entry, already recognized by the facade dispatcher.
    let Some(entry) = service(call.node) else {
        return Ok(());
    };
    if needs_wake_lock(entry, call.code) && !wake_lock {
        return Err(Refusal::Exception(
            EX_SECURITY,
            "Neither user nor process has WAKE_LOCK.".into(),
        ));
    }
    if let Some(name) = rollback_call(entry, call.code) {
        return Err(Refusal::Exception(
            EX_SECURITY,
            format!(
                "{name} requires android.permission.MANAGE_ROLLBACKS or \
                 android.permission.TEST_MANAGE_ROLLBACKS"
            ),
        ));
    }
    for word in words(entry, call.code).unwrap_or_default() {
        reply.i32(*word);
    }
    if call.code == WIFI_INFO && entry.name == "wifi" {
        no_connection(reply);
    }
    Ok(())
}

/// `new WifiInfo()`, which r1 returns while Wi-Fi is off.
fn no_connection(reply: &mut Writer) {
    // Network, RSSI, three link speeds and the frequency.
    for value in [-1, -127, -1, 0, 0, -1] {
        reply.i32(value);
    }
    // No address and no SSID, then the BSSID and the constant MAC address.
    reply.i32(0).i32(0).i32(NULL);
    reply.string("02:00:00:00:00:00");
    // Six flags, the score, and usable.
    for value in [0, 0, 0, 0, 0, 0, 0, 1] {
        reply.i32(value);
    }
    // Four packet counters, each with its rate.
    for _ in 0..8 {
        reply.i64(0);
    }
    reply.string("UNINITIALIZED").i32(0);
    // Requesting package, FQDN and provider.
    reply.i32(NULL).i32(NULL).i32(NULL);
    // Standard and the fastest links, the Passpoint id, the subscription, no
    // information elements, not primary, the security type and restricted.
    reply.i32(0).i32(0).i32(0).i32(NULL);
    for value in [-1, -1, 0, -1, 0] {
        reply.i32(value);
    }
    // Network key, MLD address, MLO link id, links, mapping and vendor data.
    reply.i32(NULL).i32(NULL);
    for value in [-1, 0, 0, 0] {
        reply.i32(value);
    }
}
