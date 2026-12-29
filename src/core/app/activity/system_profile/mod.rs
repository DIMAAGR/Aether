//! Fixed system packages for the hosted product. Only the two worker grants
//! come from the product without wallpaper. All other pins stay independent.
//!
//! The installation scan needs complete APKs, while library discovery needs
//! manifests alone. Keep their pin traversal and file checks together without
//! sharing an open session directory or mutable permission state.
use super::*;
use app_snapshot::{relative, source};
use std::collections::BTreeSet;

mod compatibility;
mod image;
mod libraries;
mod staging;

use compatibility::compat_config;
pub(super) use compatibility::{
    compat_changes, features, platform_rules, platform_splits, verified_xml, visual_properties,
};
pub(super) use image::{core_defaults, permission_source, platform_package, settings_provider};
pub(super) use libraries::{
    check_library_config, resolve_optional_libraries, resolve_optional_libraries_cached,
    shared_java_libraries,
};
pub(super) use staging::{geometry, installation_image, stage};

#[cfg(test)]
use {
    image::platform_manifest, libraries::base_without_library_config,
    staging::visit_reviewed_packages,
};

const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
const GRANTS: [(&str, &str); 2] = [
    (
        "/system/framework/framework-res.apk",
        "3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d",
    ),
    (
        "/system/etc/selinux/plat_mac_permissions.xml",
        "0d8ff3383e2791b17c41e34e1b436d26ade495bde9448e520eb54295e7957dc0",
    ),
];
const PRIVAPP: (&str, &str) = (
    "/system/etc/permissions/privapp-permissions-platform.xml",
    "a1c5e0729f570d5ea234019446508133b96f167399081118b9db26eaec092955",
);
const STORE: [(&str, &str); 4] = [
    (
        "/product/app/ModuleMetadata/ModuleMetadata.apk",
        "e427b8accb17e86459b72d79ecbfddf287a91d0b1f60c50894c5a0aff5145187",
    ),
    (
        "/system/framework/com.android.location.provider.jar",
        "72127cc4f0afcc1e99453ab79f618e81cf5e80e922f1d01009d17478bc25bb1e",
    ),
    (
        "/system/etc/permissions/com.android.location.provider.xml",
        "4ec4ab50c51a27a1be9d2dbe9209f35e86a0af73716aef89ff48158c5a6e338d",
    ),
    (
        "/system/priv-app/FusedLocation/FusedLocation.apk",
        "b13abf2fbe3d7c382fb08f7f4b9ee6112d152072808053b25f77c46518250808",
    ),
];
/// Verified AOSP `org.apache.http.legacy.jar` (Android 15 optional builtin
/// library declared via `<uses-library android:name="org.apache.http.legacy">`).
/// Projected whenever its pinned SHA-256 blob is present in `target/store/sha256`.
const LEGACY_HTTP: (&str, &str) = (
    "/system/framework/org.apache.http.legacy.jar",
    "28bce4aa9791c7ae6f0945fd78303e047db18ff6b4d2d73d1d1a70ab90b401c6",
);

fn has_stored_blob(digest: &str) -> bool {
    crate::platforms::runtime::root()
        .join("target/store/sha256")
        .join(&digest[..2])
        .join(digest)
        .is_file()
}

// Only the immutable product inventory is shared. The current session
// must still verify its role payloads before publishing the package node.
pub(super) fn packages() -> Option<crate::android::package::authority::SystemPackages> {
    use crate::android::package::authority::SystemPackages;
    static PROFILE: std::sync::LazyLock<Option<SystemPackages>> = std::sync::LazyLock::new(|| {
        let mut pins = String::from(package_cache::PINS);
        pins.push_str(role_apex::LOCK);
        for (guest, digest) in GRANTS.into_iter().chain(STORE) {
            if guest.ends_with(".apk") {
                pins.push_str(&format!("{guest} {digest}\n"));
            }
        }
        reviewed_packages(pins.as_bytes())
    });
    *PROFILE
}

fn reviewed_packages(pins: &[u8]) -> Option<crate::android::package::authority::SystemPackages> {
    // Regenerate only after reviewing every APK with the pinned image test.
    (sha256_hex(pins) == "bab3cee1a7017bc3c72af24c0eb4910b34d33e11f3a0c0c941ac4edad63ec71b")
        .then_some(crate::android::package::authority::SystemPackages {
            sdk_sandbox: "com.android.sdksandbox",
            permission_controller: "com.android.permissioncontroller",
            properties: &["android.internal.PROPERTY_NO_APP_DATA_STORAGE"],
            // One entry per filter action in scan order, checked by review_packages.
            provider_actions: &[
                "android.content.action.DOCUMENTS_PROVIDER",
                "android.content.action.SEARCH_INDEXABLES_PROVIDER",
                "android.content.action.SEARCH_INDEXABLES_PROVIDER",
                "android.content.action.SEARCH_INDEXABLES_PROVIDER",
            ],
        })
}

// AET-170: r1 `CompatConfig` enables every change it does not know. Without
// the build's own `platform_compat_config` output, each `@Disabled` change,
// downscaling included, applies to every app. The rows come from the
// reference image (tests/fixtures/aosp-profile/compat_config.sh). r1 also
// reads etc/compatconfig of every active APEX; ART's comes from its payload.
const COMPAT_CONFIG: &str = include_str!("../compat_config.lock");
const SYSTEM_COMPAT: &str = "system/etc/compatconfig/";
const ART_COMPAT: &str = "apex/com.android.art/etc/compatconfig/";

fn system_image() -> io::Result<File> {
    package_cache::directory(
        &crate::platforms::runtime::root()
            .join("target/m05-aosp-profile")
            .join(package_cache::SYSTEM),
    )
}

/// Loading a pinned profile can hash every system APK. Publishing a value
/// once is insufficient if concurrent callers all build it before publishing.
/// Serialize cold attempts per profile. Failures leave the slot retryable.
/// The library loader may request platform rules, never the inverse.
struct ProfileCache<T> {
    ready: std::sync::OnceLock<T>,
    loading: std::sync::Mutex<()>,
}

impl<T> ProfileCache<T> {
    const fn new() -> Self {
        Self {
            ready: std::sync::OnceLock::new(),
            loading: std::sync::Mutex::new(()),
        }
    }

    fn get(&self, load: impl FnOnce() -> io::Result<T>) -> io::Result<&T> {
        if let Some(value) = self.ready.get() {
            return Ok(value);
        }
        // A panicking loader owns only unpublished locals. Recheck after
        // waiting, since the preceding caller may have just populated it.
        let _guard = self
            .loading
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(value) = self.ready.get() {
            return Ok(value);
        }
        let value = load()?;
        Ok(self.ready.get_or_init(|| value))
    }
}

/// The manifest reader operates on a live file after hashing it. Check
/// both handoffs. A changed file must neither reach the parser nor enter
/// the process cache if it changes during ZIP access.
fn with_verified_apk<T>(
    file: &File,
    pin: &str,
    read: impl FnOnce(&File) -> io::Result<T>,
) -> io::Result<T> {
    let before = file.metadata()?;
    if !before.is_file() || before.len() > MAX {
        return Err(BAD.into());
    }
    verify(file, pin)?;
    private_files::same_version(&before, &file.metadata()?)?;
    let result = read(file)?;
    private_files::same_version(&before, &file.metadata()?)?;
    Ok(result)
}

/// Preserve a single definition of product order. The installer needs the
/// bytes and timestamp, whereas library discovery needs only a verified
/// stream. Each visitor remains responsible for checking its own payload.
fn visit_pinned_files(
    mut review: impl FnMut(File, &str, &str) -> io::Result<()>,
) -> io::Result<()> {
    packages().ok_or(BAD)?;
    let base = crate::platforms::runtime::root().join("target");
    let store = package_cache::directory(&base.join("store/sha256"))?;
    let system = system_image()?;
    let product =
        package_cache::directory(&base.join("m05-aosp-profile").join(package_cache::PRODUCT))?;
    for row in package_cache::PINS.lines() {
        let mut fields = row.split_ascii_whitespace();
        let guest = format!("/{}", fields.next().ok_or(BAD)?);
        review(source(&system, &guest)?, fields.next().ok_or(BAD)?, &guest)?;
    }
    for (guest, pin) in GRANTS {
        if guest.ends_with(".apk") {
            review(source(&product, guest)?, pin, guest)?;
        }
    }
    for (guest, pin) in STORE {
        if guest.ends_with(".apk") {
            review(
                source(&store, &format!("/{}/{pin}", &pin[..2]))?,
                pin,
                guest,
            )?;
        }
    }
    role_apex::visit_apks(&base.join("store"), review)?;
    Ok(())
}

const MAX: u64 = 64 * 1024 * 1024;

pub(super) fn verify(file: &File, digest: &str) -> io::Result<()> {
    if !sha256_matches(file, 0..=MAX, digest)? {
        return Err(BAD.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_libraries_require_a_reviewed_configuration_inventory() {
        assert!(
            base_without_library_config("dir /system/lib64\nfile /system/lib64/a.so digest\n")
                .is_ok()
        );
        for manifest in [
            "dir /system/etc/permissions\n",
            "file /vendor/etc/sysconfig/o.xml digest\n",
            "alias /system/lib64/a /product/etc/permissions/a.xml\n",
            "file /apex/x/etc/../etc/permissions/a.xml digest\n",
            "unknown /system/lib64/a.so digest\n",
            "",
        ] {
            assert!(base_without_library_config(manifest).is_err(), "{manifest}");
        }
    }
    #[test]
    #[ignore = "requires the pinned AOSP system image"]
    fn settings_provider_matches_the_captured_holder() -> io::Result<()> {
        let expected = crate::android::activity::authority::captured_settings();
        let timestamp = expected.component.application.create_timestamp;
        assert_eq!(settings_provider(timestamp)?, expected);
        let tables = volume::SettingsTables {
            global: Default::default(),
            system: Default::default(),
            secure: Default::default(),
            config: Default::default(),
        };
        let app = crate::android::activity::authority::captured_start()
            .bind
            .info;
        let before = regime::uptime_millis()?;
        let session = regime::SessionSettings::prepare(tables, &app)?;
        let (mut actual, authority) = session.provider;
        assert!(
            (before..=regime::uptime_millis()?)
                .contains(&actual.component.application.create_timestamp)
        );
        actual.component.application.create_timestamp = timestamp;
        assert_eq!(actual, expected);
        assert_eq!(authority.animator_duration_scale()?, 1.);
        assert!(session.binding.system_terms_enabled);
        Ok(())
    }

    #[test]
    fn changed_package_set_cannot_claim_reviewed_properties() {
        assert!(packages().is_some());
        assert!(reviewed_packages(b"other image").is_none());
    }

    fn review_packages() -> io::Result<()> {
        let mut services = Vec::new();
        let mut properties = Vec::new();
        let mut provider_actions = Vec::new();
        let mut names = BTreeSet::new();
        visit_reviewed_packages(|_, bytes, _| {
            let package = crate::android::package::review_product_apk(
                &bytes,
                &mut services,
                &mut properties,
                &mut provider_actions,
            )
            .map_err(io::Error::other)?;
            assert!(names.insert(package));
            Ok(())
        })?;
        assert!(
            names.iter().map(String::as_str).eq(
                crate::android::package::authority::SYSTEM_PACKAGE_NAMES
                    .iter()
                    .copied()
            )
        );
        let image = packages().unwrap();
        let providers = |action: &str| {
            services
                .iter()
                .filter(|(_, a)| a == action)
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            providers("com.android.sdksandbox.SdkSandboxService"),
            [image.sdk_sandbox]
        );
        // ConnectivityModuleConnector tries the in-process action first.
        // Any candidate requires a fresh review of UID, permission and scope.
        eprintln!(
            "managed profile: {} packages, {} service actions",
            names.len(),
            services.len()
        );
        for connector in [
            "android.net.INetworkStackConnector",
            "android.net.ITetheringConnector",
        ] {
            for action in [format!("{connector}.InProcess"), connector.to_owned()] {
                let candidates = providers(&action);
                eprintln!("{action} candidates: {candidates:?}");
                assert!(
                    candidates.is_empty(),
                    "review module {action}: {candidates:?}"
                );
            }
        }
        assert_eq!(properties, image.properties);
        assert_eq!(provider_actions, image.provider_actions);
        assert!(
            !provider_actions
                .iter()
                .any(|action| action == "androidx.content.action.LOAD_EMOJI_FONT")
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires reviewed system packages and a retained install"]
    fn package_tables_match_snapshot() -> io::Result<()> {
        review_packages()?;
        let ordered = installation_image()?;
        let dir = std::path::PathBuf::from(std::env::var_os("AETHER_LIST_REFERENCE").ok_or(BAD)?);
        let apk = fs::read(std::env::var_os("AETHER_LIST_APK").ok_or(BAD)?)?;
        let xml = fs::read(dir.join("packages.xml"))?;
        packages().ok_or(BAD)?;
        // The base snapshot lacks boot_files' build and vendor areas.
        // Read exactly the session product that owns the version record.
        let (dest, _) = session_path(&std::env::temp_dir())?;
        let (scratch, _stderr) = diagnostics::Scratch::new(&dest)?;
        snapshot::create(&scratch.work, snapshot::Role::System)?;
        let properties = boot_files::install_properties(&scratch.work)?;
        crate::android::package::settings::compare_version(&xml, |name| {
            properties.checked_value(name)
        })?;

        crate::android::package::settings::compare_installation(
            &xml,
            &ordered,
            &apk,
            role_apex::active_names(),
            |key| properties.checked_value(key),
            || Ok(platform_rules(false)?.take_splits()),
        )?;
        use crate::android::package::{
            self,
            settings::{
                self,
                initial::{Application, Product},
            },
        };
        let inventory = package::inspect(&apk).map_err(io::Error::other)?;
        let admitted = AdmittedApp::from_digest(&inventory.sha256).ok_or(BAD)?;
        catalog::admit(admitted, &inventory).map_err(io::Error::other)?;
        let product = || -> io::Result<Product<'_>> {
            Ok(Product {
                system: &ordered,
                profile: packages().ok_or(BAD)?,
                rules: platform_rules(false)?,
            })
        };
        use std::os::unix::fs::DirBuilderExt;
        let root = scratch.work.join("fresh-volume");
        std::fs::DirBuilder::new().mode(0o700).create(&root)?;
        let parent = File::open(&root)?;
        let path = root.join("volume");
        let lease = volume::Lease::acquire(&parent, true)?;
        let code = || Application::new(&inventory, &apk, None);
        let (app, modified) = package_cache::stage_code(&lease, &path, admitted, code()?)?;
        assert!(
            matches!(package_cache::stage_code(&lease,&path,admitted,code()?),Err(e) if e.kind()==io::ErrorKind::DirectoryNotEmpty)
        );
        assert_ne!(
            app.code_path(),
            Application::new(&inventory, &apk, None)?.code_path()
        );
        let code = app.code_path().to_owned();
        let (s, ns) = process::clock_time(process::Clock::Realtime)?;
        let now = regime::clock_millis(s, ns)?;

        let list = fs::read_to_string(dir.join("packages.list"))?;
        let mut requested = 0;
        let files = product()?.files(
            app,
            modified,
            now,
            role_apex::active_names(),
            |key| properties.checked_value(key),
            |requests| {
                requested = requests.len();
                crate::android::installd::check_initial_data(
                    lease.data(&path)?,
                    requests,
                    &list,
                    admitted,
                )
            },
        )?;
        assert_eq!(requested, 13);
        assert_eq!(files.list, list);
        let state = |r: &[u8]| {
            settings::package_state(
                &files.packages,
                r,
                admitted.package(),
                admitted.version(),
                admitted.target_sdk(),
            )
        };
        let before = state(&files.restrictions)?;
        assert!(before.single_app_image);
        assert!(before.package.stopped);
        assert_eq!(before.package.code_path, code);
        assert_eq!(
            before.package.app_id as u32,
            crate::android::binder::FixturePrincipal::VisualProbe(admitted).uid()
        );
        assert_eq!(before.package.first_install_time, now);
        let owner = package_cache::publish_initial(&lease, &path, admitted, &files)?;
        assert_eq!(identity(&lease.root)?, owner);
        assert_eq!(
            package_cache::installed_state(&lease.root, owner, admitted)?,
            before
        );
        assert_eq!(
            package_cache::publish_initial(&lease, &path, admitted, &files)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(identity(&lease.root)?, owner);
        let after =
            settings::on_component_use(&files.restrictions, admitted.package())?.ok_or(BAD)?;
        assert!(!state(&after)?.package.stopped);
        assert!(settings::on_component_use(&after, admitted.package())?.is_none());
        assert!(
            product()?
                .files(
                    Application::new(&inventory, &apk, None)?,
                    modified,
                    now,
                    role_apex::active_names(),
                    |key| properties.checked_value(key),
                    |requests| Ok(vec![[1, 2]; requests.len()])
                )
                .is_err()
        );
        let missing = product()?.files(
            Application::new(&inventory, &apk, None)?,
            modified,
            now,
            role_apex::active_names(),
            |key| properties.checked_value(key),
            |_| Err(io::ErrorKind::NotFound.into()),
        );
        assert!(matches!(missing,Err(e) if e.kind()==io::ErrorKind::NotFound));
        println!(
            "fresh package files {} {} {}, {} data pairs",
            files.packages.len(),
            files.list.len(),
            files.restrictions.len(),
            requested
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires the pinned APK and platform XML"]
    fn installed_permission_profile_matches_counter_checks() -> io::Result<()> {
        use crate::android::{package::inspection_for_tests, permissions::Permissions};
        review_packages()?;
        let mut rules = platform_rules(false)?;
        assert!(rules.take_splits().is_empty());
        assert!(rules.package_list_gids()?.is_empty());
        let table = features(Some(rules), false)?;
        assert_eq!(table, features(None, false)?);
        assert!(table.has("android.hardware.ram.normal", 0));
        assert!(!table.has("android.software.incremental_delivery", 0));
        // The pointer arrives as one finger: a touchscreen, not multitouch.
        assert!(table.has("android.hardware.touchscreen", 0));
        assert!(table.has("android.hardware.faketouch", 0));
        assert!(table.has("android.hardware.wifi", 0));
        assert!(!table.has("android.hardware.wifi.direct", 0));
        assert!(!table.has("android.hardware.touchscreen.multitouch", 0));
        let low = features(None, true)?;
        assert!(low.has("android.hardware.ram.low", 0));
        // SystemServer r1 gates ConsumerIrService on this feature.
        for profile in [&table, &low] {
            assert!(!profile.has("android.hardware.consumerir", 0));
        }
        let mut permissions = Permissions::new(&platform_manifest()?)?;
        assert_eq!(core_defaults()?.analog_clock_seconds_hand_fps, 1);
        let uid = 10009;
        permissions.install(uid, &inspection_for_tests::counter(), None, || {
            panic!("no splits for Counter")
        })?;
        for name in [
            "STATUS_BAR_SERVICE",
            "INTERACT_ACROSS_USERS",
            "INTERACT_ACROSS_USERS_FULL",
        ] {
            assert_eq!(
                permissions.check(Some(&format!("android.permission.{name}")), uid, 0, uid)?,
                -1
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires a retained post-AET-170 packages snapshot and its admitted APK"]
    fn complete_package_list_matches_snapshot() -> io::Result<()> {
        use crate::android::package::{app_info, inspect, settings};
        review_packages()?;
        let dir = std::path::PathBuf::from(std::env::var_os("AETHER_LIST_REFERENCE").ok_or(BAD)?);
        let bytes = fs::read(std::env::var_os("AETHER_LIST_APK").ok_or(BAD)?)?;
        let app = AdmittedApp::from_digest(&sha256_hex(&bytes)).ok_or(BAD)?;
        let manifest = inspect(&bytes).map_err(io::Error::other)?.manifest;
        assert_eq!(manifest.package, app.package());
        let mut xml = fs::read(dir.join("packages.xml"))?;
        let restrictions = fs::read(dir.join("users/0/package-restrictions.xml"))?;
        let state = settings::package_state(
            &xml,
            &restrictions,
            app.package(),
            app.version(),
            app.target_sdk(),
        )?;
        assert!(state.single_app_image);
        let mut info = app_info::application_info(&manifest, &state.package, 0, 0)?;
        let rules = platform_rules(false)?;
        let image = packages().ok_or(BAD)?;
        let list = settings::package_list(&xml, &info, image, &rules)?;
        assert_eq!(list, fs::read_to_string(dir.join("packages.list"))?);
        info.uid += 1;
        assert!(settings::package_list(&xml, &info, image, &rules).is_err());
        info.uid -= 1;
        let scan = info.scan_source_dir.take();
        assert!(settings::package_list(&xml, &info, image, &rules).is_err());
        info.scan_source_dir = scan;
        let key = b"/system/priv-app/Shell";
        let offset = xml.windows(key.len()).position(|w| w == key).ok_or(BAD)?;
        xml[offset + key.len() - 1] = b'X';
        assert!(settings::package_list(&xml, &info, image, &rules).is_err());
        Ok(())
    }

    #[test]
    fn unique_geometry() {
        let anchor = "/system/lib64/libbase.so";
        let line = format!("fs {anchor} {}", "a".repeat(240));
        assert!(geometry(&line, anchor).is_ok());
        assert!(geometry(&line, "/apex/com.android.art/lib64/libart.so").is_err());
        for bad in [
            "".to_string(),
            format!("{line}\n{line}"),
            format!("{line}0"),
            line.replace('a', "z"),
        ] {
            assert!(geometry(&bad, anchor).is_err());
        }
    }
    #[test]
    #[ignore = "requires the pinned AOSP compatibility documents and role inventories"]
    fn compatibility_matches_the_pinned_profile() -> io::Result<()> {
        let digest = |ids: &[i64]| {
            sha256_hex(
                ids.iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
                    .as_bytes(),
            )
        };
        let changes = compat_changes(35)?;
        let reader = visual_properties()?;
        let density =
            crate::android::activity::configuration::CompatibilityInfo::device_density(|key| {
                reader.get_int(key)
            })?;
        assert!(!crate::android::activity::configuration::low_ram(
            |key| reader.checked_value(key),
            || Ok(reader.get_int("ro.debuggable")? == Some(1))
        )?);
        assert_eq!(density, 160);
        let bind = crate::android::activity::authority::captured_start().bind;
        let project = crate::android::activity::configuration::CompatibilityInfo::for_device;
        assert_eq!(project(density, &bind.info, &bind.changes)?, bind.compat);
        assert_eq!(
            project(density, &bind.info, &changes)?.application_density,
            density
        );
        assert_eq!(changes.disabled.len(), 69);
        assert_eq!(changes.loggable.len(), 46);
        assert_eq!(
            digest(&changes.disabled),
            "8679bd425e501571f33c36556d1367abc2df794088017be4f9ad884f535421dc"
        );
        assert_eq!(
            digest(&changes.loggable),
            "b704d767861db08753a190002bddae67f3850ba4f710e002b73e0fe09efeae64"
        );
        // Preserve both historical intervals: before Tethering, then ART.
        let mut original = changes.disabled.clone();
        original.remove(original.binary_search(&333_340_911).unwrap());
        assert_eq!(
            digest(&original),
            "97d936cd3cce5279adf599a57eb1388f58c9db352ec649058e68bc1f53c0a9d9"
        );
        original.remove(original.binary_search(&166_236_554).unwrap());
        assert_eq!(
            digest(&original),
            "c5383001f5251532220b34a5e5b15b4304db605203a33fa41deb6cb14702dcbd"
        );
        let mut loggable = changes.loggable.clone();
        for id in [74_210_811, 319_212_206] {
            loggable.remove(loggable.binary_search(&id).unwrap());
        }
        assert_eq!(
            digest(&loggable),
            "3253d086f0d3051c82e0e28e98da57eedaf2dd30826d7261dcc57af55b480beb"
        );
        // Android 15 caps enablement at DEVICE_SDK=35 even for target 36.
        let newer = compat_changes(36)?;
        assert_eq!(newer.disabled, changes.disabled);
        assert!(newer.loggable.is_empty());
        Ok(())
    }

    #[test]
    fn the_platform_compat_config_is_pinned() -> io::Result<()> {
        let rows = compat_config()?;
        assert_eq!(rows.len(), 9);
        assert!(rows.iter().any(|(guest, digest)| {
            guest == "/apex/com.android.art/etc/compatconfig/libcore-platform-compat-config.xml"
                && *digest == "e346d3106b9d8ffc95cfecded422135bbe42a8a71b962b89ac701a677239e9d7"
        }));
        assert!(rows.iter().any(|(guest, digest)| {
            guest == "/system/etc/compatconfig/framework-platform-compat-config.xml"
                && *digest == "12b62e78d4874d20aa47dab825766bd4576a431ff17e976e6ea341f37e92ffee"
        }));
        let names: BTreeSet<_> = rows.iter().map(|(guest, _)| guest).collect();
        assert_eq!(names.len(), rows.len(), "one row per file");
        Ok(())
    }
    #[test]
    fn rejects_wrong_grant() -> io::Result<()> {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core/app/activity/package_cache.lock");
        verify(
            &File::open(&path)?,
            &sha256_hex(package_cache::PINS.as_bytes()),
        )?;
        assert!(verify(&File::open(path)?, GRANTS[0].1).is_err());
        Ok(())
    }
}
