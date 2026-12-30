//! What `requestPermissions` asks the user, as the Android 15 r1
//! PermissionController decides it: `PermissionMapping` for the groups,
//! `GrantPermissionsViewModel` and the `GrantBehavior` of each group for what
//! needs a prompt. One prompt covers one group.
use crate::core::constants::android::permission as permission_names;
use super::{AppState, Permissions, decisions::Decision, decisions::Decisions, package_name};

pub(super) const S: i32 = 31;
pub(super) const T: i32 = 33;
const U: i32 = 34;
pub(super) use crate::core::constants::android::permission::SCHEDULE_EXACT_ALARM as EXACT_ALARM;
pub(crate) use crate::core::constants::android::permission::MANAGE_EXTERNAL_STORAGE as ALL_FILES;
pub(crate) use crate::core::constants::android::permission::REQUEST_INSTALL_PACKAGES as INSTALL_PACKAGES;
/// What an app declares to be eligible for the store role (ADR 117).
pub(crate) use crate::core::constants::android::permission::INSTALL_PACKAGES as STORE;
pub(crate) use crate::core::constants::android::permission::REQUEST_IGNORE_BATTERY_OPTIMIZATIONS as BATTERY_OPTIMIZATIONS;
use crate::core::constants::android::permission::ACCESS_COARSE_LOCATION as COARSE;
use crate::core::constants::android::permission::ACCESS_FINE_LOCATION as FINE;

/// One question to the user and the permissions its answer covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Prompt {
    /// Completes "Permitir que o app …?".
    pub(crate) purpose: String,
    pub(crate) permissions: Vec<String>,
}

impl Prompt {
    /// Aether has something behind this permission. The prompt says so when
    /// it does not.
    pub(crate) fn delivered(&self) -> bool {
        (self.permissions.iter()).any(|name| name == permission_names::POST_NOTIFICATIONS)
    }
}

/// The group of a platform permission and what it lets the app do.
fn group(permission: &str) -> Option<(&'static str, &'static str)> {
    let Some(name) = permission.strip_prefix("android.permission.") else {
        return (permission == "com.android.voicemail.permission.ADD_VOICEMAIL")
            .then_some(("phone", "faça e gerencie chamadas"));
    };
    Some(match name {
        "READ_CONTACTS" | "WRITE_CONTACTS" | "GET_ACCOUNTS" => ("contacts", "acesse seus contatos"),
        "READ_CALENDAR" | "WRITE_CALENDAR" => ("calendar", "acesse sua agenda"),
        "SEND_SMS"
        | "RECEIVE_SMS"
        | "READ_SMS"
        | "RECEIVE_MMS"
        | "RECEIVE_WAP_PUSH"
        | "READ_CELL_BROADCASTS" => ("sms", "envie e veja mensagens SMS"),
        "READ_EXTERNAL_STORAGE" | "WRITE_EXTERNAL_STORAGE" => ("storage", "acesse arquivos"),
        "READ_MEDIA_AUDIO" => ("aural", "acesse músicas e áudio"),
        "READ_MEDIA_IMAGES"
        | "READ_MEDIA_VIDEO"
        | "ACCESS_MEDIA_LOCATION"
        | "READ_MEDIA_VISUAL_USER_SELECTED" => ("visual", "acesse fotos e vídeos"),
        "ACCESS_FINE_LOCATION" | "ACCESS_COARSE_LOCATION" | "ACCESS_BACKGROUND_LOCATION" => {
            ("location", "acesse a localização deste Mac")
        }
        "BLUETOOTH_ADVERTISE"
        | "BLUETOOTH_CONNECT"
        | "BLUETOOTH_SCAN"
        | "UWB_RANGING"
        | "NEARBY_WIFI_DEVICES" => (
            "nearby",
            "encontre dispositivos próximos e se conecte a eles",
        ),
        "READ_CALL_LOG" | "WRITE_CALL_LOG" | "PROCESS_OUTGOING_CALLS" => {
            ("calls", "acesse o registro de chamadas")
        }
        "READ_PHONE_STATE" | "READ_PHONE_NUMBERS" | "CALL_PHONE" | "USE_SIP"
        | "ANSWER_PHONE_CALLS" | "ACCEPT_HANDOVER" => ("phone", "faça e gerencie chamadas"),
        "RECORD_AUDIO" | "RECORD_BACKGROUND_AUDIO" => ("microphone", "grave áudio"),
        "ACTIVITY_RECOGNITION" => ("activity", "acesse sua atividade física"),
        "CAMERA" | "BACKGROUND_CAMERA" => ("camera", "tire fotos e grave vídeos"),
        "BODY_SENSORS" | "BODY_SENSORS_BACKGROUND" => ("sensors", "acesse sensores corporais"),
        "POST_NOTIFICATIONS" => ("notifications", "envie notificações"),
        _ => return None,
    })
}

/// Granted apart from the rest of its group. r1 sends the user to the
/// settings for these, and never asks for them in a prompt of the app.
fn background(permission: &str) -> bool {
    matches!(
        permission,
        permission_names::ACCESS_BACKGROUND_LOCATION
            | permission_names::BODY_SENSORS_BACKGROUND
            | permission_names::BACKGROUND_CAMERA
            | permission_names::RECORD_BACKGROUND_AUDIO
    )
}

/// Access to chosen items, or to more about items already allowed. Neither
/// one means that the group is allowed.
fn partial(permission: &str) -> bool {
    matches!(
        permission,
        permission_names::READ_MEDIA_VISUAL_USER_SELECTED
            | permission_names::ACCESS_MEDIA_LOCATION
    )
}

impl AppState {
    /// A permission of no platform group is a group of its own. Below T the
    /// storage and the media groups are one.
    fn group<'a>(&self, permission: &'a str) -> &'a str {
        match group(permission) {
            Some(("aural" | "visual", _)) if self.target_sdk < T => "storage",
            Some((key, _)) => key,
            None => permission,
        }
    }

    fn members(&self, key: &str) -> Vec<&String> {
        (self.runtime.iter())
            .filter(|name| self.group(name) == key && !background(name))
            .collect()
    }

    fn group_granted(&self, key: &str, names: &[&String], members: &[&String]) -> bool {
        if key == "location" && self.target_sdk >= S && names.iter().any(|name| *name == FINE) {
            return self.granted.contains(FINE);
        }
        members
            .iter()
            .any(|name| self.granted.contains(*name) && !partial(name))
    }
}

impl Permissions {
    /// The prompts a request needs, in the order the app named the groups.
    /// What a granted group already covers is granted here, as r1 does, and
    /// returned to be recorded.
    pub(crate) fn plan(&mut self, app_id: u32, names: &[String]) -> (Vec<Prompt>, Vec<String>) {
        let (mut prompts, mut extended) = (Vec::new(), Vec::new());
        let Some(app) = self.apps.get_mut(&app_id) else {
            return (prompts, extended);
        };
        // Neither granted already, nor outside the requests of the APK.
        let open: Vec<&String> = (names.iter())
            .filter(|name| app.runtime.contains(*name) && !app.granted.contains(*name))
            .filter(|name| !background(name))
            .collect();
        let mut seen: Vec<&str> = Vec::new();
        for name in &open {
            let key = app.group(name);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let asked: Vec<&String> = (open.iter().copied())
                .filter(|other| app.group(other) == key)
                .collect();
            // Fixed refusals and existing grants concern the same foreground
            // members. Own their names only if the storage prompt needs them.
            let members = app.members(key);
            if members
                .iter()
                .any(|member| app.denied.get(*member) == Some(&true))
            {
                continue; // Fixed by the user.
            }
            if app.group_granted(key, &asked, &members) {
                app.granted.extend(asked.iter().map(|name| (*name).clone()));
                for name in asked {
                    app.denied.remove(name);
                    extended.push(name.clone());
                }
                continue;
            }
            let refused = match key {
                // Media permissions replace it from T on.
                "storage" => app.target_sdk >= T,
                "visual" => {
                    let selected = permission_names::READ_MEDIA_VISUAL_USER_SELECTED;
                    let picker = app.target_sdk >= U || app.runtime.contains(selected);
                    asked.iter().all(|name| partial(name)) && picker
                }
                "location" => {
                    app.target_sdk >= S
                        && asked.iter().any(|name| *name == FINE)
                        && !names.iter().any(|name| name == COARSE)
                }
                _ => false,
            };
            if refused || !package_name(name) {
                continue;
            }
            // Below T the media permissions come from splitting this one.
            let covered = if key == "storage" { members } else { asked };
            prompts.push(Prompt {
                purpose: group(name).map_or_else(
                    || format!("use a permissão {name}"),
                    |(_, purpose)| purpose.to_owned(),
                ),
                permissions: covered.into_iter().cloned().collect(),
            });
        }
        (prompts, extended)
    }

    /// The user answered a prompt. A second refusal is final.
    pub(crate) fn answer(&mut self, app_id: u32, prompt: &Prompt, allow: bool) -> Decision {
        let Some(app) = self.apps.get_mut(&app_id) else {
            return Decision::Deny;
        };
        if allow {
            for name in &prompt.permissions {
                app.denied.remove(name);
                app.granted.insert(name.clone());
            }
            return Decision::Allow;
        }
        let again = (prompt.permissions.iter()).any(|name| app.denied.contains_key(name));
        for name in &prompt.permissions {
            app.denied.insert(name.clone(), again);
        }
        if again {
            Decision::Deny
        } else {
            Decision::DenyOnce
        }
    }

    /// `PermissionService.shouldShowRequestPermissionRationale`: refused once
    /// and still open to another request.
    pub(crate) fn rationale(&self, app_id: u32, permission: &str) -> bool {
        self.apps.get(&app_id).is_some_and(|app| {
            !app.granted.contains(permission) && app.denied.get(permission) == Some(&false)
        })
    }

    /// Whether a recorded choice could still change the answer.
    pub(crate) fn undecided(&self, app_id: u32, permission: &str) -> bool {
        self.apps.get(&app_id).is_some_and(|app| {
            app.runtime.contains(permission) && !app.granted.contains(permission)
        })
    }

    /// `AlarmManagerService.hasScheduleExactAlarmInternal`.
    pub(crate) fn exact_alarms(&self, app_id: u32) -> Option<bool> {
        self.apps.get(&app_id)?.exact_alarms
    }

    /// `PackageManager.canRequestPackageInstalls` (special access, off by default).
    pub(crate) fn install_packages(&self, app_id: u32) -> Option<bool> {
        self.apps.get(&app_id)?.install_packages
    }

    /// The user made this app a store (ADR 117).
    pub(crate) fn store(&self, app_id: u32) -> bool {
        (self.apps.get(&app_id)).is_some_and(|app| app.store == Some(true))
    }

    /// Whether the app may ask the user to install another one, as a source
    /// that the user allowed or as a store. `None` when it declares neither.
    pub(crate) fn may_offer_installs(&self, app_id: u32) -> Option<bool> {
        let app = self.apps.get(&app_id)?;
        match (app.install_packages, app.store) {
            (None, None) => None,
            (source, store) => Some(source == Some(true) || store == Some(true)),
        }
    }

    /// `PowerManager.isIgnoringBatteryOptimizations` (special access, off by default).
    pub(crate) fn battery_optimization(&self, app_id: u32) -> Option<bool> {
        self.apps.get(&app_id)?.battery_optimization
    }

    /// `Environment.isExternalStorageManager`.
    pub(crate) fn all_files(&self, app_id: u32) -> bool {
        (self.apps.get(&app_id)).is_some_and(|app| app.all_files == Some(Some(true)))
    }

    /// Whether the app asks for all files and does not have them.
    pub(crate) fn may_open_all_files(&self, app_id: u32) -> bool {
        (self.apps.get(&app_id)).is_some_and(|app| app.all_files == Some(Some(false)))
    }

    /// The user allowed it with the app open, and the process already reaches
    /// the storage.
    pub(crate) fn open_all_files(&mut self, app_id: u32) {
        if let Some(all) = (self.apps.get_mut(&app_id)).and_then(|app| app.all_files.as_mut()) {
            *all = Some(true);
        }
    }

    /// Take the choices recorded so far, among the runtime permissions the
    /// app requests. A choice never reaches another kind of permission, and a
    /// grant of this session stays: r1 ends the process to take one away.
    /// Returns how many runtime permissions are allowed.
    pub(crate) fn apply(&mut self, app_id: u32, choices: &Decisions) -> std::io::Result<usize> {
        let Some(app) = self.apps.get_mut(&app_id) else {
            return Err(super::unsupported(format!("choices for app id {app_id}")));
        };
        app.denied.clear();
        let mut allowed = 0;
        for name in &app.runtime {
            match choices.get(name) {
                Some(Decision::Allow) => {
                    allowed += 1;
                    app.granted.insert(name.clone());
                }
                Some(refused) if !app.granted.contains(name) => {
                    app.denied.insert(name.clone(), refused == Decision::Deny);
                }
                _ => {}
            }
        }
        if let Some(exact) = &mut app.exact_alarms {
            match choices.get(EXACT_ALARM) {
                Some(Decision::Allow) => *exact = true,
                // On by default below T.
                Some(_) if app.target_sdk < T => *exact = false,
                _ => {}
            }
        }
        if let Some(all) = &mut app.all_files {
            all.get_or_insert(choices.get(ALL_FILES) == Some(Decision::Allow));
        }
        if let Some(install) = &mut app.install_packages {
            *install = choices.get(INSTALL_PACKAGES) == Some(Decision::Allow);
        }
        if let Some(store) = &mut app.store {
            *store = choices.get(STORE) == Some(Decision::Allow);
        }
        if let Some(exempt) = &mut app.battery_optimization {
            *exempt = choices.get(BATTERY_OPTIMIZATIONS) == Some(Decision::Allow);
        }
        Ok(allowed)
    }
}
