//! Bounded Zygote command framing and review of the complete launch tuple.
use std::io::{self, BufRead, Read};

pub(super) const MAX_BYTES: usize = 32768; // ZygoteCommandBuffer
pub(super) const INSTRUCTION_SET: &str = "--instruction-set=arm64";

pub(super) fn command(input: &mut impl BufRead) -> io::Result<Option<Vec<String>>> {
    let mut input = input.take(MAX_BYTES as u64);
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let count = line
        .strip_suffix('\n')
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (1..MAX_BYTES / 2).contains(n))
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut args = Vec::new();
    for _ in 0..count {
        let mut arg = String::new();
        input.read_line(&mut arg)?;
        if arg.pop() != Some('\n') || arg.contains(['\r', '\0']) || input.limit() == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        args.push(arg);
    }
    Ok(Some(args))
}

// Fixed launch profiles. No wrapper, custom class, child zygote,
// additional groups, debugging flags or host path can be requested.
//
// The runtime flags and seinfo are what r1 ProcessList asks with the
// platform compat config the image ships (AET-170): GWP-ASan at
// `GWP_ASAN_LEVEL_LOTTERY` for a system app and `GWP_ASAN_LEVEL_DEFAULT` for
// a user app, since the `GWP_ASAN` change is disabled, and the app's own
// target SDK in the seinfo, since `SELINUX_LATEST_CHANGES` is too. Without
// the config, every disabled change applied: `ALWAYS` and 10000.
pub(super) const SYSTEM_UI: &[&str] = &[
    "--runtime-args",
    "--setuid=1000",
    "--setgid=1000",
    "--runtime-flags=18941952",
    "--mount-external-installer",
    "--target-sdk-version=35",
    "--setgroups=1000,9997,1079,1077",
    "--nice-name=android:ui",
    "--seinfo=platform:privapp:targetSdkVersion=35:partition=system:complete",
    "--app-data-dir=/data/system",
    "--package-name=android",
    "--is-top-app",
];

pub(super) const PROBE: &[&str] = &[
    "--runtime-args",
    "--setuid=10009",
    "--setgid=10009",
    "--runtime-flags=23144448",
    "--mount-external-default",
    "--target-sdk-version=35",
    "--setgroups=50009,20009,9997",
    "--nice-name=dev.aether.activityprobe",
    "--seinfo=default:targetSdkVersion=35:complete",
    "--app-data-dir=/data/user/0/dev.aether.activityprobe",
    "--package-name=dev.aether.activityprobe",
    "--is-top-app",
];

pub(super) const HOME: &[&str] = &[
    "--runtime-args",
    "--setuid=10010",
    "--setgid=10010",
    "--runtime-flags=23144448",
    "--mount-external-default",
    "--target-sdk-version=35",
    "--setgroups=50010,20010,9997",
    "--nice-name=dev.aether.home",
    "--seinfo=default:targetSdkVersion=35:complete",
    "--app-data-dir=/data/user/0/dev.aether.home",
    "--package-name=dev.aether.home",
    "--is-top-app",
];

pub(super) fn probe(args: &[String]) -> Option<[u64; 4]> {
    let [head @ .., map, bind, class, seq] = args else {
        return None;
    };
    // Android 15 ProcessList passes --instruction-set only for an app with a
    // primary ABI, that is, with native code. It follows --seinfo. The only
    // ABI this worker announces is arm64-v8a, so arm64 is the only value.
    let native = head.len() == PROBE.len() + 1 && head[9] == INSTRUCTION_SET;
    if head.len() != PROBE.len() + usize::from(native) {
        return None;
    }
    let (front, rest) = head.split_at(9);
    // The full package tuple must match. Only the supervisor with the
    // corresponding pinned APK may consume the distinct visual launch tag.
    let visual = super::super::admission::AdmittedApp::all().find(|app| {
        front.iter()
            .chain(&rest[usize::from(native)..])
            .zip(PROBE)
            .all(|(given, expected)| {
                if let Some(prefix) = expected.strip_suffix("dev.aether.activityprobe") {
                    given.strip_prefix(prefix) == Some(app.package())
                } else if expected.starts_with("--target-sdk-version=") {
                    // ProcessList passes the manifest's targetSdkVersion, the
                    // one the reviewed row pins (35 for the SDK fixtures).
                    *given == format!("--target-sdk-version={}", app.target_sdk())
                } else if expected.starts_with("--seinfo=") {
                    // SELinuxMMAC writes the same target SDK into the seinfo.
                    *given
                        == format!(
                            "--seinfo=default:targetSdkVersion={}:complete",
                            app.target_sdk()
                        )
                } else {
                    given == expected
                }
            })
    });
    if (head != PROBE && head != HOME && visual.is_none())
        || native && visual.is_none()
        || bind != "--bind-mount-data-dirs"
        || class != "android.app.ActivityThread"
    {
        return None;
    }
    let seq = seq.strip_prefix("seq=")?;
    let sequence = seq.parse::<i64>().ok()?;
    let package = match visual {
        Some(app) => app.package(),
        None if head == HOME => "dev.aether.home",
        None => "dev.aether.activityprobe",
    };
    let field = map
        .strip_prefix("--pkg-data-info-map=")?
        .strip_prefix(package)?
        .strip_prefix(",null,")?;
    let inode = field.parse::<u64>().ok()?;
    // Parsing checked the remaining digits and range. The leading byte
    // excludes signs and zero padding without reformatting either field.
    if !matches!(seq.as_bytes().first(), Some(b'1'..=b'9'))
        || !matches!(field.as_bytes().first(), Some(b'1'..=b'9'))
    {
        return None;
    }
    // A zero second inode distinguishes both fixture tags from the three real system inodes.
    Some([
        sequence as u64,
        inode,
        0,
        visual.map_or(u64::from(head == HOME), |app| app.tag()),
    ])
}

/// Changes a platform compat config can disable: the image declares 272.
pub(super) const MAX_DISABLED_CHANGES: usize = 512;

/// The start request without r1 `--disabled-compat-changes`, which
/// ZygoteProcess passes just before the class once the image's compat config
/// disables a change for the app (AET-170). Only its form is checked: change
/// ids in increasing order, as `CompatConfig.getDisabledChanges` sorts them.
/// The list grants nothing; the app installs it from `bindApplication`.
pub(super) fn without_disabled_changes(args: &[String]) -> Option<Vec<String>> {
    const PREFIX: &str = "--disabled-compat-changes=";
    let Some(at) = args.len().checked_sub(3) else {
        return Some(args.to_vec());
    };
    let Some(list) = args[at].strip_prefix(PREFIX) else {
        return (!args.iter().any(|arg| arg.starts_with(PREFIX))).then(|| args.to_vec());
    };
    let mut last = 0u64;
    let mut count = 0;
    for id in list.split(',') {
        let value = id.parse::<u64>().ok()?;
        // parse accepts a leading plus and padding. Reject both without allocating.
        if value <= last || !matches!(id.as_bytes().first(), Some(b'1'..=b'9')) {
            return None;
        }
        last = value;
        count += 1;
    }
    if count > MAX_DISABLED_CHANGES || args[..at].iter().any(|arg| arg.starts_with(PREFIX)) {
        return None;
    }
    Some([&args[..at], &args[at + 1..]].concat())
}

pub(super) fn system_ui(args: &[String]) -> Option<[u64; 4]> {
    let [head @ .., data, class, seq] = args else {
        return None;
    };
    if head != SYSTEM_UI || class != "android.app.ActivityThread" {
        return None;
    }
    let mut request = [0; 4];
    let sequence = seq.strip_prefix("seq=")?.parse::<i64>().ok()?;
    if sequence <= 0 || *seq != format!("seq={sequence}") {
        return None;
    }
    request[0] = sequence as u64;
    let mut fields = data.strip_prefix("--pkg-data-info-map=")?.split(',');
    for (slot, name) in request[1..].iter_mut().zip([
        "android",
        "com.android.providers.settings",
        "com.android.location.fused",
    ]) {
        if fields.next()? != name || fields.next()? != "null" {
            return None;
        }
        *slot = fields.next()?.parse().ok()?;
        if *slot == 0 {
            return None;
        }
    }
    fields.next().is_none().then_some(request)
}
