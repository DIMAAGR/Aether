//! Label of an app's data, from `seapp_contexts`. Ported from libselinux
//! (`android_seapp.c`, public domain).

use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;

use std::{cmp::Reverse, io};

use crate::core::constants::android::identity::PER_USER_RANGE as USER_RANGE;
const FIRST_SDK_SANDBOX: u32 = 20_000;
const FIRST_ISOLATED: u32 = 90_000;
const SEINFO_LIMIT: usize = 256;

/// `file_contexts` label of app data, before the app's own type applies.
use crate::core::constants::android::storage::SYSTEM_DATA as APP_DATA;

/// System users `seapp_contexts` can name, from `android_filesystem_config.h`.
const SYSTEM_USERS: [(u32, &str); 9] = [
    (1000, "system"),
    (1001, "radio"),
    (1002, "bluetooth"),
    (1027, "nfc"),
    (1037, "shared_relro"),
    (1053, "webview_zygote"),
    (1068, "secure_element"),
    (1073, "network_stack"),
    (2000, "shell"),
];

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Level {
    #[default]
    None,
    App,
    User,
    All,
}

impl Level {
    fn label(self, data_type: &str, user: u32, app: u32, level: Option<&str>) -> String {
        let (app_low, app_high) = (app & 0xff, 256 + (app >> 8 & 0xff));
        let (user_low, user_high) = (512 + (user & 0xff), 768 + (user >> 8 & 0xff));
        match self {
            Self::None => format!("u:object_r:{data_type}:{}", level.unwrap_or("s0")),
            Self::App => format!("u:object_r:{data_type}:s0:c{app_low},c{app_high}"),
            Self::User => format!("u:object_r:{data_type}:s0:c{user_low},c{user_high}"),
            Self::All => {
                format!("u:object_r:{data_type}:s0:c{app_low},c{app_high},c{user_low},c{user_high}")
            }
        }
    }
}

/// What an entry requires of the app.
#[derive(Debug, Default, PartialEq)]
struct Selector {
    system_server: bool,
    ephemeral: Option<bool>,
    user: Option<String>,
    seinfo: Option<String>,
    name: Option<String>,
    privileged: Option<bool>,
    min_target_sdk: u32,
    run_as: bool,
    isolated_compute: bool,
    sandbox_audit: bool,
    sandbox_next: bool,
}

#[derive(Debug, Default)]
struct Entry {
    selector: Selector,
    data_type: Option<String>,
    level: Option<String>,
    level_from: Level,
}

/// A fixed string precedes a prefix, and a longer prefix precedes a shorter one.
fn rank(pattern: &Option<String>) -> usize {
    match pattern.as_deref() {
        None => 0,
        Some(pattern) if pattern.ends_with('*') => pattern.len(),
        Some(_) => usize::MAX,
    }
}

fn matches(pattern: &Option<String>, value: &str) -> bool {
    match pattern.as_deref() {
        None => true,
        Some(pattern) => match pattern.strip_suffix('*') {
            Some(prefix) => value
                .get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix)),
            None => value.eq_ignore_ascii_case(pattern),
        },
    }
}

impl Entry {
    fn parse(line: &str) -> Option<Self> {
        let flag = |value: &str| {
            if value.eq_ignore_ascii_case("true") {
                Some(true)
            } else if value.eq_ignore_ascii_case("false") {
                Some(false)
            } else {
                None
            }
        };
        fn once(slot: &mut Option<String>, value: &str) -> Option<()> {
            if value.is_empty() {
                return None;
            }
            slot.replace(value.to_owned()).is_none().then_some(())
        }
        let mut entry = Self::default();
        let mut domain = None;
        for token in line.split_ascii_whitespace() {
            let (key, value) = token.split_once('=')?;
            let selector = &mut entry.selector;
            let normalized;
            let key = if key.bytes().any(|byte| byte.is_ascii_uppercase()) {
                normalized = key.to_ascii_lowercase();
                normalized.as_str()
            } else {
                key
            };
            match key {
                "issystemserver" => selector.system_server = flag(value)?,
                "isephemeralapp" => selector.ephemeral = Some(flag(value)?),
                "user" => once(&mut selector.user, value)?,
                "seinfo" if !value.contains(':') => once(&mut selector.seinfo, value)?,
                "name" => once(&mut selector.name, value)?,
                "domain" => once(&mut domain, value)?,
                "type" => once(&mut entry.data_type, value)?,
                "level" => once(&mut entry.level, value)?,
                "levelfromuid" if entry.level_from == Level::None => {
                    entry.level_from = if flag(value)? {
                        Level::App
                    } else {
                        Level::None
                    }
                }
                "levelfrom" if entry.level_from == Level::None => {
                    entry.level_from = match value.to_ascii_lowercase().as_str() {
                        "none" => Level::None,
                        "app" => Level::App,
                        "user" => Level::User,
                        "all" => Level::All,
                        _ => return None,
                    }
                }
                "isprivapp" => selector.privileged = Some(flag(value)?),
                "mintargetsdkversion" => {
                    selector.min_target_sdk = value.parse::<i32>().ok()?.try_into().ok()?
                }
                "fromrunas" => selector.run_as = flag(value)?,
                "isisolatedcomputeapp" => selector.isolated_compute = flag(value)?,
                "issdksandboxaudit" => selector.sandbox_audit = flag(value)?,
                "issdksandboxnext" => selector.sandbox_next = flag(value)?,
                _ => return None,
            }
        }
        // A package name alone does not identify an app: anyone can claim it.
        let selector = &entry.selector;
        let insecure = selector.privileged != Some(true)
            && selector.name.is_some()
            && selector.seinfo.as_deref().is_none_or(|s| s == "default");
        (!insecure).then_some(entry)
    }
}

/// `seinfo` as PackageManager computes it: `base:field:field=value:complete`.
#[derive(Default)]
struct SeInfo<'a> {
    base: &'a str,
    privileged: bool,
    ephemeral: bool,
    isolated_compute: bool,
    sandbox_audit: bool,
    sandbox_next: bool,
    run_as: bool,
    target_sdk: u32,
}

impl<'a> SeInfo<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        if text.len() >= SEINFO_LIMIT {
            return None;
        }
        let mut fields = text.split(':').filter(|field| !field.is_empty());
        let mut info = Self {
            base: fields.next().unwrap_or_default(),
            ..Self::default()
        };
        for field in fields {
            match field.split_once('=') {
                Some(("targetSdkVersion", value)) => info.target_sdk = value.parse().ok()?,
                Some(("partition", _)) => {}
                None if field == "privapp" => info.privileged = true,
                None if field == "ephemeralapp" => info.ephemeral = true,
                None if field == "isolatedComputeApp" => info.isolated_compute = true,
                None if field == "isSdkSandboxAudit" => info.sandbox_audit = true,
                None if field == "isSdkSandboxNext" => info.sandbox_next = true,
                None if field == "fromRunAs" => info.run_as = true,
                None if field == "complete" => break,
                _ => return None,
            }
        }
        Some(info)
    }
}

pub(super) struct SeappContexts(Vec<Entry>);

impl SeappContexts {
    pub(super) fn parse(text: &str) -> io::Result<Self> {
        let mut entries: Vec<Entry> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = Entry::parse(line)
                .ok_or_else(|| invalid(format!("seapp_contexts line {}", index + 1)))?;
            if entries.iter().any(|other| other.selector == entry.selector) {
                return Err(invalid(format!(
                    "duplicate seapp_contexts line {}",
                    index + 1
                )));
            }
            entries.push(entry);
        }
        entries.sort_by_key(|Entry { selector: s, .. }| {
            Reverse((
                s.system_server,
                s.ephemeral.is_some(),
                rank(&s.user),
                s.seinfo.is_some(),
                rank(&s.name),
                s.privileged.is_some(),
                s.min_target_sdk,
                s.run_as,
            ))
        });
        Ok(Self(entries))
    }

    /// Label of the data directory of `package`, running as `uid`.
    pub(super) fn data_label(&self, uid: u32, seinfo: &str, package: &str) -> io::Result<String> {
        let refused = || invalid(format!("no data label for {package} uid {uid} ({seinfo})"));
        let info = SeInfo::parse(seinfo).ok_or_else(refused)?;
        let user = uid / USER_RANGE;
        let (name, app) = match uid % USER_RANGE {
            app @ ..FIRST_APP => SYSTEM_USERS
                .iter()
                .find(|(id, _)| *id == app)
                .map(|(_, name)| (*name, app))
                .ok_or_else(refused)?,
            app @ FIRST_APP..FIRST_SDK_SANDBOX => ("_app", app - FIRST_APP),
            app @ FIRST_SDK_SANDBOX..FIRST_ISOLATED => ("_sdksandbox", app - FIRST_SDK_SANDBOX),
            app => ("_isolated", app - FIRST_ISOLATED),
        };
        if app > 0xffff || user > 0xffff {
            return Err(refused());
        }
        let found = self.0.iter().find(
            |Entry {
                 selector: s,
                 data_type,
                 ..
             }| {
                !s.system_server
                    && s.ephemeral.is_none_or(|e| e == info.ephemeral)
                    && matches(&s.user, name)
                    && s.seinfo
                        .as_deref()
                        .is_none_or(|base| base.eq_ignore_ascii_case(info.base))
                    && matches(&s.name, package)
                    && s.privileged.is_none_or(|p| p == info.privileged)
                    && s.min_target_sdk <= info.target_sdk
                    && s.run_as == info.run_as
                    && s.isolated_compute == info.isolated_compute
                    && s.sandbox_audit == info.sandbox_audit
                    && s.sandbox_next == info.sandbox_next
                    && data_type.is_some()
            },
        );
        // Without a match upstream keeps the file_contexts label.
        let Some(entry) = found else {
            return Ok(APP_DATA.into());
        };
        let data_type = entry.data_type.as_deref().unwrap_or_default();
        Ok(entry
            .level_from
            .label(data_type, user, app, entry.level.as_deref()))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in super::super) const REFERENCE: &str =
        include_str!("../../../../tests/fixtures/installd/plat_seapp_contexts");

    #[test]
    fn labels_match_the_reference_android() {
        let contexts = SeappContexts::parse(REFERENCE).unwrap();
        let privileged = "default:privapp:targetSdkVersion=35:partition=system:complete";
        // Observed with ls -Z on the pinned reference image.
        for (uid, seinfo, package, label) in [
            (
                1000,
                "platform:privapp:targetSdkVersion=35:complete",
                "android",
                "system_app_data_file:s0",
            ),
            (
                2000,
                "platform:privapp:targetSdkVersion=35:complete",
                "com.android.shell",
                "shell_data_file:s0",
            ),
            (
                10189,
                privileged,
                "com.google.android.permissioncontroller",
                "privapp_data_file:s0:c189,c256,c512,c768",
            ),
            (
                10102,
                privileged,
                "com.google.android.packageinstaller",
                "privapp_data_file:s0:c512,c768",
            ),
        ] {
            assert_eq!(
                contexts.data_label(uid, seinfo, package).unwrap(),
                format!("u:object_r:{label}"),
                "{package}"
            );
        }
    }

    #[test]
    fn the_most_specific_entry_wins() {
        let contexts = SeappContexts::parse(REFERENCE).unwrap();
        let label = |uid, seinfo, package| contexts.data_label(uid, seinfo, package).unwrap();
        // Below API 28 the data of one app is not isolated by category.
        assert_eq!(
            label(10300, "default:targetSdkVersion=27:complete", "a.b"),
            "u:object_r:app_data_file:s0:c512,c768"
        );
        assert_eq!(
            label(10300, "default:targetSdkVersion=34:complete", "a.b"),
            "u:object_r:app_data_file:s0:c44,c257,c512,c768"
        );
        assert_eq!(
            label(1_010_300, "default:targetSdkVersion=34:complete", "a.b"),
            "u:object_r:app_data_file:s0:c44,c257,c522,c768"
        );
        // The platform name requires both the platform signature and privilege.
        assert_eq!(
            label(
                10005,
                "platform:privapp:targetSdkVersion=34:complete",
                "com.android.permissioncontroller"
            ),
            "u:object_r:privapp_data_file:s0:c5,c256,c512,c768"
        );
        assert_eq!(
            label(
                10005,
                "default:privapp:targetSdkVersion=34:complete",
                "com.android.permissioncontroller"
            ),
            "u:object_r:privapp_data_file:s0:c512,c768"
        );
        // Prefix entries.
        assert_eq!(
            label(
                10005,
                "default:privapp:targetSdkVersion=34:complete",
                "com.google.android.gms.unstable"
            ),
            "u:object_r:privapp_data_file:s0:c512,c768"
        );
        // No entry gives isolated processes a data type.
        assert_eq!(label(99_000, "default:complete", "a.b"), APP_DATA);
    }

    #[test]
    fn ambiguous_or_insecure_input_is_refused() {
        for text in [
            "user=_app type",
            "user=_app type=a type=b",
            "user=_app type=a surprise=b",
            "user=_app isPrivApp=maybe type=a",
            "user=_app minTargetSdkVersion=-1 type=a",
            "user=_app seinfo=a:b type=a",
            "user=_app levelFrom=some type=a",
            "user=_app name=a.b type=a",
            "user=_app seinfo=default name=a.b type=a",
            "user=_app type=a\nuser=_app type=b",
        ] {
            assert!(SeappContexts::parse(text).is_err(), "{text}");
        }
        let contexts = SeappContexts::parse(REFERENCE).unwrap();
        let long = "x".repeat(SEINFO_LIMIT);
        for (uid, seinfo) in [
            (1234, "platform:complete"),
            (10001, "default:targetSdkVersion=-1:complete"),
            (10001, "default:targetSdkVersion=x:complete"),
            (10001, "default:unknownField:complete"),
            (89_999, "default:complete"),
            (10001, long.as_str()),
        ] {
            assert!(
                contexts.data_label(uid, seinfo, "a.b").is_err(),
                "{uid} {seinfo}"
            );
        }
    }
}
