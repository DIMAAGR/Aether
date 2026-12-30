//! The QuickCore permission authority (AET-169 G7): the permission
//! registry, the grants the Android 15 r1 `PermissionManagerServiceImpl.
//! restorePermissionState` makes at install, and the check
//! `ActivityManager.checkComponentPermission` performs.
//!
//! Only what the reference decides for an admitted app is modelled: a
//! package that is not on a system partition, not signed with the platform
//! key and installed fresh for user 0. Runtime (`dangerous`) permissions are
//! requested at install and granted only by the user, through a recorded
//! choice or the answer to a prompt (`requests`, AET-182). A question the
//! authority cannot answer faithfully is an error, never a guessed grant or
//! denial.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]

use crate::core::constants::android::permission as permission_names;
use crate::core::constants::android::identity::{PER_USER_RANGE, PLATFORM_PACKAGE, SYSTEM_UID};
use std::sync::Arc;

use crate::subsystems::android::admission::package_name;
use crate::subsystems::android::package::{
    Manifest, app_info,
    permission_decl::{
        self, Definition, PROTECTION_DANGEROUS, PROTECTION_FLAG_PRIVILEGED,
        PROTECTION_FLAG_RUNTIME_ONLY, PROTECTION_INTERNAL, PROTECTION_NORMAL, PROTECTION_SIGNATURE,
    },
    system_config::{SplitPermission, SystemFeatures},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, ErrorKind},
};

pub(crate) mod decisions;
pub(crate) mod requests;

pub(crate) const PERMISSION_GRANTED: i32 = 0;
pub(crate) const PERMISSION_DENIED: i32 = -1;
use crate::core::constants::android::identity::ROOT_UID;
/// `Build.VERSION_CODES.M`, where runtime permissions start.
const M: i32 = 23;
// PackageInfo.REQUESTED_PERMISSION_*
const REQUESTED_REQUIRED: i32 = 1;
const REQUESTED_GRANTED: i32 = 2;
const REQUESTED_IMPLICIT: i32 = 4;
const NEVER_FOR_LOCATION: i32 = 0x1_0000;

/// `PermissionManagerServiceImpl.FULLER_PERMISSION_MAP`.
const FULLER: [(&str, &str); 2] = [
    (
        permission_names::ACCESS_COARSE_LOCATION,
        permission_names::ACCESS_FINE_LOCATION,
    ),
    (
        permission_names::INTERACT_ACROSS_USERS,
        permission_names::INTERACT_ACROSS_USERS_FULL,
    ),
];

fn unsupported(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, what.into())
}

/// `UserHandle.isIsolated`: isolated and app zygote isolated app IDs.
fn isolated(app_id: u32) -> bool {
    (90_000..=99_999).contains(&app_id)
}

#[derive(Clone, Default)]
struct AppState {
    package: String,
    /// Every request in the manifest, known or not, with its fixed
    /// `PackageInfo.requestedPermissionsFlags`.
    requested: Vec<(String, i32)>,
    granted: BTreeSet<String>,
    /// Requested runtime permissions. The ones the user allowed are also in
    /// `granted`.
    runtime: BTreeSet<String>,
    /// Refused by the user, and whether that is final (`USER_FIXED`).
    denied: BTreeMap<String, bool>,
    target_sdk: i32,
    /// `SCHEDULE_EXACT_ALARM` as the user sees it: a special access, never a
    /// granted permission. `None` when the app does not declare it.
    exact_alarms: Option<bool>,
    /// `MANAGE_EXTERNAL_STORAGE`, the other special access: whether the app
    /// asks for it and, once the session began, whether the user allows it.
    all_files: Option<Option<bool>>,
    /// `REQUEST_INSTALL_PACKAGES`: special access ("Instalar apps desconhecidos"),
    /// always off until the user explicitly allows it for this app.
    install_packages: Option<bool>,
    /// The store role (ADR 117) of an app that asks for `INSTALL_PACKAGES`.
    /// Off until the user gives it, and unknown outside the laboratory build.
    store: Option<bool>,
    /// `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`: special access ("Otimização de
    /// bateria"). The manifest permission itself is `normal`, while exemption
    /// from battery optimizations starts `false` until explicitly allowed.
    battery_optimization: Option<bool>,
}

#[derive(Clone, Default)]
pub(crate) struct Permissions {
    registry: Arc<BTreeMap<String, Definition>>,
    trees: Arc<BTreeMap<String, permission_decl::PermissionTree>>,
    apps: BTreeMap<u32, AppState>,
}

impl Permissions {
    /// The registry starts with the definitions of the platform package,
    /// the `framework-res.apk` manifest.
    pub(crate) fn new(platform: &Manifest) -> io::Result<Self> {
        if platform.package != PLATFORM_PACKAGE {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the platform manifest is not the android package",
            ));
        }
        let mut permissions = Self::default();
        permissions.register(permission_decl::definitions(platform)?);
        permissions.register_trees(permission_decl::permission_trees(platform)?);
        Ok(permissions)
    }

    /// Extend the initial registry from verified product manifests only,
    /// before computing any app grants. No app installation is implied.
    #[cfg(feature = "keystore")]
    pub(crate) fn register_image(&mut self, manifest: &Manifest) -> io::Result<()> {
        if !self.apps.is_empty() || manifest.package == PLATFORM_PACKAGE {
            return Err(ErrorKind::InvalidInput.into());
        }
        // AppIdPermissionPolicy keeps the first system owner in scan order.
        self.register(permission_decl::definitions(manifest)?);
        self.register_trees(permission_decl::permission_trees(manifest)?);
        Ok(())
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn definitions(&self) -> impl ExactSizeIterator<Item = &Definition> {
        self.registry.values()
    }

    pub(crate) fn definition(&self, name: &str) -> Option<&Definition> {
        self.registry.get(name)
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn permission_trees(
        &self,
    ) -> impl ExactSizeIterator<Item = &permission_decl::PermissionTree> {
        self.trees.values()
    }

    /// A definition never replaces one from another package, as r1 keeps
    /// the original owner.
    fn register(&mut self, definitions: Vec<Definition>) {
        if definitions.is_empty() {
            return;
        }
        let registry = Arc::make_mut(&mut self.registry);
        for definition in definitions {
            registry
                .entry(definition.name.clone())
                .or_insert(definition);
        }
    }

    fn register_trees(&mut self, trees: Vec<permission_decl::PermissionTree>) {
        if trees.is_empty() {
            return;
        }
        let map = Arc::make_mut(&mut self.trees);
        for tree in trees {
            map.entry(tree.name.clone()).or_insert(tree);
        }
    }

    /// `restorePermissionState` for a fresh install of an admitted app.
    pub(crate) fn install(
        &mut self,
        app_id: u32,
        manifest: &Manifest,
        features: Option<&SystemFeatures>,
        splits: impl FnOnce() -> io::Result<Vec<SplitPermission>>,
    ) -> io::Result<()> {
        if !(10_000..90_000).contains(&app_id) {
            return Err(unsupported(format!("app id {app_id}")));
        }
        if self.apps.contains_key(&app_id) {
            return Err(unsupported("a shared or reused app id"));
        }
        let target_sdk = app_info::target_sdk(manifest)?;
        if target_sdk < M {
            // Legacy runtime grants need the review-required flow.
            return Err(unsupported(format!("targetSdkVersion {target_sdk}")));
        }
        let requested = permission_decl::requested(manifest, target_sdk, features, splits)?;
        // Resolve against existing owners first. Publish neither definitions
        // nor grants if a later request is outside the supported profile.
        let definitions = permission_decl::definitions(manifest)?;
        let trees = permission_decl::permission_trees(manifest)?;
        let mut state = AppState {
            package: manifest.package.clone(),
            target_sdk,
            ..AppState::default()
        };
        for request in requested {
            let implicit = if request.implicit {
                REQUESTED_IMPLICIT
            } else {
                0
            };
            let flags = REQUESTED_REQUIRED | implicit | request.flags & NEVER_FOR_LOCATION;
            state.requested.push((request.name.clone(), flags));
            // An unknown permission is skipped, as r1 does.
            let Some(definition) = self
                .registry
                .get(&request.name)
                .or_else(|| definitions.iter().find(|d| d.name == request.name))
            else {
                continue;
            };
            let level = definition.protection_level;
            if level & PROTECTION_FLAG_RUNTIME_ONLY != 0 && target_sdk < M {
                continue;
            }
            let own = definition.package == manifest.package;
            match definition.base() {
                PROTECTION_NORMAL => {
                    if request.name == requests::BATTERY_OPTIMIZATIONS {
                        state.battery_optimization = Some(false);
                    }
                    state.granted.insert(request.name);
                }
                PROTECTION_DANGEROUS => {
                    state.runtime.insert(request.name);
                }
                PROTECTION_SIGNATURE | PROTECTION_INTERNAL
                    if definition.package == PLATFORM_PACKAGE =>
                {
                    // The app is not platform signed and holds no role,
                    // installer or other internal capacity. The user can
                    // still allow this one, which T made off by default.
                    if request.name == requests::EXACT_ALARM && target_sdk >= requests::S {
                        state.exact_alarms = Some(target_sdk < requests::T);
                    }
                    if request.name == requests::ALL_FILES {
                        state.all_files = Some(None);
                    }
                    if request.name == requests::INSTALL_PACKAGES {
                        state.install_packages = Some(false);
                    }
                    if request.name == requests::STORE {
                        state.store = Some(false);
                    }
                }
                PROTECTION_SIGNATURE if own && level & PROTECTION_FLAG_PRIVILEGED == 0 => {
                    state.granted.insert(request.name);
                }
                PROTECTION_SIGNATURE if own => {
                    // A privileged permission of a non-privileged app.
                }
                _ => {
                    return Err(unsupported(format!(
                        "{} defined by {} with protection {level:#x}",
                        request.name, definition.package
                    )));
                }
            }
        }
        self.register(definitions);
        self.register_trees(trees);
        self.apps.insert(app_id, state);
        Ok(())
    }

    /// `requestedPermissions` and their flags, as they stand now.
    pub(crate) fn requested(&self, app_id: u32) -> Vec<(String, i32)> {
        let Some(app) = self.apps.get(&app_id) else {
            return Vec::new();
        };
        let mut requested = app.requested.clone();
        for (name, flags) in &mut requested {
            if app.granted.contains(name) {
                *flags |= REQUESTED_GRANTED;
            }
        }
        requested
    }

    /// `requested` over what a previous call left in `held`. The names of an
    /// app do not change in a session, so only the flags are written again.
    pub(crate) fn refresh_requested(&self, app_id: u32, held: &mut Vec<(String, i32)>) {
        let app = self.apps.get(&app_id).filter(|app| {
            app.requested.len() == held.len()
                && (app.requested.iter().zip(held.iter())).all(|((new, _), (old, _))| new == old)
        });
        let Some(app) = app else {
            *held = self.requested(app_id);
            return;
        };
        for ((name, flags), (_, held)) in app.requested.iter().zip(held) {
            *held = *flags;
            if app.granted.contains(name) {
                *held |= REQUESTED_GRANTED;
            }
        }
    }

    pub(crate) fn installed_for(&self, uid: u32, package: &str) -> bool {
        self.apps
            .get(&uid)
            .is_some_and(|app| app.package == package)
    }

    /// Whether the package for `uid` declared `permission` in its manifest.
    pub(crate) fn declares(&self, uid: u32, permission: &str) -> bool {
        self.apps
            .get(&uid)
            .is_some_and(|app| app.requested.iter().any(|(name, _)| name == permission))
    }

    /// What the user can decide for the installed app, granted or not: its
    /// runtime permissions and its special access.
    #[cfg(any(test, feature = "keystore"))]
    pub(crate) fn runtime_requests(&self, app_id: u32) -> impl Iterator<Item = &str> {
        self.apps.get(&app_id).into_iter().flat_map(|app| {
            let alarms = app.exact_alarms.map(|_| requests::EXACT_ALARM);
            let files = app.all_files.map(|_| requests::ALL_FILES);
            let installs = app.install_packages.map(|_| requests::INSTALL_PACKAGES);
            let store = app.store.map(|_| requests::STORE);
            let battery = app
                .battery_optimization
                .map(|_| requests::BATTERY_OPTIMIZATIONS);
            (app.runtime.iter().map(String::as_str))
                .chain(alarms)
                .chain(files)
                .chain(installs)
                .chain(store)
                .chain(battery)
        })
    }

    /// `IActivityManager.checkPermission` and `checkPermissionForDevice`,
    /// called by `caller_uid`.
    pub(crate) fn check(
        &self,
        permission: Option<&str>,
        uid: u32,
        device_id: i32,
        caller_uid: u32,
    ) -> io::Result<i32> {
        let Some(permission) = permission else {
            return Ok(PERMISSION_DENIED);
        };
        if device_id != 0 {
            return Err(unsupported(format!("virtual device {device_id}")));
        }
        let (user, app_id) = (uid / PER_USER_RANGE, uid % PER_USER_RANGE);
        if app_id == ROOT_UID || app_id == SYSTEM_UID {
            return Ok(PERMISSION_GRANTED);
        }
        if isolated(app_id) {
            return Ok(PERMISSION_DENIED);
        }
        if user != 0 {
            return Err(unsupported(format!("user {user}")));
        }
        let Some(state) = self.apps.get(&app_id) else {
            // A system UID without a package needs SystemConfig's
            // <assign-permission>; another UID may be a system package.
            return Err(unsupported(format!(
                "uid {uid} without an admitted package"
            )));
        };
        if caller_uid % PER_USER_RANGE != app_id
            && caller_uid % PER_USER_RANGE != SYSTEM_UID
            && caller_uid != ROOT_UID
        {
            // filterAppAccess depends on package visibility.
            return Err(unsupported(format!(
                "uid {caller_uid} asking about {}",
                state.package
            )));
        }
        let fuller = FULLER
            .iter()
            .find(|(name, _)| *name == permission)
            .map(|(_, fuller)| *fuller);
        let granted = state.granted.contains(permission)
            || fuller.is_some_and(|fuller| state.granted.contains(fuller));
        Ok(if granted {
            PERMISSION_GRANTED
        } else {
            PERMISSION_DENIED
        })
    }
}

#[cfg(test)]
mod tests;
