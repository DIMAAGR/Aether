//! SettingsProvider invariants for an existing private Android user.
//! A launch cannot replace any byte. Setup permits only pinned system defaults.
use super::binary_xml::{Attributes, Records, named_records};
use crate::core::constants::android::identity::PLATFORM_PACKAGE;
use std::io;
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const SCHEDULE: &[u8] = b"snoozed_schedule_condition_provider";
const DEFAULTS: [(&[u8], Option<&[u8]>); 8] = [
    (b"default_device_input_method", None),
    (b"default_input_method", Some(b"")),
    (b"input_methods_subtype_history", None),
    (b"selected_input_method_subtype", Some(b"-1")),
    (b"selected_spell_checker", Some(b"")),
    (b"selected_spell_checker_subtype", Some(b"0")),
    (b"trust_agents_initialized", Some(b"1")),
    (b"zen_settings_updated", Some(b"1")),
];

/// Names only, never values. A guest-chosen name enters the diagnostic only
/// when it is a short lowercase identifier.
fn shown(name: &[u8]) -> &str {
    if !name.is_empty()
        && name.len() <= 64
        && name
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
    {
        std::str::from_utf8(name).unwrap_or("<unnamed>")
    } else {
        "<unnamed>"
    }
}

fn refused(reason: &str, name: &[u8]) -> io::Error {
    io::Error::new(INVALID, format!("user setting {}: {reason}", shown(name)))
}

/// The names of the rows that differ, never their values. Bytes that differ
/// with identical rows are reported as the file layout.
fn changed_names(before: &[u8], current: &[u8]) -> io::Result<String> {
    let (before, after) = (secure(before)?, secure(current)?);
    let mut names: Vec<_> = before
        .iter()
        .filter_map(|(&name, row)| (after.get(name) != Some(row)).then(|| shown(name)))
        .chain(
            after
                .keys()
                .filter(|name| !before.contains_key(*name))
                .map(|name| shown(name)),
        )
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(if names.is_empty() {
        "<layout>".into()
    } else {
        names.join(",")
    })
}

fn field<'a>(row: &Attributes<'a>, key: &[u8]) -> Option<(u8, &'a [u8])> {
    row.get(key).copied()
}

pub(crate) fn audio(bytes: &[u8]) -> io::Result<()> {
    let records = named_records(bytes, b"setting", None)?;
    let mut count = 0;
    for (&name, row) in records
        .iter()
        .filter(|(name, _)| name.starts_with(b"volume_music"))
    {
        count += 1;
        let expected: &[u8] = match name {
            b"volume_music" => b"5",
            b"volume_music_usb_headset" => b"3",
            b"volume_music_ble_broadcast"
            | b"volume_music_bt_a2dp_hp"
            | b"volume_music_bt_a2dp"
            | b"volume_music_ble_headset" => b"2",
            _ => return Err(INVALID.into()),
        };
        if field(row, b"package") != Some((2, PLATFORM_PACKAGE.as_bytes()))
            || field(row, b"value") != Some((2, expected))
        {
            return Err(INVALID.into());
        }
    }
    if !matches!(count, 1 | 6) || !records.contains_key(b"volume_music".as_slice()) {
        return Err(INVALID.into());
    }
    Ok(())
}

fn secure(bytes: &[u8]) -> io::Result<Records<'_>> {
    let records = named_records(bytes, b"setting", None)?;
    if !records.contains_key(b"android_id".as_slice()) {
        return Err(INVALID.into());
    }
    Ok(records)
}

fn validate_default(row: &Attributes<'_>, value: Option<&[u8]>) -> io::Result<()> {
    if field(row, b"package") != Some((2, PLATFORM_PACKAGE.as_bytes()))
        || !field(row, b"id")
            .is_some_and(|(_, id)| !id.is_empty() && id.iter().all(u8::is_ascii_digit))
        || field(row, b"value") != value.map(|v| (2, v))
        || field(row, b"defaultValue") != value.map(|v| (2, v))
        || field(row, b"defaultSysSet") != value.map(|_| (12, b"".as_slice()))
        || field(row, b"preserve_in_restore").is_some_and(|flag| flag != (12, b""))
        || row.keys().any(|key| {
            !matches!(
                *key,
                b"name"
                    | b"id"
                    | b"package"
                    | b"value"
                    | b"defaultValue"
                    | b"defaultSysSet"
                    | b"preserve_in_restore"
            )
        })
    {
        return Err(INVALID.into());
    }
    Ok(())
}

fn provision(before: &Records<'_>, after: &Records<'_>, trace: &str) -> io::Result<Vec<String>> {
    if let Some(name) = before.keys().find(|key| !after.contains_key(*key)) {
        return Err(refused("removed", name));
    }
    if let Some((name, _)) = DEFAULTS.iter().find(|(name, _)| !after.contains_key(name)) {
        return Err(refused("default missing", name));
    }
    let mut changes = Vec::new();
    for (&name, row) in after {
        let old = before.get(name);
        if let Some((_, value)) = DEFAULTS.iter().find(|(k, _)| *k == name) {
            validate_default(row, *value).map_err(|_| refused("default differs", name))?;
        } else if name == SCHEDULE && old.is_none() {
            validate_default(row, Some(b"")).map_err(|_| refused("default differs", name))?;
            let id = field(row, b"id");
            if row.len() != 6
                || !matches!(id, Some((2, _)))
                || after
                    .iter()
                    .any(|(key, other)| *key != name && field(other, b"id") == id)
                || !trace.lines().any(|line| {
                    line.contains(
                        "ConditionProviders.SCP: notifyCondition condition://android/schedule?",
                    ) && line.ends_with(" STATE_FALSE reason=!meetsSchedule")
                })
            {
                return Err(refused("schedule not proven", name));
            }
        } else if old.is_none() {
            return Err(refused("added", name));
        } else {
            if old != Some(row) {
                return Err(refused("changed", name));
            }
            continue;
        }
        if old != Some(row) {
            // Only pinned names and known field labels can enter the trace.
            let mut labels: Vec<_> = [
                "defaultSysSet",
                "defaultValue",
                "id",
                "name",
                "package",
                "preserve_in_restore",
                "value",
            ]
            .into_iter()
            .filter(|k| old.and_then(|v| field(v, k.as_bytes())) != field(row, k.as_bytes()))
            .collect();
            labels.sort_unstable();
            changes.push(format!(
                "user.settings.{}.{}",
                std::str::from_utf8(name).map_err(|_| INVALID)?,
                labels.join(",")
            ));
        }
    }
    Ok(changes)
}

pub(crate) struct Previous(Vec<u8>);
impl Previous {
    pub(crate) fn capture(bytes: Vec<u8>) -> io::Result<Self> {
        secure(&bytes)?;
        Ok(Self(bytes))
    }
    pub(crate) fn verify(
        &self,
        current: &[u8],
        setup: bool,
        trace: &str,
    ) -> io::Result<Vec<String>> {
        if trace.contains("SettingsProvider: Generated and saved new ANDROID_ID") {
            return Err(INVALID.into());
        }
        if setup {
            let before = secure(&self.0)?;
            if current == self.0 {
                // Stable bytes still have to contain every required default.
                return provision(&before, &before, trace);
            }
            return provision(&before, &secure(current)?, trace);
        }
        if current != self.0 {
            return Err(io::Error::other(format!(
                "SettingsProvider changed secure settings: {}",
                changed_names(&self.0, current)?
            )));
        }
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &'static [u8], value: Option<&'static [u8]>) -> Attributes<'static> {
        let mut row: Attributes = Attributes::new();
        row.insert(b"name", (2, name));
        row.insert(b"id", (2, b"10"));
        row.insert(b"package", (2, b"android"));
        if let Some(v) = value {
            row.insert(b"value", (2, v));
            row.insert(b"defaultValue", (2, v));
            row.insert(b"defaultSysSet", (12, b""));
        }
        row
    }

    #[test]
    fn setup_requires_unchanged_identity_and_proven_schedule() {
        let mut old = Records::new();
        old.insert(b"android_id", record(b"android_id", Some(b"opaque")));
        let mut new = old.clone();
        for (key, value) in DEFAULTS {
            new.insert(key, record(key, value));
        }
        let changes = provision(&old, &new, "").unwrap();
        assert_eq!(changes.len(), 8);
        assert!(!changes.join("").contains("opaque"));
        let valid = new.clone();
        new.insert(b"android_id", record(b"android_id", Some(b"other")));
        assert!(provision(&old, &new, "").is_err());
        let mut new = valid;
        new.insert(SCHEDULE, record(SCHEDULE, Some(b"")));
        let trace = "ConditionProviders.SCP: notifyCondition condition://android/schedule?x STATE_FALSE reason=!meetsSchedule";
        assert!(provision(&old, &new, trace).is_err());
        new.get_mut(SCHEDULE).unwrap().insert(b"id", (2, b"11"));
        assert!(provision(&old, &new, "").is_err());
        assert_eq!(provision(&old, &new, trace).unwrap().len(), 9);
        new.get_mut(SCHEDULE)
            .unwrap()
            .insert(b"valueBase64", (2, b"x"));
        assert!(provision(&old, &new, trace).is_err());
    }

    #[test]
    fn refusal_names_the_setting_without_its_value() {
        let mut old = Records::new();
        old.insert(b"android_id", record(b"android_id", Some(b"opaque")));
        let mut new = old.clone();
        for (key, value) in DEFAULTS {
            new.insert(key, record(key, value));
        }
        new.insert(b"late_secret", record(b"late_secret", Some(b"hidden")));
        let error = provision(&old, &new, "").unwrap_err();
        assert_eq!(error.kind(), INVALID);
        assert_eq!(error.to_string(), "user setting late_secret: added");
        new.remove(b"late_secret".as_slice());
        new.insert(b"Bad Name", record(b"Bad Name", Some(b"hidden")));
        let error = provision(&old, &new, "").unwrap_err().to_string();
        assert_eq!(error, "user setting <unnamed>: added");
        new.remove(b"Bad Name".as_slice());
        new.insert(b"android_id", record(b"android_id", Some(b"other")));
        let error = provision(&old, &new, "").unwrap_err().to_string();
        assert_eq!(error, "user setting android_id: changed");
        assert!(!error.contains("other") && !error.contains("opaque"));
        new.remove(b"android_id".as_slice());
        assert_eq!(
            provision(&old, &new, "").unwrap_err().to_string(),
            "user setting android_id: removed"
        );
    }

    #[test]
    fn volume_requires_a_pinned_profile() {
        let mut data = b"ABX\0\x32\xff\xff\0\x07setting\x2f\xff\xff\0\x04name\0\x0cvolume_music\x2f\xff\xff\0\x07package\0\x07android\x2f\xff\xff\0\x05value\0\x015\x33\0\0".to_vec();
        audio(&data).unwrap();
        let value = data.len() - 4;
        data[value] = b'4';
        assert!(audio(&data).is_err());
        assert!(Previous::capture(data).is_err());
    }

    #[test]
    fn reopening_requires_whole_file_equality() {
        let input = b"ABX\0\x32\xff\xff\0\x07setting\x2f\xff\xff\0\x04name\0\x0aandroid_id\x33\0\0";
        let previous = Previous::capture(input.to_vec()).unwrap();
        previous.verify(input, false, "").unwrap();
        assert!(previous.verify(input, true, "").is_err());
        assert!(
            previous
                .verify(&[input.as_slice(), b"\x11"].concat(), false, "")
                .is_err()
        );
        assert!(
            previous
                .verify(
                    input,
                    false,
                    "SettingsProvider: Generated and saved new ANDROID_ID"
                )
                .is_err()
        );
        // A refusal names the rows that changed, never their values.
        let added = [
            input.as_slice(),
            b"\x32\0\0\x2f\0\x01\0\x09added_key\x2f\xff\xff\0\x05value\0\x06secret\x33\0\0",
        ]
        .concat();
        let error = previous.verify(&added, false, "").unwrap_err().to_string();
        assert_eq!(error, "SettingsProvider changed secure settings: added_key");
        assert!(!error.contains("secret"));
    }
}
