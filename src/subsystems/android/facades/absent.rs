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

const FALSE: &[i32] = &[0];
/// A null typed object, an empty array or an empty list.
const NOTHING: &[i32] = &[0];
const NULL_LIST: &[i32] = &[-1];
/// A `Bundle` that is present and has no entries.
const EMPTY_BUNDLE: &[i32] = &[1, 0];

const SERVICES: [Absent; 15] = [
    Absent {
        name: "account",
        descriptor: "android.accounts.IAccountManager",
        // Authenticator types, accounts by package, by type and by user,
        // and the listener that is added and removed.
        answers: &[
            (3, NOTHING),
            (4, NOTHING),
            (5, NOTHING),
            (6, NOTHING),
            (42, &[]),
            (43, &[]),
        ],
    },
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

fn words(node: u64, code: u32) -> Option<&'static [i32]> {
    let answers = service(node)?.answers;
    answers
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, words)| *words)
}

pub(super) fn known(node: u64, code: u32) -> bool {
    words(node, code).is_some()
}

/// The arguments cannot change a constant, so they are not read.
pub(super) fn answer(call: &Call<'_>, reply: &mut Writer) {
    for word in words(call.node, call.code).unwrap_or_default() {
        reply.i32(*word);
    }
}
