//! What each installed app asks of the user and what the user answered
//! (AET-182). The requests come from the stored APK, through the same registry
//! and platform rules a QuickCore session composes. A QuickCore opening reads the
//! recorded answers, and so does a running one when the app asks again.
use super::*;
use crate::android::{
    activity::authority::{ChoiceStore, UserChoices},
    package::{self, Inventory},
    permissions::decisions::{Decision, Decisions},
};

use crate::platforms::app_launcher;
use std::sync::Arc;

/// Any ordinary app ID: the registry lives for one query and holds one app.
const QUERY_APP_ID: u32 = 10_000;

pub struct AppPermissions {
    pub label: Option<String>,
    /// PNG or SVG, only when asked for and when the APK has a supported icon.
    pub icon: Option<Vec<u8>>,
    pub version: Option<String>,
    pub target_sdk: Option<String>,
    pub apk_size: u64,
    /// The user turned its notifications off in the settings of macOS.
    pub notices_blocked: bool,
    /// Runtime permissions in name order. `None` is "never decided". An error
    /// here still leaves the identity of the app above usable.
    pub requests: io::Result<Vec<(String, Option<Decision>)>>,
}

fn requests(inventory: &Inventory) -> io::Result<Vec<String>> {
    let mut registry = system_profile::permission_source()?.registry()?;
    registry.install(QUERY_APP_ID, &inventory.manifest, None, || {
        Ok(system_profile::platform_splits(false)?.to_vec())
    })?;
    Ok(registry
        .runtime_requests(QUERY_APP_ID)
        .map(str::to_owned)
        .collect())
}

fn describe(name: &str, icons: bool) -> io::Result<AppPermissions> {
    let (dir, bytes, digest) = container::stored_with_digest(name)?;
    let (inventory, label, icon) =
        package::inspect_permissions(&bytes, &digest, icons).map_err(io::Error::other)?;
    drop(bytes);
    let requests = requests(&inventory).and_then(|names| {
        let choices = Decisions::load(&dir, name)?;
        Ok(names
            .into_iter()
            .map(|permission| {
                let decision = choices.get(&permission);
                (permission, decision)
            })
            .collect())
    });
    Ok(AppPermissions {
        label,
        icon,
        version: inventory.manifest.version_name,
        target_sdk: inventory.manifest.target_sdk,
        apk_size: inventory.size,
        notices_blocked: app_launcher::notices_blocked(name),
        requests,
    })
}

/// The recorded answers a new session of an installed app starts with, and the
/// record itself for what the user answers later. A record that cannot be read
/// leaves every runtime permission denied, and the opening says so. The answers
/// of that session are not saved. Closing the app over a damaged file would
/// help nobody.
pub(in crate::core::app::activity) fn session_choices(
    app: AdmittedApp,
) -> (Decisions, UserChoices) {
    let name = container::launcher_name(app)
        .and_then(|name| name.strip_suffix(".app").map(str::to_owned))
        .unwrap_or_else(|| app.package().to_owned());
    let opened = has_container(app).and_then(|container| {
        if !container {
            return Ok((Decisions::default(), None));
        }
        let dir = Arc::new(container::checked_directory(app)?);
        let choices = Decisions::load(&dir, app.package())?;
        let record = dir.clone();
        let store = ChoiceStore {
            load: Box::new(move || Decisions::load(&dir, app.package())),
            save: Box::new(move |names, decision| {
                Decisions::update(&record, app.package(), names, Some(decision)).map(drop)
            }),
        };
        Ok((choices, Some(store)))
    });
    let (choices, store) = opened.unwrap_or_else(|error| {
        eprintln!(
            "{} · escolhas de permissão ilegíveis, tudo negado nesta sessão: {error}",
            app.package()
        );
        (Decisions::default(), None)
    });
    (choices, UserChoices { name, store })
}

/// Every `.aet` installation by package name. A damaged one reports its error
/// and hides no other. Read only.
pub fn list_permissions(icons: bool) -> io::Result<Vec<(String, io::Result<AppPermissions>)>> {
    list_permissions_for(icons, None)
}

/// Filter the verified directory listing before loading APKs. A user may
/// type an admitted alias or an installed package name with different case.
/// Keep both matches, in listing order, if an alias is also a package name.
/// Never use the user-supplied string as a path or skip a receipt check.
pub fn list_permissions_for(
    icons: bool,
    target: Option<&str>,
) -> io::Result<Vec<(String, io::Result<AppPermissions>)>> {
    let states = container_states()?;
    let alias = target.and_then(|raw| {
        AdmittedApp::all()
            .find(|a| raw == a.package() || raw.eq_ignore_ascii_case(a.stem()))
            .map(|app| app.package())
    });
    Ok(states
        .into_iter()
        .filter(|(name, _)| {
            target.is_none_or(|raw| name.eq_ignore_ascii_case(raw) || alias == Some(name.as_str()))
        })
        .map(|(name, _)| {
            let app = describe(&name, icons);
            (name, app)
        })
        .collect())
}

/// Record one answer for runtime permissions the installed app requests, or
/// forget it with `None`. Any other permission refuses the whole change.
pub fn decide_permissions(
    name: &str,
    permissions: &[&str],
    decision: Option<Decision>,
) -> io::Result<()> {
    if permissions.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (dir, bytes, digest) = container::stored_with_digest(name)?;
    let inventory =
        package::inspect_with_arm64_native_compat_and_digest(&bytes, Some(&digest), |_, _| {})
            .map_err(io::Error::other)?;
    drop(bytes);
    let requested = requests(&inventory)?;
    if let Some(other) = permissions
        .iter()
        .find(|permission| !requested.iter().any(|name| name == *permission))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{name} não pede {} como permissão de runtime",
                other.escape_debug()
            ),
        ));
    }
    Decisions::update(&dir, name, permissions, decision).map(drop)
}
