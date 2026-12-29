//! The QuickCore package authority (AET-169 G6.5): `IPackageManager` as a
//! host Binder service for the codes an admitted app was observed to use,
//! answered from the admitted packages and the system features.
//!
//! What this authority cannot answer faithfully is refused with
//! `UnsupportedOperationException` and logged as `unanswered`, so the
//! regime manifest and stage D count it. It never answers `null` for a
//! package it does not know, since that package may be a system package
//! the reference would have shown. Codes outside the table get
//! `UNKNOWN_TRANSACTION`, as the r1 `Stub.onTransact` default does.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
pub(crate) use super::intent_filter::Wanted;
pub(crate) use super::search::SearchLookup;
use super::{
    Manifest,
    app_info::{self, PackageState},
    dynamic_colors, parcel_info,
    system_config::{AbsentOptionalLibraries, SystemFeatures},
};
use crate::subsystems::android::binder::{
    Parcel, STATUS_CODE,
    host_service::{Call, NODE, Service},
    wire::{Reader, Writer},
};
use std::io;

mod others;
mod properties;
pub(crate) use others::{Other, PLATFORM, Subject};
pub(super) use properties::check as check_properties;

pub(crate) const DESCRIPTOR: &str = "android.content.pm.IPackageManager";
const IS_PACKAGE_AVAILABLE: u32 = 2;
pub(crate) const GET_PACKAGE_INFO: u32 = 3;
const GET_PACKAGE_UID: u32 = 5;
const GET_TARGET_SDK_VERSION: u32 = 10;
const GET_RECEIVER_INFO: u32 = 13;
const GET_INSTALLER_PACKAGE_NAME: u32 = 53;
const GET_INSTALL_SOURCE_INFO: u32 = 54;
const GET_APPLICATION_ENABLED_SETTING: u32 = 90;
const IS_INSTANT_APP: u32 = 150;
const CAN_REQUEST_PACKAGE_INSTALLS: u32 = 160;
/// Asking whether an app may install others needs this in its manifest.
const REQUEST_INSTALL_PACKAGES: &str = "android.permission.REQUEST_INSTALL_PACKAGES";
/// The codes `named` answers.
const NAMED: [u32; 8] = [
    CAN_REQUEST_PACKAGE_INSTALLS,
    IS_PACKAGE_AVAILABLE,
    GET_PACKAGE_UID,
    GET_TARGET_SDK_VERSION,
    GET_INSTALLER_PACKAGE_NAME,
    GET_INSTALL_SOURCE_INFO,
    GET_APPLICATION_ENABLED_SETTING,
    IS_INSTANT_APP,
];
const GET_APPLICATION_INFO: u32 = 9;
const GET_ACTIVITY_INFO: u32 = 11;
const GET_SERVICE_INFO: u32 = 14;
const GET_PROVIDER_INFO: u32 = 15;
const QUERY_INTENT_ACTIVITIES: u32 = 30;
const QUERY_INTENT_RECEIVERS: u32 = 32;
const RESOLVE_SERVICE: u32 = 33;
const QUERY_INTENT_SERVICES: u32 = 34;
const QUERY_INTENT_CONTENT_PROVIDERS: u32 = 35;
pub(super) const GET_INSTALLED_PACKAGES: u32 = 36;
pub(super) const GET_INSTALLED_APPLICATIONS: u32 = 39;
const RESOLVE_CONTENT_PROVIDER: u32 = 41;
const QUERY_CONTENT_PROVIDERS: u32 = 43;
const GET_PACKAGES_FOR_UID: u32 = 20;
const SET_COMPONENT_ENABLED_SETTING: u32 = 86;
const GET_COMPONENT_ENABLED_SETTING: u32 = 88;
const GET_SYSTEM_AVAILABLE_FEATURES: u32 = 103;
pub(crate) const HAS_SYSTEM_FEATURE: u32 = 104;
const NOTIFY_DEX_LOAD: u32 = 110;
const GET_PERMISSION_CONTROLLER_PACKAGE_NAME: u32 = 144;
const GET_SDK_SANDBOX_PACKAGE_NAME: u32 = 145;
const GET_PROPERTY: u32 = 208;
const QUERY_PROPERTY: u32 = 209;
const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const ANSWERED: [u32; 25] = [
    GET_PROPERTY,
    QUERY_INTENT_RECEIVERS,
    QUERY_CONTENT_PROVIDERS,
    GET_RECEIVER_INFO,
    GET_INSTALLED_PACKAGES,
    GET_INSTALLED_APPLICATIONS,
    RESOLVE_CONTENT_PROVIDER,
    SET_COMPONENT_ENABLED_SETTING,
    GET_COMPONENT_ENABLED_SETTING,
    QUERY_INTENT_ACTIVITIES,
    RESOLVE_SERVICE,
    QUERY_INTENT_SERVICES,
    QUERY_INTENT_CONTENT_PROVIDERS,
    GET_SERVICE_INFO,
    GET_PROVIDER_INFO,
    GET_ACTIVITY_INFO,
    GET_PACKAGE_INFO,
    GET_APPLICATION_INFO,
    GET_PACKAGES_FOR_UID,
    GET_SYSTEM_AVAILABLE_FEATURES,
    HAS_SYSTEM_FEATURE,
    NOTIFY_DEX_LOAD,
    GET_PERMISSION_CONTROLLER_PACKAGE_NAME,
    GET_SDK_SANDBOX_PACKAGE_NAME,
    QUERY_PROPERTY,
];
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_NULL_POINTER: i32 = -4;
const EX_UNSUPPORTED_OPERATION: i32 = -7;
/// `PackageManager.GET_RESOLVED_FILTER`.
const GET_RESOLVED_FILTER: i64 = 0x40;
/// `PackageManager.DONT_KILL_APP`.
const DONT_KILL_APP: i32 = 1;
/// `Process.FIRST_APPLICATION_UID`.
const FIRST_APPLICATION_UID: u32 = 10000;

// Ordered by package name. The image review checks this projection against
// every pinned APK. A different installation remains usable without it.
pub(crate) const SYSTEM_PACKAGE_NAMES: &[&str] = &[
    "android",
    "android.ext.services",
    "android.ext.shared",
    "com.android.adservices.api",
    "com.android.connectivity.resources",
    "com.android.location.fused",
    "com.android.modulemetadata",
    "com.android.packageinstaller",
    "com.android.permissioncontroller",
    "com.android.providers.settings",
    "com.android.safetycenter.resources",
    "com.android.sdksandbox",
    "com.android.shell",
];

/// With the overlays the framework has on every device.
fn themed(mut app: parcel_info::ApplicationInfo) -> parcel_info::ApplicationInfo {
    app.overlay_paths = Some(vec![dynamic_colors::OVERLAY.into()]);
    app
}

/// `android` runs as the system, from its place in the image.
fn placed(
    package: &Installed,
    mut app: parcel_info::ApplicationInfo,
) -> parcel_info::ApplicationInfo {
    if package.manifest.package == PLATFORM {
        let path = Some(package.state.code_path.clone());
        app.flags |= app_info::FLAG_SYSTEM;
        app.private_flags |=
            app_info::PRIVATE_FLAG_PRIVILEGED | app_info::PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY;
        (app.source_dir, app.public_source_dir) = (path.clone(), path);
        app.process_name = Some("system".into());
        let data = Some("/data/system".to_owned());
        app.credential_protected_data_dir = data.clone();
        app.data_dir = data;
    }
    themed(app)
}

/// Real installer provenance reported by `getInstallerPackageName` and
/// `getInstallSourceInfo` (`android-15.0.0_r1`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct InstallSource {
    pub(crate) initiating_package: Option<String>,
    pub(crate) originating_package: Option<String>,
    pub(crate) installing_package: Option<String>,
    pub(crate) update_owner_package: Option<String>,
    pub(crate) package_source: i32,
}

/// A package this authority installed for user 0.
pub(crate) struct Installed {
    pub(crate) manifest: Manifest,
    pub(crate) state: PackageState,
    pub(crate) libraries: Option<AbsentOptionalLibraries>,
    /// `None` for a signature outside the profile, which is then refused.
    pub(crate) signing: Option<parcel_info::SigningInfo>,
    pub(crate) install_source: InstallSource,
}

impl Installed {
    /// Both PackageInfo routes project certificates only after visibility
    /// and admission have selected the package. This read-only projection
    /// is never evidence for identity checks or installation.
    fn reported_signing(
        &self,
        flags: i64,
        microg_compat_enabled: bool,
    ) -> Option<parcel_info::SigningInfo> {
        if !parcel_info::PackageInfo::requests_signing(flags) {
            return None;
        }
        self.signing.as_ref().map(|signing| {
            super::microg::effective_signing(microg_compat_enabled, &self.manifest.package, signing)
        })
    }

    pub(crate) fn application_info(
        &self,
        flags: i64,
        now: i64,
    ) -> io::Result<parcel_info::ApplicationInfo> {
        app_info::application_info_with_libraries(
            &self.manifest,
            &self.state,
            flags,
            now,
            self.libraries.as_ref(),
        )
        .map(|app| placed(self, app))
    }

    pub(crate) fn package_info(
        &self,
        flags: i64,
        now: i64,
    ) -> io::Result<parcel_info::PackageInfo> {
        let mut info = match self.libraries.as_ref() {
            Some(proof) => app_info::package_info_with_libraries(
                &self.manifest,
                &self.state,
                flags,
                now,
                Some(proof),
            ),
            None => app_info::package_info(&self.manifest, &self.state, flags, now),
        }?;
        info.application_info = info.application_info.map(|app| placed(self, app));
        Ok(info)
    }
}

/// What the composition gives the authority.
pub(crate) type FeatureTable = std::sync::LazyLock<
    io::Result<SystemFeatures>,
    Box<dyn FnOnce() -> io::Result<SystemFeatures> + Send>,
>;
#[derive(Clone, Copy)]
pub(crate) struct SystemPackages {
    pub(crate) sdk_sandbox: &'static str,
    pub(crate) permission_controller: &'static str,
    pub(crate) provider_actions: &'static [&'static str],
    pub(crate) properties: &'static [&'static str],
}
pub(crate) type SaveComponents = Box<dyn Fn(&str) -> io::Result<()> + Send>;
pub(crate) struct PackageAuthority {
    pub(crate) low_ram: bool,
    pub(crate) single_app_image: bool,
    pub(crate) packages: Vec<Installed>,
    /// The other installed apps that the caller sees and asked about.
    pub(crate) others: Vec<Other>,
    /// The permissions the package asks for, kept by the owner of the state.
    pub(crate) requested: Vec<(String, i32)>,
    /// Whether the user allowed this app to request package installs.
    pub(crate) can_install_packages: bool,
    /// The user made this app a store (ADR 117).
    pub(crate) store: bool,
    /// ADR 104 opt-in: strictly off by default; only affects read-only
    /// signature queries for verified official microG.
    pub(crate) microg_compat_enabled: bool,
    pub(crate) features: FeatureTable,
    /// The fixed product resolves the SDK service and property names together.
    pub(crate) system: fn() -> Option<SystemPackages>,
    /// `SystemClock.uptimeMillis` of the guest.
    pub(crate) uptime_millis: Box<dyn Fn() -> io::Result<i64> + Send>,
    /// Keeps the components the app turned on or off itself.
    pub(crate) save_components: SaveComponents,
    /// The app changed a component without `DONT_KILL_APP`: its processes end.
    pub(crate) ends_app: bool,
}

/// `ComputerEngine.updateFlagsForPackage`: only a privileged app may ask about
/// every user, even when there is no other one. A store of the user may, and
/// hears of the only user there is.
fn own_user_only(uid: u32, user: i32, flags: i64, store: bool) -> Result<i64, Refusal> {
    const MATCH_ANY_USER: i64 = 0x40_0000;
    if flags & MATCH_ANY_USER == 0 || store {
        return Ok(flags & !MATCH_ANY_USER);
    }
    const ACROSS: &str = "android.permission.INTERACT_ACROSS_USERS";
    let reason = format!(
        "MATCH_ANY_USER flag requires INTERACT_ACROSS_USERS permission: \
         UID {uid} requires {ACROSS}_FULL or {ACROSS} to access user {user}."
    );
    Err(Refusal::Exception(EX_SECURITY, reason))
}

enum Refusal {
    /// An exception reply, with the reason logged.
    Exception(i32, String),
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Exception(EX_BAD_PARCELABLE, "malformed request".into())
}

fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_UNSUPPORTED_OPERATION, reason.into())
}

impl PackageAuthority {
    /// Classify search metadata of the admitted caller's own component.
    /// The activity authority must verify the live process and its CE grant
    /// before projecting a Binder response. No Search service is offered yet.
    #[allow(
        dead_code,
        reason = "model of G10.3b; Search is not offered before a measured consumer"
    )]
    pub(crate) fn own_searchability(
        &self,
        uid: u32,
        package: &str,
        class: &str,
    ) -> io::Result<SearchLookup> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        if !(FIRST_APPLICATION_UID..20_000).contains(&uid) {
            return Err(denied());
        }
        let installed = self.own(uid, package).map_err(|_| denied())?;
        Ok(installed
            .manifest
            .declared
            .search
            .as_ref()
            .map_or(SearchLookup::Unknown, |search| {
                search.lookup(&installed.manifest, class)
            }))
    }

    // ActivityManager.checkComponentPermission r1 checks ownership before
    // exported. This is an explicit same-process visit, never a public lookup.
    pub(crate) fn own_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        class: &str,
    ) -> io::Result<parcel_info::ActivityInfo> {
        self.direct_activity(app, bound_process, class)
    }

    /// r1 `ActivityRecord.occludesParent`, negated.
    pub(crate) fn see_through(
        &self,
        app: &parcel_info::ApplicationInfo,
        activity: &parcel_info::ActivityInfo,
    ) -> bool {
        let theme = if activity.theme != 0 { activity.theme } else { app.theme };
        let name = app.item.package_name.as_deref();
        u32::try_from(app.uid)
            .ok()
            .and_then(|uid| self.own(uid, name?).ok())
            .is_some_and(|package| package.manifest.declared.is_see_through(theme as u32))
    }

    /// The one activity of the caller's own package whose filters accept an
    /// implicit Intent. r1 asks the person when there are more, which nothing
    /// here does, and an app of API 34 reaches only exported ones.
    pub(crate) fn matching_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        wanted: &Wanted<'_>,
    ) -> io::Result<Option<String>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        let mut found = None;
        for filter in &manifest.declared.activity_filters {
            if !filter.accepts(wanted) {
                continue;
            }
            let Some(declaration) = manifest.activity_declarations.get(filter.activity) else {
                continue;
            };
            if !manifest.component_enabled(&declaration.name, declaration.enabled) {
                continue;
            }
            if filter.narrowed || declaration.is_alias {
                return Ok(None);
            }
            let info = self.direct_activity(app, bound_process, &declaration.name)?;
            if !info.component.exported && app.target_sdk_version >= 34 {
                continue;
            }
            if found
                .as_ref()
                .is_some_and(|other| *other != declaration.name)
            {
                return Ok(None);
            }
            found = Some(declaration.name.clone());
        }
        Ok(found)
    }

    /// The service of the caller's own package an Intent names, or the
    /// first whose filter accepts it.
    pub(crate) fn own_service(
        &self,
        app: &parcel_info::ApplicationInfo,
        intent: &crate::android::intent::Intent,
    ) -> io::Result<Option<parcel_info::ServiceInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        if let Some((_, class)) = &intent.component {
            return app_info::service_info(manifest, app.clone(), class, 0);
        }
        if intent.uri.is_some() || intent.mime_type.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "service Intent with data and no component",
            ));
        }
        let action = intent.action.as_deref();
        for class in app_info::accepting_services(manifest, action, &intent.categories)? {
            if let Some(info) = app_info::service_info(manifest, app.clone(), &class, 0)? {
                return Ok(Some(info));
            }
        }
        Ok(None)
    }

    /// The provider of an authority in the caller's own package, whatever
    /// process declares it.
    pub(crate) fn declared_provider(
        &self,
        app: &parcel_info::ApplicationInfo,
        authority: &str,
    ) -> io::Result<Option<parcel_info::ProviderInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        match app_info::provider_class(manifest, authority)? {
            Some(class) => app_info::provider_info(manifest, app.clone(), &class, 0),
            None => Ok(None),
        }
    }

    /// The providers one process of the caller's own package publishes.
    pub(crate) fn providers_in(
        &self,
        app: &parcel_info::ApplicationInfo,
        process: &str,
    ) -> io::Result<Vec<parcel_info::ProviderInfo>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        app_info::process_providers(manifest, app, Some(process))
    }

    /// Whether `process` is explicitly declared in the verified manifest of
    /// the calling app (`uid`, `package`), per ADR 110.
    pub(crate) fn declares_process(&self, uid: u32, package: &str, process: &str) -> bool {
        let Ok(installed) = self.own(uid, package) else {
            return false;
        };
        app_info::declared_processes(&installed.manifest)
            .is_ok_and(|list| list.iter().any(|declared| declared == process))
    }

    /// The enabled receivers of the caller's own package for a broadcast it
    /// sends: the one it names, or all whose filter accepts it.
    pub(crate) fn own_receivers(
        &self,
        app: &parcel_info::ApplicationInfo,
        intent: &crate::android::intent::Intent,
    ) -> io::Result<Vec<(i32, parcel_info::ActivityInfo)>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let uid = u32::try_from(app.uid).map_err(|_| denied())?;
        let name = app.item.package_name.as_deref().ok_or_else(denied)?;
        let manifest = &self.own(uid, name).map_err(|_| denied())?.manifest;
        let classes = match (&intent.component, &intent.action) {
            (Some((_, class)), _) => vec![(class.clone(), 0)],
            // A filter with data is never compared, so none is claimed.
            (None, Some(action)) if intent.uri.is_none() && intent.mime_type.is_none() => {
                app_info::accepting_receivers(manifest, action, &intent.categories)?
            }
            _ => Vec::new(),
        };
        let mut found = Vec::new();
        for (class, priority) in classes {
            let info = app_info::receiver_info(manifest, app.clone(), &class, 0)?;
            found.extend(info.map(|info| (priority, info)));
        }
        Ok(found)
    }

    /// `resolveService`, `queryIntentServices` and `queryIntentReceivers` over
    /// the caller's own package, or the other one the Intent names.
    fn own_services(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        use crate::android::intent::Intent;
        let refused = |error: io::Error| unanswered(error.to_string());
        if request.i32().map_err(malformed)? != 1 {
            return Err(unanswered("missing service intent"));
        }
        let mut intent = Intent::read(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("service intent shape"),
            _ => malformed(error),
        })?;
        let resolved = request.nullable_string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        // MATCH_DEFAULT_ONLY compares filters, and a named component has none
        // to compare. Without a name, it is one more category that the filter
        // must have.
        const DEFAULT_ONLY: i64 = 0x1_0000;
        const DEFAULT: &str = "android.intent.category.DEFAULT";
        if flags & DEFAULT_ONLY != 0 && !intent.categories.iter().any(|c| c == DEFAULT) {
            intent.categories.push(DEFAULT.into());
        }
        let flags = match intent.component {
            Some(_) => flags & !(DEFAULT_ONLY | GET_RESOLVED_FILTER),
            None => flags & !DEFAULT_ONLY,
        };
        let whole = flags & GET_RESOLVED_FILTER != 0;
        let matched = |filter| parcel_info::Matched::new(filter, whole);
        let flags = flags & !GET_RESOLVED_FILTER;
        if user != 0 || resolved.is_some() || flags & !app_info::ANSWERED_FLAGS != 0 {
            return Err(unanswered("service query shape"));
        }
        let own = (self.packages.iter())
            .find(|p| p.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered("no package of the caller"))?;
        // An Intent that names no app is compared with the caller's own.
        let package = (intent.component.as_ref().map(|(name, _)| name))
            .or(intent.package.as_ref())
            .and_then(|name| self.other(call.uid, name))
            .map_or(own, |other| &other.installed);
        let manifest = &package.manifest;
        let own = |name: &String| *name == manifest.package;
        let explicit = intent.component.as_ref();
        let visible =
            explicit.is_none_or(|(name, _)| own(name)) && intent.package.as_ref().is_none_or(own);
        if call.code == QUERY_INTENT_RECEIVERS {
            let classes = match (explicit, &intent.action) {
                (_, _) if !visible => Vec::new(),
                (Some((_, class)), _) => vec![(class.clone(), None)],
                (None, Some(action)) => {
                    app_info::matching_receivers(manifest, action, &intent.categories)
                        .map_err(refused)?
                        .into_iter()
                        .map(|(class, filter)| (class, Some(filter)))
                        .collect()
                }
                (None, None) => Vec::new(),
            };
            let mut found = Vec::new();
            if !classes.is_empty() {
                let now = (self.uptime_millis)().map_err(refused)?;
                let app = package.application_info(flags, now).map_err(refused)?;
                for (class, filter) in classes {
                    let info = app_info::receiver_info(manifest, app.clone(), &class, flags)
                        .map_err(refused)?;
                    found.extend(info.map(|info| (info, matched(filter))));
                }
            }
            reply.i32(1).i32(found.len() as i32);
            if !found.is_empty() {
                reply.string("android.content.pm.ResolveInfo");
            }
            for (receiver, matched) in &found {
                reply.i32(1);
                receiver.resolve_info(matched, reply);
            }
            return Ok(());
        }
        let mut found = Vec::new();
        if visible {
            let classes = match explicit {
                Some((_, class)) => vec![(class.clone(), None)],
                None => app_info::matching_services(
                    manifest,
                    intent.action.as_deref(),
                    &intent.categories,
                )
                .map_err(refused)?
                .into_iter()
                .map(|(class, filter)| (class, Some(filter)))
                .collect(),
            };
            let now = (self.uptime_millis)().map_err(refused)?;
            let app = package.application_info(flags, now).map_err(refused)?;
            for (class, filter) in classes {
                let info = app_info::service_info(manifest, app.clone(), &class, flags)
                    .map_err(refused)?;
                found.extend(info.map(|info| (info, matched(filter))));
            }
        }
        if call.code == RESOLVE_SERVICE {
            // The first of equal ones, as chooseBestActivity never runs here.
            reply.i32(i32::from(!found.is_empty()));
            if let Some((service, matched)) = found.first() {
                service.resolve_info(matched, reply);
            }
            return Ok(());
        }
        // ParceledListSlice<ResolveInfo>.
        reply.i32(1).i32(found.len() as i32);
        if !found.is_empty() {
            reply.string("android.content.pm.ResolveInfo");
        }
        for (service, matched) in &found {
            reply.i32(1);
            service.resolve_info(matched, reply);
        }
        Ok(())
    }

    fn direct_activity(
        &self,
        app: &parcel_info::ApplicationInfo,
        bound_process: &str,
        class: &str,
    ) -> io::Result<parcel_info::ActivityInfo> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let package = self
            .own(
                u32::try_from(app.uid).map_err(|_| denied())?,
                app.item.package_name.as_deref().ok_or_else(denied)?,
            )
            .map_err(|_| denied())?;
        let manifest = &package.manifest;
        app_info::activity_info(manifest, app, self.low_ram, class, 0)?
            .filter(|info| {
                manifest.component_enabled(class, info.component.enabled)
                    // ApplicationInfo retains the package default, even when
                    // the visual worker is bound to a private process.
                    && info.component.process_name.as_deref() == Some(bound_process)
                    && matches!(info.launch_mode, 0..=3)
                    && info.document_launch_mode == 0
            })
            .ok_or_else(denied)
    }

    fn own(&self, uid: u32, name: &str) -> Result<&Installed, Refusal> {
        self.packages
            .iter()
            .find(|p| p.manifest.package == name && p.state.app_id as u32 == uid)
            .ok_or_else(|| unanswered(format!("package {name} for uid {uid}")))
    }

    /// An ordinary package that is not in the image, asked by its one app.
    fn absent(&self, uid: u32, name: &str) -> bool {
        let [app] = self.packages.as_slice() else {
            return false;
        };
        self.single_app_image
            && app.state.app_id as u32 == uid
            && name != app.manifest.package
            && self.other(uid, name).is_none()
            && super::manifest::is_package_name(name)
            && !SYSTEM_PACKAGE_NAMES.contains(&name)
            && (self.system)().is_some()
    }

    /// Short questions about a package by name. Only the caller's own has
    /// an answer besides its absence.
    fn named(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<Vec<u8>, Refusal> {
        let name = (request.nullable_string().map_err(malformed)?)
            .ok_or_else(|| unanswered("a null package name"))?;
        let flags = match call.code {
            GET_PACKAGE_UID => request.i64().map_err(malformed)?,
            _ => 0,
        };
        // These two take no user.
        let user = match call.code {
            GET_TARGET_SDK_VERSION | GET_INSTALLER_PACKAGE_NAME => 0,
            _ => request.i32().map_err(malformed)?,
        };
        finish(request)?;
        if user != 0 || flags & !app_info::ANSWERED_FLAGS != 0 {
            return Err(unanswered(format!("user {user} or flags {flags:#x}")));
        }
        let mut reply = Writer::default();
        reply.i32(0);
        if self.absent(call.uid, &name) {
            let illegal =
                || Refusal::Exception(EX_ILLEGAL_ARGUMENT, format!("Unknown package: {name}"));
            match call.code {
                GET_PACKAGE_UID | GET_TARGET_SDK_VERSION => reply.i32(-1),
                GET_INSTALLER_PACKAGE_NAME | GET_APPLICATION_ENABLED_SETTING => {
                    return Err(illegal());
                }
                CAN_REQUEST_PACKAGE_INSTALLS => {
                    return Err(Refusal::Exception(EX_SECURITY, "another package".into()));
                }
                // Not available, not instant, or a null object.
                _ => reply.i32(0),
            };
            return Ok(reply.bytes);
        }
        let package = self.seen(call.uid, &name)?;
        match call.code {
            CAN_REQUEST_PACKAGE_INSTALLS if package.state.app_id as u32 != call.uid => {
                return Err(Refusal::Exception(EX_SECURITY, "another package".into()));
            }
            GET_PACKAGE_UID => reply.i32(package.state.app_id),
            GET_TARGET_SDK_VERSION => {
                let sdk = app_info::target_sdk(&package.manifest);
                reply.i32(sdk.map_err(|error| unanswered(error.to_string()))?)
            }
            IS_PACKAGE_AVAILABLE => reply.i32(1),
            CAN_REQUEST_PACKAGE_INSTALLS
                if !(self.requested.iter()).any(|(name, _)| name == REQUEST_INSTALL_PACKAGES) =>
            {
                let reason = format!("Need to declare {REQUEST_INSTALL_PACKAGES} to call this api");
                return Err(Refusal::Exception(EX_SECURITY, reason));
            }
            CAN_REQUEST_PACKAGE_INSTALLS => reply.i32(i32::from(self.can_install_packages)),
            // The user opened the APK. No other app installed it.
            GET_INSTALLER_PACKAGE_NAME => match package.install_source.installing_package.as_deref()
            {
                Some(name) => reply.string(name),
                None => reply.i32(-1),
            },
            // Initiating package and its signature, originating, installing
            // and update owner packages, packageSource.
            GET_INSTALL_SOURCE_INFO => {
                let src = &package.install_source;
                let opt = |r: &mut Writer, value: Option<&str>| match value {
                    Some(name) => {
                        r.string(name);
                    }
                    None => {
                        r.i32(-1);
                    }
                };
                reply.i32(1);
                opt(&mut reply, src.initiating_package.as_deref());
                reply.i32(-1); // initiatingPackageSigningInfo
                opt(&mut reply, src.originating_package.as_deref());
                opt(&mut reply, src.installing_package.as_deref());
                opt(&mut reply, src.update_owner_package.as_deref());
                reply.i32(src.package_source)
            }
            // COMPONENT_ENABLED_STATE_DEFAULT, not an instant app, and the
            // user never allowed it to install others.
            _ => reply.i32(0),
        };
        Ok(reply.bytes)
    }

    fn info(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<Vec<u8>, Refusal> {
        let component = matches!(
            call.code,
            GET_ACTIVITY_INFO | GET_RECEIVER_INFO | GET_SERVICE_INFO | GET_PROVIDER_INFO
        );
        if component && request.i32().map_err(malformed)? != 1 {
            return Err(Refusal::Exception(
                EX_BAD_PARCELABLE,
                "expected ComponentName".into(),
            ));
        }
        let name = request.nullable_string().map_err(malformed)?;
        let class = component
            .then(|| request.string())
            .transpose()
            .map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered(format!("user {user}")));
        }
        let name = name.ok_or_else(|| unanswered("a null package name"))?;
        let flags = match component {
            true => flags,
            false => own_user_only(call.uid, user, flags, self.store)?,
        };
        // ComputerEngine returns null for an absent ordinary APK and for its
        // components, whatever the flags ask of it. No app is kept
        // half uninstalled here, so MATCH_UNINSTALLED_PACKAGES finds none.
        // Never infer absence from an ownership denial.
        if self.absent(call.uid, &name) {
            return Ok(parcel_info::package_reply(None));
        }
        let package = self.seen(call.uid, &name)?;
        // `getPackageInfoInternalBody`: the first asks for APEX packages too,
        // which no app here is, and the second for what the image brought.
        let factory = flags & others::MATCH_FACTORY_ONLY != 0;
        let flags = if call.code == GET_PACKAGE_INFO {
            flags & !(others::MATCH_APEX | others::MATCH_FACTORY_ONLY)
        } else {
            flags
        };
        if call.code == GET_SERVICE_INFO {
            let name = class
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| unanswered("empty service name"))?;
            let manifest = &package.manifest;
            let names = &manifest.declared.service_names;
            if flags & !app_info::ANSWERED_FLAGS != 0
                || names.len() != manifest.services
                || manifest.declared.private_services.len() != manifest.services
            {
                return Err(unanswered("service flags or incomplete inventory"));
            }
            if names.iter().any(|candidate| candidate == name) {
                let refused = |error: io::Error| unanswered(error.to_string());
                let now = (self.uptime_millis)().map_err(refused)?;
                let app = package.application_info(flags, now).map_err(refused)?;
                let info = app_info::service_info(manifest, app, name, flags).map_err(refused)?;
                return Ok(parcel_info::service_reply(info.as_ref()));
            }
            // ComputerEngine.getServiceInfo returns null before generating
            // ApplicationInfo. The client raises NameNotFoundException.
            let mut reply = Writer::default();
            reply.i32(0).i32(0);
            return Ok(reply.bytes);
        }
        let refused = |error: io::Error| unanswered(error.to_string());
        let now = (self.uptime_millis)().map_err(refused)?;
        if call.code == GET_PACKAGE_INFO {
            let mut info =
                (package.package_info(flags & !app_info::PARTS, now)).map_err(refused)?;
            if factory
                && (info.application_info.as_ref())
                    .is_none_or(|app| app.flags & app_info::FLAG_SYSTEM == 0)
            {
                return Ok(parcel_info::package_reply(None));
            }
            let effective = package.reported_signing(flags, self.microg_compat_enabled);
            app_info::complete(
                &mut info,
                &package.manifest,
                effective.as_ref(),
                (self.other(call.uid, &name)).map_or(&self.requested, |other| &other.requested),
                self.low_ram,
                flags,
            )
            .map_err(refused)?;
            return Ok(parcel_info::package_reply(Some(&info)));
        }
        let app_flags = if call.code == GET_PROVIDER_INFO {
            flags & !app_info::GET_URI_PERMISSION_PATTERNS
        } else {
            flags
        };
        let info = package.application_info(app_flags, now).map_err(refused)?;
        let Some(class) = class else {
            return Ok(parcel_info::application_reply(Some(&info)));
        };
        let mut reply = Writer::default();
        reply.i32(0);
        if call.code == GET_RECEIVER_INFO {
            if package.manifest.declared.private_receivers.len() != package.manifest.receivers {
                return Err(unanswered("incomplete receiver inventory"));
            }
            let receiver =
                app_info::receiver_info(&package.manifest, info, &class, flags).map_err(refused)?;
            reply.i32(i32::from(receiver.is_some()));
            if let Some(receiver) = receiver {
                receiver.write_to(&mut reply);
            }
        } else if call.code == GET_PROVIDER_INFO {
            let provider =
                app_info::provider_info(&package.manifest, info, &class, flags).map_err(refused)?;
            reply.i32(i32::from(provider.is_some()));
            if let Some(provider) = provider {
                provider.write_to(&mut reply);
            }
        } else {
            let activity =
                app_info::activity_info(&package.manifest, &info, self.low_ram, &class, flags)
                    .map_err(refused)?;
            reply.i32(i32::from(activity.is_some()));
            if let Some(activity) = activity {
                activity.write_to(&mut reply);
            }
        }
        Ok(reply.bytes)
    }

    /// `resolveContentProvider`, for the providers of the caller's package
    /// and of the apps it sees. Any other authority is answered as one that
    /// the caller does not see. A provider of the platform is
    /// there, and is never answered as absent.
    fn own_provider(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let authority = request.string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        let refused = |error: io::Error| unanswered(error.to_string());
        let package = (self.packages.iter())
            .find(|package| package.state.app_id as u32 == call.uid)
            .filter(|_| user == 0)
            .ok_or_else(|| unanswered(format!("provider query of uid {}", call.uid)))?;
        let mut found = None;
        for package in [package]
            .into_iter()
            .chain(self.others.iter().map(|o| &o.installed))
        {
            let class = app_info::provider_class(&package.manifest, &authority).map_err(refused)?;
            found = class.map(|class| (package, class));
            if found.is_some() {
                break;
            }
        }
        let Some((package, class)) = found else {
            let platform = !authority.contains('.')
                || ["android.", "com.android."]
                    .iter()
                    .any(|p| authority.starts_with(p));
            // MediaStore works without a provider package behind it. Whoever
            // looks for that package, as FileUtils does before it reads a
            // media file, goes on without one but not after an exception.
            if platform && authority != "media" {
                return Err(unanswered(format!("authority {authority}")));
            }
            eprintln!("package-authority: provider {authority} not in sight, answered absent");
            reply.i32(0);
            return Ok(());
        };
        let now = (self.uptime_millis)().map_err(refused)?;
        let app = (package.application_info(flags & !app_info::GET_URI_PERMISSION_PATTERNS, now))
            .map_err(refused)?;
        let provider =
            app_info::provider_info(&package.manifest, app, &class, flags).map_err(refused)?;
        reply.i32(i32::from(provider.is_some()));
        if let Some(provider) = provider {
            provider.write_to(reply);
        }
        Ok(())
    }

    /// `ComputerEngine.queryContentProviders`, over the caller's own package:
    /// no other one is visible in this regime.
    fn own_providers(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let process = request.nullable_string().map_err(malformed)?;
        let uid = request.i32().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let metadata = request.nullable_string().map_err(malformed)?;
        finish(request)?;
        if metadata.is_some() {
            return Err(unanswered("providers by metadata"));
        }
        let refused = |error: io::Error| unanswered(error.to_string());
        let package = (self.packages.iter())
            .find(|package| package.state.app_id as u32 == call.uid)
            .ok_or_else(|| unanswered(format!("provider query of uid {}", call.uid)))?;
        let now = (self.uptime_millis)().map_err(refused)?;
        let app = (package.application_info(flags & !app_info::GET_URI_PERMISSION_PATTERNS, now))
            .map_err(refused)?;
        let mut found = Vec::new();
        for class in app_info::provider_classes(&package.manifest).map_err(refused)? {
            let info = app_info::provider_info(&package.manifest, app.clone(), &class, flags);
            found.extend(info.map_err(refused)?);
        }
        if let Some(process) = process {
            found.retain(|info| {
                info.component.process_name.as_ref() == Some(&process) && uid as u32 == call.uid
            });
        }
        found.sort_by_key(|info| std::cmp::Reverse(info.init_order));
        // ParceledListSlice<ProviderInfo>.
        reply.i32(1).i32(found.len() as i32);
        if !found.is_empty() {
            reply.string("android.content.pm.ProviderInfo");
        }
        for info in &found {
            reply.i32(1);
            info.write_to(reply);
        }
        Ok(())
    }

    /// `setComponentEnabledSetting` and its getter, for the caller's own
    /// package.
    fn component_setting(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        if request.i32().map_err(malformed)? != 1 {
            return Err(Refusal::Exception(EX_NULL_POINTER, "component".into()));
        }
        let name = request.string().map_err(malformed)?;
        let class = request.string().map_err(malformed)?;
        if call.code == GET_COMPONENT_ENABLED_SETTING {
            let user = request.i32().map_err(malformed)?;
            finish(request)?;
            if user != 0 {
                return Err(unanswered(format!("user {user}")));
            }
            let package = self.own(call.uid, &name)?;
            reply.i32(package.manifest.component_state(&class));
            return Ok(());
        }
        let state = request.i32().map_err(malformed)?;
        let flags = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let _caller = request.nullable_string().map_err(malformed)?;
        finish(request)?;
        let illegal = |reason: String| Refusal::Exception(EX_ILLEGAL_ARGUMENT, reason);
        if user != 0 {
            return Err(unanswered(format!("user {user}")));
        }
        if !(0..=4).contains(&state) {
            return Err(illegal(format!("Invalid new component state: {state}")));
        }
        let package = (self.packages.iter_mut())
            .find(|p| p.manifest.package == name && p.state.app_id as u32 == call.uid)
            .ok_or_else(|| {
                let reason = "Attempt to change component state of another application";
                Refusal::Exception(EX_SECURITY, reason.into())
            })?;
        if !package.manifest.declares_component(&class) {
            return Err(illegal(format!(
                "Component class {class} does not exist in {name}"
            )));
        }
        if package.manifest.component_state(&class) == state {
            return Ok(());
        }
        (package.manifest)
            .set_component_state(&class, state, &self.save_components)
            .map_err(|error| unanswered(format!("component state not kept: {error}")))?;
        // r1 answers first. ACTION_PACKAGE_CHANGED then ends every process of
        // the package, unless the app asked to stay.
        self.ends_app |= flags & DONT_KILL_APP == 0;
        Ok(())
    }

    /// The activities of the session that match an intent: the two queries of
    /// `getLaunchIntentForPackage`, and none when no filter of an installed
    /// package has the action or the named package is not installed. Any other
    /// needs a filter match. It finds none, as it did before this call was
    /// answered, and the log says so: r1 has no error an app would expect here.
    fn own_activities(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        use super::{ACTION_MAIN, CATEGORY_INFO, CATEGORY_LAUNCHER};
        use crate::android::intent::Intent;
        let refused = |error: io::Error| unanswered(error.to_string());
        if request.i32().map_err(malformed)? != 1 {
            return Err(unanswered("missing activity intent"));
        }
        let mut intent = Intent::read_activity(request).map_err(|error| match error.kind() {
            io::ErrorKind::Unsupported => unanswered("activity intent shape"),
            _ => malformed(error),
        })?;
        let resolved = request.nullable_string().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        if user != 0 {
            return Err(unanswered("activities of another user"));
        }
        let name = intent.package.take();
        let mut searched = self
            .everyone()
            .filter(|p| name.as_ref().is_none_or(|n| *n == p.manifest.package));
        const DESCRIBE_FLAGS: i64 = 0x1_00c0; // metadata, filter, default only
        if flags & !DESCRIBE_FLAGS == 0
            && intent.component.is_none()
            && intent.action.is_some()
            && !searched.any(|p| {
                let actions = &p.manifest.declared.activity_actions;
                actions.contains(&intent.action) || actions.contains(&None)
            })
        {
            reply.i32(1).i32(0);
            return Ok(());
        }
        let mut unmatched = |reason: &str| {
            eprintln!(
                "package-authority: activity query not matched uid={} reason={reason}",
                call.uid
            );
            reply.i32(1).i32(0);
            Ok(())
        };
        let categories = std::mem::take(&mut intent.categories);
        let launcher = match categories.as_slice() {
            [category] if category == CATEGORY_LAUNCHER => true,
            [category] if category == CATEGORY_INFO => false,
            _ => return unmatched("categories"),
        };
        let plain = Intent {
            action: Some(ACTION_MAIN.into()),
            content_user_hint: intent.content_user_hint,
            ..Default::default()
        };
        let Some(name) = name else {
            return unmatched("every package");
        };
        if flags != 0 || resolved.is_some() || intent != plain {
            return unmatched("shape");
        }
        // The caller sees the other ones that were admitted here.
        let package = match self.others.iter().find(|o| o.installed.manifest.package == name) {
            Some(other) => &other.installed,
            None => self.own(call.uid, &name)?,
        };
        let declared = &package.manifest.declared;
        if !launcher {
            if declared.info_category {
                return unmatched("INFO category");
            }
            reply.i32(1).i32(0);
            return Ok(());
        }
        let class = match (declared.launchers, &package.manifest.launcher_activity) {
            (0, _) => {
                reply.i32(1).i32(0);
                return Ok(());
            }
            (1, Some(class)) if !declared.launcher_filter_described => class,
            _ => return unmatched("several or described launcher entries"),
        };
        let now = (self.uptime_millis)().map_err(refused)?;
        let info = package.application_info(0, now).map_err(refused)?;
        let activity = app_info::activity_info(&package.manifest, &info, self.low_ram, class, 0)
            .map_err(refused)?
            .ok_or_else(|| unanswered("launcher activity"))?;
        // A ParceledListSlice of one ResolveInfo.
        reply
            .i32(1)
            .i32(1)
            .string("android.content.pm.ResolveInfo")
            .i32(1);
        // IntentFilter.MATCH_CATEGORY_EMPTY + MATCH_ADJUSTMENT_NORMAL.
        let matched = parcel_info::Matched {
            code: 0x0010_8000,
            ..Default::default()
        };
        activity.resolve_info(&matched, reply);
        Ok(())
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Vec<u8>, Refusal> {
        let mut request = Reader::new(call.parcel);
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface token".into()))?;
        // The chooser an app builds carries an IntentSender in its extras. The
        // query reads past it: no reference outlives the call or is replied.
        if !call.objects.is_empty() && call.code != QUERY_INTENT_ACTIVITIES {
            return Err(unanswered("objects in a request"));
        }
        // These routes own their whole reply, including the status word.
        match call.code {
            GET_PACKAGE_INFO | GET_APPLICATION_INFO | GET_ACTIVITY_INFO | GET_RECEIVER_INFO
            | GET_SERVICE_INFO | GET_PROVIDER_INFO => {
                return self.info(call, &mut request);
            }
            code if NAMED.contains(&code) => return self.named(call, &mut request),
            _ => {}
        }
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            RESOLVE_CONTENT_PROVIDER => {
                self.own_provider(call, &mut request, &mut reply)?;
            }
            GET_INSTALLED_PACKAGES | GET_INSTALLED_APPLICATIONS => {
                self.installed_list(call, &mut request, &mut reply)?;
            }
            QUERY_CONTENT_PROVIDERS => {
                self.own_providers(call, &mut request, &mut reply)?;
            }
            RESOLVE_SERVICE | QUERY_INTENT_SERVICES | QUERY_INTENT_RECEIVERS => {
                self.own_services(call, &mut request, &mut reply)?;
            }
            SET_COMPONENT_ENABLED_SETTING | GET_COMPONENT_ENABLED_SETTING => {
                self.component_setting(call, &mut request, &mut reply)?;
            }
            QUERY_INTENT_CONTENT_PROVIDERS => {
                use crate::android::intent::Intent;
                if request.i32().map_err(malformed)? != 1 {
                    return Err(unanswered("missing provider intent"));
                }
                let mut intent = Intent::read(&mut request).map_err(|e| {
                    if e.kind() == io::ErrorKind::Unsupported {
                        unanswered("provider intent shape")
                    } else {
                        malformed(e)
                    }
                })?;
                let resolved = request.nullable_string().map_err(malformed)?;
                let flags = request.i64().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&mut request)?;
                let action = intent
                    .action
                    .take()
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| unanswered("missing provider action"))?;
                let plain = Intent {
                    content_user_hint: -2,
                    ..Default::default()
                };
                if user != 0
                    || flags != 0
                    || resolved.is_some()
                    || intent != plain
                    || call.uid < FIRST_APPLICATION_UID
                    || !self
                        .packages
                        .iter()
                        .any(|p| p.state.app_id as u32 == call.uid)
                    || self
                        .packages
                        .iter()
                        .any(|p| p.manifest.declared.provider_filter)
                {
                    return Err(unanswered("provider query outside simple action profile"));
                }
                let product =
                    (self.system)().ok_or_else(|| unanswered("provider filter inventory"))?;
                if product.provider_actions.contains(&action.as_str()) {
                    return Err(unanswered("provider action needs resolution"));
                }
                // A complete inventory excludes a match. No provider acquisition.
                reply.i32(1).i32(0);
            }
            QUERY_INTENT_ACTIVITIES => self.own_activities(call, &mut request, &mut reply)?,
            code if others::IDENTITY.contains(&code) => {
                self.identity(call, &mut request, &mut reply)?;
            }
            GET_PACKAGES_FOR_UID => {
                let uid = request.i32().map_err(malformed)? as u32;
                finish(&mut request)?;
                let other = (self.others.iter())
                    .find(|other| other.installed.state.app_id as u32 == uid)
                    .filter(|_| call.uid >= FIRST_APPLICATION_UID);
                if let Some(other) = other {
                    reply.i32(1).string(&other.installed.manifest.package);
                    return Ok(reply.bytes);
                }
                if uid != call.uid || uid < FIRST_APPLICATION_UID {
                    // Visibility of other UIDs needs the system packages.
                    return Err(unanswered(format!("packages of uid {uid}")));
                }
                let names: Vec<&str> = self
                    .packages
                    .iter()
                    .filter(|p| p.state.app_id as u32 == uid)
                    .map(|p| p.manifest.package.as_str())
                    .collect();
                if names.is_empty() {
                    return Err(unanswered(format!("packages of uid {uid}")));
                }
                reply.i32(names.len() as i32);
                for name in names {
                    reply.string(name);
                }
            }
            GET_SYSTEM_AVAILABLE_FEATURES => {
                finish(&mut request)?;
                let features = self
                    .features
                    .as_ref()
                    .map_err(|_| unanswered("system feature inventory"))?;
                let items: Vec<parcel_info::FeatureInfo> = features
                    .iter()
                    .map(|(name, version)| parcel_info::FeatureInfo {
                        name: Some(name.to_owned()),
                        version,
                        req_gl_es_version: 0,
                        flags: 0,
                    })
                    .collect();
                reply.i32(1).i32(items.len() as i32);
                if !items.is_empty() {
                    reply.string("android.content.pm.FeatureInfo");
                }
                for item in &items {
                    reply.i32(1);
                    item.write_to(&mut reply);
                }
            }
            HAS_SYSTEM_FEATURE => {
                let name = request.string().map_err(malformed)?;
                let version = request.i32().map_err(malformed)?;
                finish(&mut request)?;
                reply.i32(i32::from(
                    self.features
                        .as_ref()
                        .map_err(|_| unanswered("system feature inventory"))?
                        .has(&name, version),
                ));
            }
            GET_PERMISSION_CONTROLLER_PACKAGE_NAME => {
                finish(&mut request)?;
                reply.string(
                    (self.system)()
                        .ok_or_else(|| unanswered("permission controller role"))?
                        .permission_controller,
                );
            }
            GET_SDK_SANDBOX_PACKAGE_NAME => {
                finish(&mut request)?;
                reply.string(
                    (self.system)()
                        .ok_or_else(|| unanswered("SDK sandbox role"))?
                        .sdk_sandbox,
                );
            }
            GET_PROPERTY => self.property(call, &mut request, &mut reply)?,
            QUERY_PROPERTY => self.query_property(call, &mut request, &mut reply)?,
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(reply.bytes)
    }
}

fn finish(request: &mut Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(Refusal::Exception(
            EX_BAD_PARCELABLE,
            "trailing request data".into(),
        ))
    }
}

impl Service for PackageAuthority {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "package-authority: unknown code={} uid={}",
                call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            _ => match self.dispatch(call) {
                Ok(bytes) => return Parcel::new(bytes, Vec::new()),
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "package-authority: unanswered code={} uid={} exception={exception} reason={reason}",
                        call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    // notifyDexLoad records secondary dex use for background dexopt, which
    // this runtime does not run; the app observes nothing either way.
    fn oneway(&mut self, call: &Call<'_>) {
        let mut request = Reader::new(call.parcel);
        if call.code != NOTIFY_DEX_LOAD || request.interface(DESCRIPTOR).is_err() {
            eprintln!(
                "package-authority: unanswered oneway code={} uid={}",
                call.code, call.uid
            );
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if node == NODE
            && (ANSWERED.contains(&code)
                || NAMED.contains(&code)
                || others::IDENTITY.contains(&code)
                || matches!(code, PING | INTERFACE))
        {
            0
        } else {
            STATUS_CODE
        }
    }
}

#[cfg(test)]
pub(crate) fn captured_packages() -> PackageAuthority {
    tests::authority(Default::default())
}

#[cfg(test)]
mod tests {
    use super::super::{inspection, system_config};
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    };

    const CAPTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quickcore/r1-counter-captures.txt"
    ));
    const UID: u32 = 10009;

    fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.split(' ')
            .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    /// Request and reply pairs the app exchanged with the reference.
    fn exchanges() -> Vec<(u32, Vec<u8>, Option<Vec<u8>>)> {
        let lines: Vec<&str> = CAPTURES.lines().collect();
        lines
            .iter()
            .filter(|line| {
                field(line, "dir") == Some("request")
                    && field(line, "interface") == Some(DESCRIPTOR)
            })
            .map(|line| {
                let id = field(line, "id").unwrap();
                let reply = lines.iter().find(|reply| {
                    field(reply, "dir") == Some("reply") && field(reply, "id") == Some(id)
                });
                (
                    field(line, "code").unwrap().parse().unwrap(),
                    hex(field(line, "hex").unwrap()),
                    reply.map(|reply| hex(field(reply, "hex").unwrap())),
                )
            })
            .collect()
    }

    pub(super) fn authority(clock: Arc<AtomicI64>) -> PackageAuthority {
        let apk = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/visual-probes/build/counter-unsigned.apk"
        );
        let manifest = inspection::inspect_file(std::path::Path::new(apk))
            .unwrap()
            .manifest;
        let first = [
            0x0d, 0x18, 0x90, 0x65, 0xe5, 0xd5, 0xa7, 0xc2, 0x90, 0x5e, 0x05, 0x00, 0x52, 0xdd,
            0x15, 0x14,
        ];
        let second = [
            0x17, 0xf1, 0x1b, 0x05, 0x4f, 0xb5, 0x8a, 0xbf, 0x43, 0x1d, 0xb3, 0x45, 0xee, 0xa6,
            0x53, 0xe1,
        ];
        let mut features = system_config::Collector::new(false);
        features
            .read(
                "<permissions><privapp-permissions package=\"p\"/></permissions>",
                system_config::Partition::Platform,
            )
            .unwrap();
        PackageAuthority {
            low_ram: false,
            single_app_image: false,
            requested: Vec::new(),
            can_install_packages: false,
            store: false,
            microg_compat_enabled: false,
            others: Vec::new(),
            packages: vec![Installed {
                manifest,
                libraries: None,
                signing: None,
                install_source: InstallSource::default(),
                state: PackageState {
                    code_path: app_info::code_path("dev.aether.probes.counter", &first, &second),
                    app_id: UID as i32,
                    se_info: app_info::default_se_info(10000),
                    primary_cpu_abi: None,
                    first_install_time: 1_797_572_248_884,
                    last_update_time: 1_797_572_248_884,
                    stopped: false,
                    splits: Vec::new(),
                },
            }],
            features: FeatureTable::new(Box::new(move || {
                Ok(features
                    .finish(&system_config::DeviceState::default())
                    .features)
            })),
            system: || {
                Some(SystemPackages {
                    sdk_sandbox: "com.android.sdksandbox",
                    permission_controller: "com.android.permissioncontroller",
                    provider_actions: &[],
                    properties: &[],
                })
            },
            uptime_millis: Box::new(move || Ok(clock.load(Ordering::Relaxed))),
            save_components: Box::new(|_| Err(io::ErrorKind::ReadOnlyFilesystem.into())),
            ends_app: false,
        }
    }

    fn call<'a>(code: u32, uid: u32, parcel: &'a [u8]) -> Call<'a> {
        Call {
            node: NODE,
            pid: 2,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            code,
            uid,
            parcel,
            objects: &[],
        }
    }

    /// The timestamp the reference wrote, so a reply can be compared whole.
    fn timestamp(code: u32, reply: &[u8]) -> i64 {
        match code {
            GET_APPLICATION_INFO => {
                parcel_info::read_application_reply(reply)
                    .unwrap()
                    .unwrap()
                    .create_timestamp
            }
            GET_PACKAGE_INFO => {
                parcel_info::read_package_reply(reply)
                    .unwrap()
                    .unwrap()
                    .application_info
                    .unwrap()
                    .create_timestamp
            }
            _ => 0,
        }
    }

    /// The captured session had no SystemUI to publish the overlay.
    fn with_overlays(code: u32, reply: &[u8]) -> Vec<u8> {
        match code {
            GET_APPLICATION_INFO => {
                let app = parcel_info::read_application_reply(reply).unwrap();
                parcel_info::application_reply(app.map(themed).as_ref())
            }
            GET_PACKAGE_INFO => {
                let mut info = parcel_info::read_package_reply(reply).unwrap().unwrap();
                info.application_info = info.application_info.map(themed);
                parcel_info::package_reply(Some(&info))
            }
            _ => reply.to_vec(),
        }
    }

    #[test]
    fn captured_requests_get_the_captured_replies() {
        let clock = Arc::new(AtomicI64::new(0));
        let mut authority = authority(clock.clone());
        let exchanges = exchanges();
        let mut answered = BTreeSet::new();
        for (code, request, reply) in &exchanges {
            let call = call(*code, UID, request);
            match reply {
                Some(expected) => {
                    clock.store(timestamp(*code, expected), Ordering::Relaxed);
                    assert_eq!(authority.reply_flags(NODE, *code), 0);
                    let built = authority.answer(&call);
                    assert_eq!(built.bytes, with_overlays(*code, expected), "code {code}");
                    assert!(built.offsets.is_empty());
                    answered.insert(*code);
                }
                None => {
                    assert_eq!(*code, NOTIFY_DEX_LOAD, "only the oneway lacks a reply");
                    authority.oneway(&call);
                }
            }
        }
        let expected: BTreeSet<u32> = ANSWERED
            .into_iter()
            .filter(|code| {
                !matches!(
                    *code,
                    NOTIFY_DEX_LOAD
                        | GET_PROPERTY
                        | GET_ACTIVITY_INFO
                        | GET_RECEIVER_INFO
                        | GET_SERVICE_INFO
                        | GET_PROVIDER_INFO
                        | RESOLVE_CONTENT_PROVIDER
                        | QUERY_CONTENT_PROVIDERS
                        | SET_COMPONENT_ENABLED_SETTING
                        | GET_COMPONENT_ENABLED_SETTING
                        | QUERY_INTENT_CONTENT_PROVIDERS
                        | QUERY_INTENT_ACTIVITIES
                        | RESOLVE_SERVICE
                        | QUERY_INTENT_SERVICES
                        | QUERY_INTENT_RECEIVERS
                        | GET_INSTALLED_PACKAGES
                        | GET_INSTALLED_APPLICATIONS
                        | GET_SYSTEM_AVAILABLE_FEATURES
                        | GET_PERMISSION_CONTROLLER_PACKAGE_NAME
                )
            })
            .collect();
        // G5 excludes notifyDexLoad (oneway). G10 counts component lookups without payloads.
        assert_eq!(answered, expected);
    }

    #[test]
    fn optional_library_proof_reaches_only_owned_package_metadata() -> io::Result<()> {
        use super::super::axml::{Attribute, Value};
        let mut owner = captured_packages();
        let record = &mut owner.packages[0];
        let baseline = record.application_info(0, 0)?;
        let package = record.manifest.package.clone();
        let library = |name: &str| {
            vec![
                Attribute {
                    namespace: Some("http://schemas.android.com/apk/res/android".into()),
                    name: "name".into(),
                    resource_id: Some(0x0101_0003),
                    value: Value::Str(name.into()),
                },
                Attribute {
                    namespace: Some("http://schemas.android.com/apk/res/android".into()),
                    name: "required".into(),
                    resource_id: Some(0x0101_028e),
                    value: Value::Bool(false),
                },
            ]
        };
        record.manifest.declared.requested_java_libraries = vec![library("example.absent")];
        let request = |name: &str, flags| {
            let mut writer = Writer::default();
            writer.interface(DESCRIPTOR).string(name).i64(flags).i32(0);
            writer.bytes
        };
        let own = request(&package, 0);
        for code in [GET_APPLICATION_INFO, GET_PACKAGE_INFO] {
            assert_eq!(
                exception(&owner.answer(&call(code, UID, &own)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }

        let record = &mut owner.packages[0];
        record.libraries = Some(
            system_config::Collector::new(false)
                .resolve_absent_optional_libraries(&record.manifest, &[])?,
        );
        let reply = owner.answer(&call(GET_APPLICATION_INFO, UID, &own));
        let application = parcel_info::read_application_reply(&reply.bytes)?.unwrap();
        assert_eq!(application, baseline);
        assert!(application.shared_library_files.is_none());
        let reply = owner.answer(&call(GET_PACKAGE_INFO, UID, &own));
        let metadata = parcel_info::read_package_reply(&reply.bytes)?.unwrap();
        assert_eq!(metadata.application_info, Some(application));
        for code in [GET_APPLICATION_INFO, GET_PACKAGE_INFO] {
            for (uid, bytes) in [
                (UID + 1, own.clone()),
                (UID, request("com.android.settings", 0)),
                (UID, request(&package, 0x100)),
            ] {
                assert_eq!(
                    exception(&owner.answer(&call(code, uid, &bytes)).bytes),
                    EX_UNSUPPORTED_OPERATION
                );
            }
        }
        owner.packages[0].manifest.declared.requested_java_libraries =
            vec![library("example.different")];
        for code in [GET_APPLICATION_INFO, GET_PACKAGE_INFO] {
            assert_eq!(
                exception(&owner.answer(&call(code, UID, &own)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
        Ok(())
    }

    #[test]
    fn own_search_model_refuses_foreign_identities_and_preserves_absence() {
        let mut owner = authority(Default::default());
        let manifest = &owner.packages[0].manifest;
        let package = manifest.package.clone();
        let class = manifest.launcher_activity.clone().unwrap();
        assert_eq!(
            owner.own_searchability(UID, &package, &class).unwrap(),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            owner
                .own_searchability(UID, &package, "dev.aether.probes.counter.Missing")
                .unwrap(),
            SearchLookup::MissingComponent
        );
        for (uid, name) in [
            (UID, "dev.other.app"),
            (UID + 1, package.as_str()),
            (UID + 100_000, package.as_str()),
        ] {
            assert_eq!(
                owner
                    .own_searchability(uid, name, &class)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::PermissionDenied
            );
        }
        owner.packages[0].manifest.declared.search = None;
        assert_eq!(
            owner.own_searchability(UID, &package, &class).unwrap(),
            SearchLookup::Unknown
        );
        // Without an offer, the pure model does not add a package Binder transaction.
        assert_eq!(owner.reply_flags(NODE, 1), STATUS_CODE);
    }

    #[test]
    fn an_unavailable_clock_does_not_invent_an_application_timestamp() {
        let mut authority = authority(Arc::new(AtomicI64::new(0)));
        authority.uptime_millis = Box::new(|| Err(io::ErrorKind::Unsupported.into()));
        let (code, request, _) = exchanges()
            .into_iter()
            .find(|(code, _, _)| *code == GET_APPLICATION_INFO)
            .unwrap();
        let reply = authority.answer(&call(code, UID, &request));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
    }

    fn exception(reply: &[u8]) -> i32 {
        Reader::new(reply).i32().unwrap()
    }

    #[test]
    fn activity_queries_use_only_the_callers_manifest() {
        let mut owner = authority(Arc::new(AtomicI64::new(42)));
        owner.low_ram = true;
        owner.features = FeatureTable::new(Box::new(|| panic!("unexpected feature lookup")));
        owner.system = || panic!("unexpected system inventory");
        let manifest = &owner.packages[0].manifest;
        let class = manifest.launcher_activity.clone().unwrap();
        let package = manifest.package.clone();
        let query = |name: &str, flags, user| {
            let mut request = Writer::default();
            request
                .interface(DESCRIPTOR)
                .i32(1)
                .string(&package)
                .string(name)
                .i64(flags)
                .i32(user);
            request.bytes
        };
        for flags in [0, 0x40000, 0xc0000, 0x10000000] {
            let reply = owner.answer(&call(GET_ACTIVITY_INFO, UID, &query(&class, flags, 0)));
            let mut reader = Reader::new(&reply.bytes);
            assert_eq!(reader.i32().unwrap(), 0);
            assert_eq!(reader.i32().unwrap(), 1);
            let info = parcel_info::ActivityInfo::read_from(&mut reader).unwrap();
            assert!(reader.is_empty());
            assert_eq!(info.component.item.name.as_ref(), Some(&class));
            assert_eq!(info.component.application.create_timestamp, 42);
            assert_eq!(info.task_affinity, info.component.application.task_affinity);
            assert_eq!(info.max_recents, 6);
        }
        let filtered = owner.answer(&call(GET_ACTIVITY_INFO, UID, &query(&class, 0x80000, 0)));
        assert_eq!(filtered.bytes, [0; 8]);
        for (uid, bytes) in [
            (UID + 1, query(&class, 0, 0)),
            (UID, query(&class, 0, 1)),
            (UID, query("unknown", 0, 0)),
            (UID, query(&class, 1 << 42, 0)),
        ] {
            assert_eq!(
                exception(&owner.answer(&call(GET_ACTIVITY_INFO, uid, &bytes)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
        let mut trailing = query(&class, 0, 0);
        trailing.push(0);
        let mut missing = Writer::default();
        missing.interface(DESCRIPTOR).i32(0);
        for bytes in [trailing, missing.bytes] {
            assert_eq!(
                exception(&owner.answer(&call(GET_ACTIVITY_INFO, UID, &bytes)).bytes),
                EX_BAD_PARCELABLE
            );
        }
    }

    #[test]
    fn missing_package_requires_a_reviewed_single_app_installation() {
        let mut service = authority(Arc::new(AtomicI64::new(0)));
        service.uptime_millis = Box::new(|| panic!("absence has no timestamp"));
        let query = |s: &mut PackageAuthority, uid, name: &str, flags, user| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).string(name).i64(flags).i32(user);
            s.answer(&call(GET_PACKAGE_INFO, uid, &w.bytes))
        };
        let absent = "dev.test.missing";
        let refused = |reply: Parcel| assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        refused(query(&mut service, UID, absent, 0, 0));
        service.single_app_image = true;
        assert_eq!(query(&mut service, UID, absent, 0, 0).bytes, [0; 8]);
        refused(query(&mut service, UID + 1, absent, 0, 0));
        refused(query(&mut service, UID, absent, 0, 1));
        // GoogleApiAvailability asks for signatures of uninstalled packages.
        for flags in [0x2000, 0x2040, !0x40_0000] {
            assert_eq!(query(&mut service, UID, absent, flags, 0).bytes, [0; 8]);
        }
        // r1 checks who may ask about every user before it looks for the app.
        let any_user = query(&mut service, UID, absent, 0x40_0000, 0);
        assert_eq!(exception(&any_user.bytes), EX_SECURITY);
        service.store = true;
        assert_eq!(query(&mut service, UID, absent, 0x40_0000, 0).bytes, [0; 8]);
        service.store = false;
        refused(query(&mut service, UID, "dev..test", 0, 0));
        for name in SYSTEM_PACKAGE_NAMES {
            refused(query(&mut service, UID, name, 0, 0));
        }
        service.system = || None;
        refused(query(&mut service, UID, absent, 0, 0));
    }

    #[test]
    fn service_absence_requires_complete_own_names_but_no_clock() {
        let mut owner = authority(Arc::new(AtomicI64::new(0)));
        owner.uptime_millis = Box::new(|| panic!("service absence needs no timestamp"));
        owner.features = FeatureTable::new(Box::new(|| panic!("no feature inventory")));
        owner.system = || panic!("no system inventory");
        let query = |name: &str, user, flags| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR)
                .i32(1)
                .string("dev.aether.probes.counter")
                .string(name)
                .i64(flags)
                .i32(user);
            w.bytes
        };
        let absent = query("a.b.Absent", 0, 0x280);
        assert_eq!(
            owner.answer(&call(GET_SERVICE_INFO, UID, &absent)).bytes,
            [0; 8]
        );
        for (uid, bytes) in [
            (UID + 1, absent.clone()),
            (UID, query("Absent", 1, 0)),
            (UID, query("Absent", 0, 1 << 42)),
            (UID, query("", 0, 0)),
        ] {
            assert_eq!(
                exception(&owner.answer(&call(GET_SERVICE_INFO, uid, &bytes)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
        owner.packages[0].manifest.services += 1;
        assert_eq!(
            exception(&owner.answer(&call(GET_SERVICE_INFO, UID, &absent)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
        owner.packages[0]
            .manifest
            .declared
            .service_names
            .push("a.b.Absent".into());
        assert_eq!(
            exception(&owner.answer(&call(GET_SERVICE_INFO, UID, &absent)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
    }

    #[test]
    fn private_activity_uses_bound_process_without_changing_package_default() {
        use super::super::axml::{Attribute, Value};
        let mut owner = authority(Arc::new(AtomicI64::new(42)));
        let mut manifest = crate::android::package::inspection_for_tests::calculator();
        let class = "org.fossify.commons.activities.AboutActivity";
        let index = manifest
            .activity_declarations
            .iter()
            .position(|a| a.name == class)
            .unwrap();
        let (_, attrs) = manifest
            .declared
            .explicit_activities
            .iter_mut()
            .find(|(i, _)| *i == index)
            .unwrap();
        attrs.push(Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: "process".into(),
            resource_id: Some(0x0101_0011),
            value: Value::Str(":ui".into()),
        });
        let package = manifest.package.clone();
        let ui = format!("{package}:ui");
        owner.packages[0].state.code_path = app_info::code_path(&package, &[1; 16], &[2; 16]);
        owner.packages[0].manifest = manifest;
        let mut app = owner.packages[0].application_info(0, 0).unwrap();
        let child = owner.own_activity(&app, &ui, class).unwrap();
        assert!(!child.component.exported);
        assert_eq!(child.component.process_name.as_ref(), Some(&ui));
        assert_eq!(
            child.component.application.process_name.as_ref(),
            Some(&package)
        );
        assert!(owner.own_activity(&app, &package, class).is_err());
        assert!(
            owner
                .own_activity(&app, &format!("{package}:remote"), class)
                .is_err()
        );
        assert!(
            owner
                .own_activity(&app, &ui, "org.fossify.math.activities.SettingsActivity")
                .is_err()
        );
        app.uid += 1;
        assert!(owner.own_activity(&app, &ui, class).is_err());
    }

    #[test]
    fn provider_query_from_the_calculator_manifest() {
        let mut owner = authority(Arc::new(AtomicI64::new(42)));
        let manifest = crate::android::package::inspection_for_tests::calculator();
        assert_eq!(manifest.package, "org.fossify.math");
        owner.packages[0].state.code_path =
            app_info::code_path(&manifest.package, &[1; 16], &[2; 16]);
        assert_eq!(
            manifest.declared.service_names,
            ["androidx.room.MultiInstanceInvalidationService"]
        );
        owner.packages[0].manifest = manifest;
        let main = "org.fossify.math.activities.MainActivity";
        for flags in [0x100c0000, 0x100c0280] {
            let mut query = Writer::default();
            query
                .interface(DESCRIPTOR)
                .i32(1)
                .string("org.fossify.math")
                .string(main)
                .i64(flags)
                .i32(0);
            let reply = owner.answer(&call(GET_ACTIVITY_INFO, UID, &query.bytes));
            let mut reader = Reader::new(&reply.bytes);
            assert_eq!(reader.i32().unwrap(), 0);
            assert_eq!(reader.i32().unwrap(), 1);
            let info = parcel_info::ActivityInfo::read_from(&mut reader).unwrap();
            assert!(reader.is_empty());
            assert_eq!(info.component.item.name.as_deref(), Some(main));
            assert!(!info.component.exported);
            let app = &info.component.application;
            let process = app.process_name.as_deref().unwrap();
            for (class, exported, label) in [
                (
                    "org.fossify.math.activities.SettingsActivity",
                    true,
                    0x7f1103f8,
                ),
                (
                    "org.fossify.commons.activities.AboutActivity",
                    false,
                    0x7f11001c,
                ),
            ] {
                let child = owner.own_activity(app, process, class).unwrap();
                assert_eq!(child.component.exported, exported);
                assert_eq!(child.component.item.label_res, label);
                assert_eq!(child.parent_activity_name.as_deref(), Some(main));
                assert_eq!(child.config_changes, 0x83);
                let mut foreign = app.clone();
                foreign.uid += 1;
                assert!(owner.own_activity(&foreign, process, class).is_err());
            }
            let widget = owner
                .own_activity(app, process, "org.fossify.math.activities.WidgetConfigureActivity")
                .unwrap();
            assert_eq!(widget.theme, 0x7f120221);
            assert_eq!(widget.screen_orientation, 1);
            assert!(widget.component.exported);
            let launcher = owner.packages[0]
                .manifest
                .launcher_activity
                .as_deref()
                .unwrap();
            // An app may open its own launcher entry, alias or not.
            let entry = owner.own_activity(app, process, launcher).unwrap();
            assert_eq!(entry.component.item.name.as_deref(), Some(launcher));
            assert_eq!(info.task_affinity, info.component.application.task_affinity);
            assert_eq!(
                exception(
                    &owner
                        .answer(&call(GET_ACTIVITY_INFO, UID + 1, &query.bytes))
                        .bytes
                ),
                EX_UNSUPPORTED_OPERATION
            );
        }
        let mut find = Writer::default();
        find.interface(DESCRIPTOR).i32(1);
        crate::android::intent::Intent {
            action: Some("androidx.content.action.LOAD_EMOJI_FONT".into()),
            content_user_hint: -2,
            ..Default::default()
        }
        .write(&mut find);
        find.i32(-1).i64(0).i32(0);
        assert_eq!(
            owner
                .answer(&call(QUERY_INTENT_CONTENT_PROVIDERS, UID, &find.bytes))
                .bytes,
            [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
        );
        let mut missing = Writer::default();
        missing
            .interface(DESCRIPTOR)
            .i32(1)
            .string("org.fossify.math")
            .string("j.E")
            .i64(0x280)
            .i32(0);
        assert_eq!(
            owner
                .answer(&call(GET_SERVICE_INFO, UID, &missing.bytes))
                .bytes,
            [0; 8]
        );
        let mut query = Writer::default();
        query
            .interface(DESCRIPTOR)
            .i32(1)
            .string("org.fossify.math")
            .string("androidx.startup.InitializationProvider")
            .i64(app_info::GET_META_DATA)
            .i32(0);
        assert_eq!(
            exception(
                &owner
                    .answer(&call(GET_PROVIDER_INFO, UID + 1, &query.bytes))
                    .bytes
            ),
            EX_UNSUPPORTED_OPERATION
        );
        let reply = owner.answer(&call(GET_PROVIDER_INFO, UID, &query.bytes));
        let mut reader = Reader::new(&reply.bytes);
        assert_eq!(reader.i32().unwrap(), 0);
        assert_eq!(reader.i32().unwrap(), 1);
        let info = parcel_info::ProviderInfo::read_from(&mut reader).unwrap();
        assert!(reader.is_empty());
        assert_eq!(
            info.authority.as_deref(),
            Some("org.fossify.math.androidx-startup")
        );
        assert!(!info.component.exported);
        let mut resolve = |authority: &str, uid| {
            let mut query = Writer::default();
            query.interface(DESCRIPTOR).string(authority);
            query.i64(app_info::GET_META_DATA).i32(0);
            let reply = owner.answer(&call(RESOLVE_CONTENT_PROVIDER, uid, &query.bytes));
            reply.bytes.clone()
        };
        // One that no app of the session has.
        assert_eq!(resolve("com.google.android.gms.chimera", UID), [0; 8]);
        // The same component, by its authority.
        assert_eq!(
            resolve("org.fossify.math.androidx-startup", UID),
            reply.bytes
        );
        for (authority, uid) in [
            ("org.fossify.math.androidx-startup", UID + 1),
            ("settings", UID),
            ("com.android.contacts", UID),
        ] {
            assert_eq!(
                exception(&resolve(authority, uid)),
                EX_UNSUPPORTED_OPERATION
            );
        }
        // The same one again, in a list of the whole package or of its process.
        let mut list = |process: Option<&str>, uid: u32| {
            let mut query = Writer::default();
            query.interface(DESCRIPTOR);
            match process {
                Some(name) => query.string(name),
                None => query.i32(-1),
            };
            query.i32(uid as i32).i64(app_info::GET_META_DATA);
            query.i32(-1);
            let reply = owner.answer(&call(QUERY_CONTENT_PROVIDERS, UID, &query.bytes));
            let mut reader = Reader::new(&reply.bytes);
            assert_eq!((reader.i32().unwrap(), reader.i32().unwrap()), (0, 1));
            let count = reader.i32().unwrap();
            if count > 0 {
                assert_eq!(reader.string().unwrap(), "android.content.pm.ProviderInfo");
            }
            let found: Vec<_> = (0..count)
                .map(|_| {
                    assert_eq!(reader.i32().unwrap(), 1);
                    parcel_info::ProviderInfo::read_from(&mut reader).unwrap()
                })
                .collect();
            assert!(reader.is_empty());
            found
        };
        assert!(list(None, 0).contains(&info));
        assert_eq!(list(Some("org.fossify.math"), UID), list(None, 0));
        assert!(list(Some("org.fossify.math"), UID + 1).is_empty());
        assert!(list(Some("other"), UID).is_empty());
        let offered =
            app_info::binding_providers(&owner.packages[0].manifest, &info.component.application)
                .unwrap()
                .remove(0);
        assert_eq!(offered.authority, info.authority);
        assert_eq!(offered.component.item.name, info.component.item.name);
        assert!(offered.component.item.metadata.is_none());
        assert_eq!(offered.uri_permission_patterns, Some(vec![]));
        assert!(info.uri_permission_patterns.is_none());
        let metadata = info.component.item.metadata.unwrap();
        assert_eq!(metadata.len(), 3);
        for class in [
            "androidx.emoji2.text.EmojiCompatInitializer",
            "androidx.lifecycle.ProcessLifecycleInitializer",
            "androidx.profileinstaller.ProfileInstallerInitializer",
        ] {
            assert!(metadata.contains(&(class.into(), "androidx.startup".into())));
        }
    }

    #[test]
    fn an_app_turns_only_its_own_components_on_or_off() {
        use std::sync::Mutex;
        let mut owner = authority(Arc::new(AtomicI64::new(42)));
        let saved = Arc::new(Mutex::new(String::new()));
        let kept = saved.clone();
        owner.save_components = Box::new(move |record| {
            *kept.lock().unwrap() = record.to_owned();
            Ok(())
        });
        let package = owner.packages[0].manifest.package.clone();
        let class = owner.packages[0].manifest.launcher_activity.clone();
        let class = class.unwrap();
        let get = |owner: &mut PackageAuthority, name: &str, class: &str| {
            let mut request = Writer::default();
            (request.interface(DESCRIPTOR).i32(1)).string(name);
            request.string(class).i32(0);
            let request = call(GET_COMPONENT_ENABLED_SETTING, UID, &request.bytes);
            owner.answer(&request).bytes.clone()
        };
        let set = |owner: &mut PackageAuthority, name: &str, class: &str, state, flags| {
            let mut request = Writer::default();
            (request.interface(DESCRIPTOR).i32(1)).string(name);
            (request.string(class).i32(state).i32(flags).i32(0)).string(name);
            let request = call(SET_COMPONENT_ENABLED_SETTING, UID, &request.bytes);
            exception(&owner.answer(&request).bytes)
        };
        assert_eq!(get(&mut owner, &package, &class), [0; 8]);
        assert_eq!(set(&mut owner, &package, &class, 1, DONT_KILL_APP), 0);
        assert_eq!(*saved.lock().unwrap(), format!("{class} 1\n"));
        assert_eq!(get(&mut owner, &package, &class), [0, 0, 0, 0, 1, 0, 0, 0]);
        // The same state again ends nothing.
        assert_eq!(set(&mut owner, &package, &class, 1, 0), 0);
        for (name, class, state, flags, refused) in [
            (&*package, &*class, 5, 0, EX_ILLEGAL_ARGUMENT),
            (&*package, "dev.Missing", 1, 1, EX_ILLEGAL_ARGUMENT),
            ("other.app", &*class, 1, 0, EX_SECURITY),
        ] {
            assert_eq!(set(&mut owner, name, class, state, flags), refused);
        }
        assert!(!owner.ends_app);
        // A new state is kept before the app ends.
        assert_eq!(set(&mut owner, &package, &class, 2, 0), 0);
        assert!(owner.ends_app);
        assert_eq!(*saved.lock().unwrap(), format!("{class} 2\n"));
        assert_eq!(set(&mut owner, &package, &class, 1, DONT_KILL_APP), 0);
        // The next session reads it back, and only a whole record.
        let record = saved.lock().unwrap().clone();
        let mut next = authority(Arc::new(AtomicI64::new(42)));
        let manifest = &mut next.packages[0].manifest;
        manifest.restore_component_states(&record).unwrap();
        assert_eq!(manifest.component_state(&class), 1);
        for damaged in ["A", "A 0\n", "A 9\n", "A 1\nA 2\n"] {
            assert!(manifest.restore_component_states(damaged).is_err());
        }
        // One that cannot be kept does not change.
        let refused = set(&mut next, &package, &class, 2, DONT_KILL_APP);
        assert_eq!(refused, EX_UNSUPPORTED_OPERATION);
        assert_eq!(get(&mut next, &package, &class)[4], 1);
        assert_eq!(set(&mut owner, &package, &class, 0, DONT_KILL_APP), 0);
        assert!(saved.lock().unwrap().is_empty());
    }

    #[test]
    fn an_app_finds_its_own_launch_entry_and_nothing_else() {
        use super::super::{ACTION_MAIN, CATEGORY_INFO, CATEGORY_LAUNCHER};
        use crate::android::intent::Intent;
        const APP: &str = "dev.aether.probes.counter";
        let mut owner = authority(Arc::new(AtomicI64::new(7)));
        let query = |category: &str, package: Option<&str>, flags, user| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            Intent {
                action: Some(ACTION_MAIN.into()),
                package: package.map(Into::into),
                categories: vec![category.into()],
                content_user_hint: -2,
                ..Default::default()
            }
            .write(&mut w);
            w.i32(-1).i64(flags).i32(user);
            w.bytes
        };
        let code = QUERY_INTENT_ACTIVITIES;
        let empty = [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
        let info = query(CATEGORY_INFO, Some(APP), 0, 0);
        assert_eq!(owner.answer(&call(code, UID, &info)).bytes, empty);

        // No filter of the app has this action, whatever else is asked.
        let listener = |package: Option<&str>| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            Intent {
                action: Some("android.intent.action.PROCESS_TEXT".into()),
                package: package.map(Into::into),
                content_user_hint: -2,
                ..Default::default()
            }
            .write(&mut w);
            w.i32(-1).i64(app_info::GET_META_DATA).i32(0);
            w.bytes
        };
        for package in [Some(APP), Some("com.android.vending"), None] {
            let reply = owner.answer(&call(code, UID, &listener(package)));
            assert_eq!(reply.bytes, empty);
        }

        // Intent.createChooser with a result IntentSender: an object in the
        // extras. Only this query may carry one.
        let chooser = {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            let intent = Intent {
                action: Some("android.intent.action.CHOOSER".into()),
                content_user_hint: -2,
                ..Default::default()
            };
            let mut fields = Writer::default();
            intent.write(&mut fields);
            // `write` ends with no extras (-1) and no original intent (0).
            w.bytes.extend(&fields.bytes[..fields.bytes.len() - 8]);
            // Bundle length, magic and an opaque body with the reference.
            w.i32(32).i32(0x4c44_4e42).i32(1);
            for _ in 0..7 {
                w.i32(0x7368_2a85);
            }
            w.i32(0).i32(-1).i64(0x1_0000).i32(0);
            w.bytes
        };
        let at = [chooser.len() as u64 - 48];
        let with_object = |code, parcel| Call {
            objects: &at,
            ..call(code, UID, parcel)
        };
        let reply = owner.answer(&with_object(code, &chooser));
        assert_eq!(reply.bytes, empty);
        for other in [QUERY_INTENT_SERVICES, RESOLVE_SERVICE, GET_PACKAGE_INFO] {
            let reply = owner.answer(&with_object(other, &chooser));
            assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        }

        let main = query(CATEGORY_LAUNCHER, Some(APP), 0, 0);
        let reply = owner.answer(&call(code, UID, &main)).bytes.clone();
        let mut r = Reader::new(&reply);
        assert_eq!([(); 3].map(|()| r.i32().unwrap()), [0, 1, 1]);
        assert_eq!(r.string().unwrap(), "android.content.pm.ResolveInfo");
        assert_eq!([(); 2].map(|()| r.i32().unwrap()), [1, 1]);
        let activity = parcel_info::ActivityInfo::read_from(&mut r).unwrap();
        let item = &activity.component.item;
        assert_eq!(item.package_name.as_deref(), Some(APP));
        assert_eq!(item.name, owner.packages[0].manifest.launcher_activity);
        assert_eq!(
            [(); 6].map(|()| r.i32().unwrap()),
            [0, 0, 0, 0x108000, -1, 0]
        );
        assert_eq!((r.i32().unwrap(), r.string8().unwrap()), (1, None));
        assert_eq!((r.i32().unwrap(), r.string8().unwrap()), (0, None));
        assert_eq!(
            [(); 8].map(|()| r.i32().unwrap()),
            [-2, 0, 0, 0, 0, 0, 0, 0]
        );
        assert!(r.is_empty());

        for (uid, data) in [
            (UID + 1, main.clone()),
            (UID, query(CATEGORY_LAUNCHER, Some(APP), 0, 10)),
        ] {
            assert_eq!(
                exception(&owner.answer(&call(code, uid, &data)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
        // Queries that need a filter match find none.
        for data in [
            query(CATEGORY_LAUNCHER, None, 0, 0),
            query(CATEGORY_LAUNCHER, Some("com.android.settings"), 0, 0),
            query(CATEGORY_LAUNCHER, Some(APP), 0x40, 0),
            query("android.intent.category.HOME", Some(APP), 0, 0),
        ] {
            assert_eq!(owner.answer(&call(code, UID, &data)).bytes, empty);
        }
        let cut = &main[..main.len() - 1];
        assert_eq!(
            exception(&owner.answer(&call(code, UID, cut)).bytes),
            EX_BAD_PARCELABLE
        );
        type Change = fn(&mut super::super::manifest::Declared);
        let listener = listener(Some(APP));
        let changes: [(&[u8], Change); 4] = [
            (&listener, |d| d.activity_actions.push(None)),
            (&main, |d| d.launchers = 2),
            (&main, |d| d.launcher_filter_described = true),
            (&info, |d| d.info_category = true),
        ];
        for (data, change) in changes {
            let declared = owner.packages[0].manifest.declared.clone();
            change(&mut owner.packages[0].manifest.declared);
            assert_eq!(owner.answer(&call(code, UID, data)).bytes, empty);
            owner.packages[0].manifest.declared = declared;
        }
        owner.packages[0].manifest.declared.launchers = 0;
        assert_eq!(owner.answer(&call(code, UID, &main)).bytes, empty);
    }

    #[test]
    fn an_app_finds_its_own_services_by_action_or_name() {
        use crate::android::intent::Intent;
        const APP: &str = "dev.aether.probes.counter";
        let mut owner = authority(Arc::new(AtomicI64::new(7)));
        let manifest = &mut owner.packages[0].manifest;
        super::super::permission_decl::test_service(manifest, "dev.app.Media", "browse");
        let ask = |action: &str, package: Option<&str>, class: Option<&str>, flags, user| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            Intent {
                action: Some(action.into()),
                package: package.map(Into::into),
                component: class.map(|class| (APP.into(), class.into())),
                content_user_hint: -2,
                ..Default::default()
            }
            .write(&mut w);
            w.i32(-1).i64(flags).i32(user);
            w.bytes
        };
        let query = |action: &str, package: Option<&str>, class: Option<&str>, user| {
            ask(action, package, class, 0, user)
        };
        let found = query("browse", Some(APP), None, 0);
        let reply = owner.answer(&call(QUERY_INTENT_SERVICES, UID, &found));
        let mut r = Reader::new(&reply.bytes);
        assert_eq!([(); 3].map(|()| r.i32().unwrap()), [0, 1, 1]);
        assert_eq!(r.string().unwrap(), "android.content.pm.ResolveInfo");
        // One element, and a service in it.
        assert_eq!([(); 2].map(|()| r.i32().unwrap()), [1, 2]);
        let one = owner.answer(&call(RESOLVE_SERVICE, UID, &found));
        let mut o = Reader::new(&one.bytes);
        assert_eq!([(); 3].map(|()| o.i32().unwrap()), [0, 1, 2]);
        let rest = r.position() as usize;
        assert_eq!(reply.bytes[rest..], one.bytes[o.position() as usize..]);
        let named = query("other", None, Some("dev.app.Media"), 0);
        let named = owner.answer(&call(RESOLVE_SERVICE, UID, &named));
        assert_eq!(named.bytes[..8], [0, 0, 0, 0, 1, 0, 0, 0]);
        // MATCH_DEFAULT_ONLY changes nothing for a named service.
        let default = ask("other", None, Some("dev.app.Media"), 0x1_0000, 0);
        let default = owner.answer(&call(RESOLVE_SERVICE, UID, &default));
        assert_eq!(default.bytes, named.bytes);
        for data in [
            query("other", Some(APP), None, 0),
            query("browse", Some("dev.other"), None, 0),
            query("browse", None, Some("dev.app.Gone"), 0),
        ] {
            let none = owner.answer(&call(RESOLVE_SERVICE, UID, &data));
            assert_eq!(none.bytes, [0; 8]);
        }
        // The filter comes back only to who asks for it, with what the answer
        // copies from it either way.
        let manifest = &mut owner.packages[0].manifest;
        super::super::permission_decl::test_service(manifest, "dev.app.First", "browse");
        let filter = &mut manifest.declared.private_services.last_mut().unwrap().filters[0];
        filter.categories = vec!["c".into(), "c".into()];
        (filter.priority, filter.order, filter.icon) = (5, 3, 9);
        filter.label = Some(super::super::axml::Value::Str("L".into()));
        let mut tail = Writer::default();
        (tail.i32(5).i32(0).i32(0x0010_8000).i32(-1)).i32(0).i32(1);
        (tail.string8(Some("L")).i32(9).string8(None)).i32(-2);
        let mut whole = Writer::default();
        whole.i32(1).i32(1).string("browse").i32(1).i32(1).string("c");
        (0..7).for_each(|_| drop(whole.i32(0)));
        (whole.i32(5).i32(0).i32(0).i32(0).i32(0)).i32(3).i32(0).i32(0);
        whole.bytes.extend(&tail.bytes);
        // MATCH_DEFAULT_ONLY leaves out a filter without that category.
        for (default, count) in [(false, 0), (true, 1)] {
            let manifest = &mut owner.packages[0].manifest;
            let filter = &mut manifest.declared.private_services.last_mut().unwrap().filters[0];
            if default {
                filter.categories.push("android.intent.category.DEFAULT".into());
            }
            let data = ask("browse", Some(APP), None, 0x1_0000, 0);
            let reply = owner.answer(&call(QUERY_INTENT_SERVICES, UID, &data));
            let found = i32::from_le_bytes(reply.bytes[8..12].try_into().unwrap());
            assert_eq!(found, count);
        }
        let manifest = &mut owner.packages[0].manifest;
        let filter = &mut manifest.declared.private_services.last_mut().unwrap().filters[0];
        filter.categories.pop();
        for (flags, end) in [(0, &tail.bytes), (0x40, &whole.bytes)] {
            let data = ask("browse", Some(APP), None, flags, 0);
            let reply = owner.answer(&call(RESOLVE_SERVICE, UID, &data));
            // The seven flags at the end are zero.
            let end_of_filter = reply.bytes.len() - 28;
            assert!(reply.bytes[..end_of_filter].ends_with(end));
        }
        for (uid, data) in [
            (UID + 1, found),
            (UID, query("browse", Some(APP), None, 10)),
        ] {
            assert_eq!(
                exception(&owner.answer(&call(QUERY_INTENT_SERVICES, uid, &data)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
    }

    #[test]
    fn implicit_provider_query_requires_proven_absence() {
        use crate::android::intent::Intent;
        let mut owner = authority(Arc::new(AtomicI64::new(0)));
        owner.uptime_millis = Box::new(|| panic!("empty provider list needs no clock"));
        owner.features = FeatureTable::new(Box::new(|| panic!("no feature inventory")));
        let query = |user, flags, package| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).i32(1);
            Intent {
                action: Some("dev.find".into()),
                package,
                content_user_hint: -2,
                ..Default::default()
            }
            .write(&mut w);
            w.i32(-1).i64(flags).i32(user);
            w.bytes
        };
        let bytes = query(0, 0, None);
        let code = QUERY_INTENT_CONTENT_PROVIDERS;
        let reply = owner.answer(&call(code, UID, &bytes));
        assert_eq!(reply.bytes, [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        for (uid, data) in [
            (UID + 1, bytes.clone()),
            (UID, query(1, 0, None)),
            (UID, query(0, 1, None)),
            (UID, query(0, 0, Some("explicit".into()))),
        ] {
            assert_eq!(
                exception(&owner.answer(&call(code, uid, &data)).bytes),
                EX_UNSUPPORTED_OPERATION
            );
        }
        assert_eq!(
            exception(
                &owner
                    .answer(&call(code, UID, &bytes[..bytes.len() - 1]))
                    .bytes
            ),
            EX_BAD_PARCELABLE
        );
        owner.packages[0].manifest.declared.provider_filter = true;
        assert_eq!(
            exception(&owner.answer(&call(code, UID, &bytes)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
        owner.packages[0].manifest.declared.provider_filter = false;
        owner.system = || {
            Some(SystemPackages {
                sdk_sandbox: "",
                permission_controller: "",
                properties: &[],
                provider_actions: &["dev.find"],
            })
        };
        assert_eq!(
            exception(&owner.answer(&call(code, UID, &bytes)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
        owner.system = || None;
        assert_eq!(
            exception(&owner.answer(&call(code, UID, &bytes)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
    }

    #[test]
    fn identity_queries_are_independent_of_both_inventories() {
        let mut owner = captured_packages();
        owner.features = FeatureTable::new(Box::new(|| Err(io::ErrorKind::NotFound.into())));
        owner.system = || None;
        for (code, bytes, expected) in exchanges() {
            if expected.is_none() {
                continue;
            }
            let reply = owner.answer(&call(code, UID, &bytes));
            if matches!(
                code,
                GET_SYSTEM_AVAILABLE_FEATURES
                    | HAS_SYSTEM_FEATURE
                    | QUERY_PROPERTY
                    | GET_SDK_SANDBOX_PACKAGE_NAME
            ) {
                assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
            } else {
                assert_eq!(exception(&reply.bytes), 0);
            }
        }
    }

    #[test]
    fn what_cannot_be_answered_is_refused() {
        let clock = Arc::new(AtomicI64::new(0));
        let mut authority = authority(clock);
        let exchanges = exchanges();
        let request = |code: u32| {
            exchanges
                .iter()
                .find(|(c, ..)| *c == code)
                .map(|(_, request, _)| request.clone())
                .unwrap()
        };
        // Another UID asking for the app, or the app asking for another UID.
        let info = request(GET_APPLICATION_INFO);
        let reply = authority.answer(&call(GET_APPLICATION_INFO, 10010, &info));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        let mut other = Writer::default();
        other
            .interface(DESCRIPTOR)
            .string("com.android.settings")
            .i64(0)
            .i32(0);
        let reply = authority.answer(&call(GET_PACKAGE_INFO, UID, &other.bytes));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        let mut uid = Writer::default();
        uid.interface(DESCRIPTOR).i32(1000);
        let reply = authority.answer(&call(GET_PACKAGES_FOR_UID, UID, &uid.bytes));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        // GET_GIDS, a part this module does not model.
        let mut activities = Writer::default();
        activities
            .interface(DESCRIPTOR)
            .string("dev.aether.probes.counter")
            .i64(0x100)
            .i32(0);
        let reply = authority.answer(&call(GET_PACKAGE_INFO, UID, &activities.bytes));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        // A wrong token, trailing data and an unknown code.
        let mut token = Writer::default();
        token.interface("android.os.IOther").i32(UID as i32);
        let reply = authority.answer(&call(GET_PACKAGES_FOR_UID, UID, &token.bytes));
        assert_eq!(exception(&reply.bytes), EX_SECURITY);
        let mut trailing = request(GET_SDK_SANDBOX_PACKAGE_NAME);
        trailing.extend_from_slice(&[0; 4]);
        let reply = authority.answer(&call(GET_SDK_SANDBOX_PACKAGE_NAME, UID, &trailing));
        assert_eq!(exception(&reply.bytes), EX_BAD_PARCELABLE);
        assert_eq!(authority.reply_flags(NODE, 1), STATUS_CODE);
        let reply = authority.answer(&call(1, UID, &trailing));
        assert_eq!(reply.bytes, UNKNOWN_TRANSACTION.to_le_bytes());
        // A property a system package declares.
        authority.system = || {
            Some(SystemPackages {
                sdk_sandbox: "com.android.sdksandbox",
                permission_controller: "com.android.permissioncontroller",
                provider_actions: &[],
                properties: &["android.window.PROPERTY_COMPAT_ALLOW_SANDBOXING_VIEW_BOUNDS_APIS"],
            })
        };
        let property = request(QUERY_PROPERTY);
        let reply = authority.answer(&call(QUERY_PROPERTY, UID, &property));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
        let mut authority = captured_packages();
        authority.packages[0].manifest.declared.component_properties = true;
        let reply = authority.answer(&call(QUERY_PROPERTY, UID, &property));
        assert_eq!(exception(&reply.bytes), EX_UNSUPPORTED_OPERATION);
    }

    #[test]
    fn a_package_describes_itself_and_no_other() {
        let mut owner = authority(Default::default());
        owner.single_app_image = true;
        let package = owner.packages[0].manifest.package.clone();
        let ask = |owner: &mut PackageAuthority, code, name: &str, flags: Option<i64>| {
            let mut w = Writer::default();
            w.interface(DESCRIPTOR).string(name);
            if let Some(flags) = flags {
                w.i64(flags);
            }
            if !matches!(code, GET_TARGET_SDK_VERSION | GET_INSTALLER_PACKAGE_NAME) {
                w.i32(0);
            }
            owner.answer(&call(code, UID, &w.bytes)).bytes.clone()
        };
        let words = |bytes: &[u8]| -> Vec<i32> {
            let words = bytes.chunks_exact(4);
            words
                .map(|w| i32::from_le_bytes(w.try_into().unwrap()))
                .collect()
        };
        for (code, flags, own, other) in [
            (IS_PACKAGE_AVAILABLE, None, vec![0, 1], Some(vec![0, 0])),
            (
                GET_PACKAGE_UID,
                Some(0),
                vec![0, UID as i32],
                Some(vec![0, -1]),
            ),
            (GET_INSTALLER_PACKAGE_NAME, None, vec![0, -1], None),
            (
                GET_INSTALL_SOURCE_INFO,
                None,
                vec![0, 1, -1, -1, -1, -1, -1, 0],
                Some(vec![0, 0]),
            ),
            (GET_APPLICATION_ENABLED_SETTING, None, vec![0, 0], None),
            (IS_INSTANT_APP, None, vec![0, 0], Some(vec![0, 0])),
        ] {
            assert_eq!(
                words(&ask(&mut owner, code, &package, flags)),
                own,
                "{code}"
            );
            let reply = words(&ask(&mut owner, code, "no.such.app", flags));
            match other {
                Some(other) => assert_eq!(reply, other, "{code}"),
                None => assert_eq!(reply[0], EX_ILLEGAL_ARGUMENT, "{code}"),
            }
            let system = words(&ask(&mut owner, code, SYSTEM_PACKAGE_NAMES[0], flags));
            assert_eq!(system[0], EX_UNSUPPORTED_OPERATION, "{code}");
        }

        let install = CAN_REQUEST_PACKAGE_INSTALLS;
        assert_eq!(
            words(&ask(&mut owner, install, &package, None))[0],
            EX_SECURITY
        );
        assert_eq!(
            words(&ask(&mut owner, install, "no.such.app", None))[0],
            EX_SECURITY
        );
        owner.requested = vec![(REQUEST_INSTALL_PACKAGES.into(), 1)];
        assert_eq!(words(&ask(&mut owner, install, &package, None)), [0, 0]);
        owner.can_install_packages = true;
        assert_eq!(words(&ask(&mut owner, install, &package, None)), [0, 1]);
        owner.can_install_packages = false;
        assert_eq!(words(&ask(&mut owner, install, &package, None)), [0, 0]);
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).string(&package).i32(0);
        let call = Call {
            node: NODE,
            pid: 2,
            security_context: b"",
            code: install,
            uid: owner.packages[0].state.app_id as u32 + 1,
            parcel: &w.bytes,
            objects: &[],
        };
        let wrong_uid = owner.answer(&call);
        assert_eq!(words(&wrong_uid.bytes)[0], EX_UNSUPPORTED_OPERATION);

        // The parts follow the plain answer, and only when asked for.
        let full = app_info::PARTS;
        let refused = ask(&mut owner, GET_PACKAGE_INFO, &package, Some(full));
        assert_eq!(
            words(&refused)[0],
            EX_UNSUPPORTED_OPERATION,
            "no signature was read"
        );
        owner.packages[0].signing = Some(parcel_info::SigningInfo {
            scheme: 3,
            certificate: vec![7; 5],
            past: vec![(vec![6; 5], 23), (vec![7; 5], 31)],
        });
        owner.requested = vec![("dev.app.ONE".into(), 1), ("dev.app.TWO".into(), 3)];
        let plain = ask(&mut owner, GET_PACKAGE_INFO, &package, Some(0));
        let info = parcel_info::read_package_reply(&plain).unwrap().unwrap();
        assert_eq!(info.requested_permissions, None);
        let permissions = ask(&mut owner, GET_PACKAGE_INFO, &package, Some(0x1000));
        let info = parcel_info::read_package_reply(&permissions)
            .unwrap()
            .unwrap();
        assert_eq!(info.requested_permissions_flags, Some(vec![1, 3]));
        let complete = ask(&mut owner, GET_PACKAGE_INFO, &package, Some(full));
        assert_eq!(words(&complete)[..2], [0, 1]);
        // The certificate is there twice, once for each way to ask for it.
        let certificate = [5, 0, 0, 0, 7, 7, 7, 7, 7, 0, 0, 0];
        let found = complete.windows(12).filter(|w| *w == certificate).count();
        assert_eq!(found, 2);
        // The application is not repeated in the activity.
        assert!(complete.len() < plain.len() * 2);
        let gids = ask(&mut owner, GET_PACKAGE_INFO, &package, Some(0x100));
        assert_eq!(words(&gids)[0], EX_UNSUPPORTED_OPERATION);
        let absent = ask(&mut owner, GET_PACKAGE_INFO, "no.such.app", Some(full));
        assert_eq!(words(&absent), [0, 0]);

        // Provenance reported faithfully when populated by a store installer.
        owner.packages[0].install_source = InstallSource {
            initiating_package: Some("org.example.store".into()),
            originating_package: None,
            installing_package: Some("org.example.store".into()),
            update_owner_package: Some("org.example.store".into()),
            package_source: 2, // PACKAGE_SOURCE_STORE
        };
        let installer_reply = ask(&mut owner, GET_INSTALLER_PACKAGE_NAME, &package, None);
        let mut r = Reader::new(&installer_reply);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.string().unwrap(), "org.example.store");
        let source_reply = ask(&mut owner, GET_INSTALL_SOURCE_INFO, &package, None);
        let mut r = Reader::new(&source_reply);
        assert_eq!((r.i32().unwrap(), r.i32().unwrap()), (0, 1));
        assert_eq!(r.nullable_string().unwrap().as_deref(), Some("org.example.store"));
        assert_eq!(r.i32().unwrap(), -1); // signing info omitted
        assert_eq!(r.nullable_string().unwrap(), None); // originating
        assert_eq!(r.nullable_string().unwrap().as_deref(), Some("org.example.store"));
        assert_eq!(r.nullable_string().unwrap().as_deref(), Some("org.example.store"));
        assert_eq!(r.i32().unwrap(), 2);
    }

    #[test]
    fn get_system_available_features_returns_exact_inventory_slice() {
        let mut owner = captured_packages();
        let mut collector = super::super::system_config::Collector::new(false);
        collector
            .read(
                r#"<permissions>
                    <feature name="android.hardware.vulkan.version" version="4202496" />
                    <feature name="android.software.leanback" />
                </permissions>"#,
                super::super::system_config::Partition::Platform,
            )
            .unwrap();
        let features = collector
            .finish(&super::super::system_config::DeviceState::default())
            .features;
        let expected: Vec<(String, i32, i32, i32)> = features
            .iter()
            .map(|(n, v)| (n.to_owned(), v, 0, 0))
            .collect();
        assert!(expected.contains(&("android.hardware.vulkan.version".into(), 4_202_496, 0, 0)));
        assert!(expected.contains(&("android.software.leanback".into(), 0, 0, 0)));
        owner.features = FeatureTable::new(Box::new(move || Ok(features.clone())));
        let mut req = Writer::default();
        req.interface(DESCRIPTOR);
        let reply = owner.answer(&call(GET_SYSTEM_AVAILABLE_FEATURES, UID, &req.bytes));
        let mut r = Reader::new(&reply.bytes);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 1); // non-null ParceledListSlice
        let count = r.i32().unwrap() as usize;
        assert_eq!(count, expected.len());
        assert_eq!(r.string().unwrap(), "android.content.pm.FeatureInfo");
        let read_feature = |r: &mut Reader<'_>| {
            assert_eq!(r.i32().unwrap(), 1);
            let len = r.i32().unwrap() as usize;
            let raw = r.take(len + 1).unwrap();
            assert_eq!(raw[len], 0);
            let name = String::from_utf8(raw[..len].to_vec()).unwrap();
            let version = r.i32().unwrap();
            let gles = r.i32().unwrap();
            let flags = r.i32().unwrap();
            (name, version, gles, flags)
        };
        let actual: Vec<_> = (0..count).map(|_| read_feature(&mut r)).collect();
        assert_eq!(actual, expected);
        assert!(r.is_empty());

        // Missing inventory is refused with EX_UNSUPPORTED_OPERATION, never an empty slice.
        owner.features = FeatureTable::new(Box::new(|| Err(io::ErrorKind::NotFound.into())));
        let missing = owner.answer(&call(GET_SYSTEM_AVAILABLE_FEATURES, UID, &req.bytes));
        assert_eq!(exception(&missing.bytes), EX_UNSUPPORTED_OPERATION);
    }

    #[test]
    fn get_permission_controller_package_name_follows_system_inventory() {
        let mut owner = captured_packages();
        let mut req = Writer::default();
        req.interface(DESCRIPTOR);
        let reply = owner.answer(&call(GET_PERMISSION_CONTROLLER_PACKAGE_NAME, UID, &req.bytes));
        let mut r = Reader::new(&reply.bytes);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.string().unwrap(), "com.android.permissioncontroller");
        assert!(r.is_empty());

        let mut trailing = req.bytes.clone();
        trailing.extend_from_slice(&[0; 4]);
        assert_eq!(
            exception(&owner.answer(&call(GET_PERMISSION_CONTROLLER_PACKAGE_NAME, UID, &trailing)).bytes),
            EX_BAD_PARCELABLE
        );

        owner.system = || None;
        assert_eq!(
            exception(&owner.answer(&call(GET_PERMISSION_CONTROLLER_PACKAGE_NAME, UID, &req.bytes)).bytes),
            EX_UNSUPPORTED_OPERATION
        );
    }
}
