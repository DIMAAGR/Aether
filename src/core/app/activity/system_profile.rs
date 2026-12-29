//! Fixed system packages for the hosted product. Only the two worker grants
//! come from the product without wallpaper. All other pins stay independent.
use super::*;
use app_snapshot::{relative, source};
use std::{collections::BTreeSet, os::unix::fs::PermissionsExt};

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
const COMPAT_CONFIG: &str = include_str!("compat_config.lock");
const SYSTEM_COMPAT: &str = "system/etc/compatconfig/";
const ART_COMPAT: &str = "apex/com.android.art/etc/compatconfig/";

fn compat_config() -> io::Result<Vec<(String, &'static str)>> {
    COMPAT_CONFIG
        .lines()
        .map(|row| {
            let (path, digest) = row.split_once(' ').ok_or(BAD)?;
            let name = path
                .strip_prefix(SYSTEM_COMPAT)
                .or_else(|| path.strip_prefix(ART_COMPAT))
                .filter(|name| name.ends_with(".xml") && !name.contains('/'))
                .ok_or(BAD)?;
            if name.len() <= 4
                || digest.len() != 64
                || !digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err(BAD.into());
            }
            Ok((format!("/{path}"), digest))
        })
        .collect()
}

pub(super) fn verified_xml(root: &File, path: &str, digest: &str) -> io::Result<String> {
    const LIMIT: u64 = 1 << 20;
    let mut xml = String::new();
    source(root, path)?
        .take(LIMIT + 1)
        .read_to_string(&mut xml)?;
    if xml.len() as u64 > LIMIT || sha256_hex(xml.as_bytes()) != digest {
        return Err(BAD.into());
    }
    Ok(xml)
}

/// The app snapshot clones this product. Only the service-manager
/// readiness and serial are replaced for the app (snapshot::create).
pub(super) fn visual_properties() -> io::Result<crate::android::properties::PropertyReader> {
    let root = crate::platforms::runtime::root()
        .join("essentials/android/property-snapshot/dev/__properties__");
    crate::android::properties::PropertyReader::open(root)
}

pub(super) fn compat_changes(
    target_sdk: i32,
) -> io::Result<crate::android::package::system_config::CompatChanges> {
    let base = crate::platforms::runtime::root().join("target/store");
    let store = package_cache::directory(&base.join("sha256"))?;
    let mut docs = role_apex::documents(&base, "/etc/compatconfig/")?;
    for (_, digest) in compat_config()? {
        docs.push(verified_xml(
            &store,
            &format!("/{}/{digest}", &digest[..2]),
            digest,
        )?);
    }
    crate::android::package::system_config::CompatChanges::for_target(
        target_sdk,
        docs.iter().map(String::as_str),
    )
}

fn system_image() -> io::Result<File> {
    package_cache::directory(
        &crate::platforms::runtime::root()
            .join("target/m05-aosp-profile")
            .join(package_cache::SYSTEM),
    )
}

/// Only platform partitions may supply split permissions. This product
/// publishes one system XML from the image and the rest from the Store.
/// Feature discovery is a separate operation and needs the device state.
pub(super) fn platform_rules(
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::Collector> {
    platform_profile(low_ram).cloned()
}

/// Permission-only queries need no mutable feature tables. Keep the
/// immutable product in one place and copy just the splits when an
/// installation callback actually requests them.
pub(super) fn platform_splits(
    low_ram: bool,
) -> io::Result<&'static [crate::android::package::system_config::SplitPermission]> {
    Ok(platform_profile(low_ram)?.splits())
}

fn platform_profile(
    low_ram: bool,
) -> io::Result<&'static crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::Collector;
    static NORMAL: ProfileCache<Collector> = ProfileCache::new();
    static LOW_RAM: ProfileCache<Collector> = ProfileCache::new();
    let cache = if low_ram { &LOW_RAM } else { &NORMAL };
    cache.get(|| load_platform_rules(low_ram))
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

fn load_platform_rules(
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::{Collector, Partition};
    let base = crate::platforms::runtime::root().join("target");
    let system = system_image()?;
    let store = package_cache::directory(&base.join("store/sha256"))?;
    let mut collector = Collector::new(low_ram);
    collector.read(
        &verified_xml(&system, PRIVAPP.0, PRIVAPP.1)?,
        Partition::Platform,
    )?;
    for (guest, digest) in STORE {
        if guest.starts_with("/system/etc/permissions/")
            || guest.starts_with("/system/etc/sysconfig/")
        {
            let path = format!("/{}/{digest}", &digest[..2]);
            collector.read(&verified_xml(&store, &path, digest)?, Partition::Platform)?;
        }
    }
    if has_stored_blob(LEGACY_HTTP.1) {
        collector.read(
            r#"<permissions><library name="org.apache.http.legacy" file="/system/framework/org.apache.http.legacy.jar" /></permissions>"#,
            Partition::Platform,
        )?;
    }
    Ok(collector)
}

/// Every additional configuration document would need its own reviewed
/// product inventory. The base snapshot contains no configuration trees.
fn base_without_library_config(manifest: &str) -> io::Result<()> {
    fn config_path(path: &str) -> bool {
        let Some(relative) = path.strip_prefix('/') else {
            return true;
        };
        let mut etc = false;
        for segment in relative.split('/') {
            if matches!(segment, "" | "." | "..")
                || (etc && matches!(segment, "permissions" | "sysconfig"))
            {
                return true;
            }
            etc = segment == "etc";
        }
        false
    }
    if manifest.is_empty() {
        return Err(BAD.into());
    }
    for row in manifest.lines() {
        let mut fields = row.split_ascii_whitespace();
        let kind = fields.next().ok_or(BAD)?;
        let path = fields.next().ok_or(BAD)?;
        // Check the row shape before rejecting an unsupported path. Four
        // fields after the first path is the maximum (a file with mode).
        let third = fields.next();
        let remaining = usize::from(third.is_some()) + fields.take(4).count();
        let alias = match (kind, remaining) {
            ("dir", 0 | 2 | 3) | ("file", 1 | 3 | 4) | ("fs", 1) => None,
            ("alias", 1) => third,
            _ => return Err(BAD.into()),
        };
        if config_path(path) || alias.is_some_and(config_path) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "configuração de bibliotecas fora do inventário fixado",
            ));
        }
    }
    Ok(())
}

pub(super) fn check_library_config(snapshot: &File) -> io::Result<()> {
    let file = source(snapshot, "/manifest.txt")?;
    let before = file.metadata()?;
    let mut text = String::new();
    (&file).take(1024 * 1024 + 1).read_to_string(&mut text)?;
    if text.len() > 1024 * 1024 {
        return Err(BAD.into());
    }
    private_files::same_version(&before, &file.metadata()?)?;
    base_without_library_config(&text)
}

/// Verified platform shared Java libraries projected into every app session
/// snapshot for `LoadedApk` classloading.
pub(super) fn shared_java_libraries() -> impl Iterator<Item = (&'static str, &'static str)> {
    // The optional blob can appear or disappear between launches. Its
    // availability belongs to this projection, outside the rules cache.
    let optional = has_stored_blob(LEGACY_HTTP.1).then_some(LEGACY_HTTP);
    STORE
        .into_iter()
        .filter(|(guest, _)| guest.starts_with("/system/framework/") && guest.ends_with(".jar"))
        .chain(optional)
}

pub(super) fn resolve_optional_libraries(
    manifest: &crate::android::package::Manifest,
    image: &[crate::android::package::settings::ImageApk],
) -> io::Result<Option<crate::android::package::system_config::AbsentOptionalLibraries>> {
    if !manifest.has_requested_java_libraries() {
        return Ok(None);
    }
    let mut provided = Vec::new();
    for apk in image {
        provided.extend(apk.provided_java_library_names()?);
    }
    resolve_optional_libraries_with_names(manifest, &provided).map(Some)
}

/// Resolves `<uses-library>` entries against the immutable pinned system image,
/// verifying every image APK via streaming 64 KiB SHA-256 and peeking only
/// `AndroidManifest.xml` (no ~120 MiB APK materialization), cached once per process.
pub(super) fn resolve_optional_libraries_cached(
    manifest: &crate::android::package::Manifest,
) -> io::Result<Option<crate::android::package::system_config::AbsentOptionalLibraries>> {
    use crate::android::package::system_config::Collector;
    static CACHE: ProfileCache<(Vec<String>, Collector)> = ProfileCache::new();
    if !manifest.has_requested_java_libraries() {
        return Ok(None);
    }
    let (provided, rules) = CACHE.get(|| {
        let mut names = Vec::new();
        visit_reviewed_manifests(|path, file| {
            let is_platform = path == "/system/framework/framework-res.apk";
            names.extend(crate::android::package::provided_libraries_from_file(
                file,
                is_platform,
            )?);
            Ok(())
        })?;
        Ok((names, library_rules()?))
    })?;
    resolve_staged(rules, manifest, provided).map(Some)
}

fn visit_reviewed_manifests(
    mut visit: impl FnMut(&str, &File) -> io::Result<()>,
) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    visit_pinned_files(|file, pin, guest| {
        with_verified_apk(&file, pin, |mut handle| {
            handle.seek(SeekFrom::Start(0))?;
            visit(guest, handle)
        })
    })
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

fn resolve_optional_libraries_with_names(
    manifest: &crate::android::package::Manifest,
    provided: &[String],
) -> io::Result<crate::android::package::system_config::AbsentOptionalLibraries> {
    resolve_staged(&library_rules()?, manifest, provided)
}

fn library_rules() -> io::Result<crate::android::package::system_config::Collector> {
    use crate::android::package::system_config::Partition;
    let snapshot =
        package_cache::directory(&super::essentials().join("android/property-snapshot"))?;
    check_library_config(&snapshot)?;
    packages().ok_or(BAD)?;
    let mut rules = platform_rules(false)?;
    let store = crate::platforms::runtime::root().join("target/store");
    for xml in role_apex::library_documents(&store)? {
        rules.read(&xml, Partition::Device)?;
    }
    Ok(rules)
}

fn resolve_staged(
    rules: &crate::android::package::system_config::Collector,
    manifest: &crate::android::package::Manifest,
    provided: &[String],
) -> io::Result<crate::android::package::system_config::AbsentOptionalLibraries> {
    let staged: Vec<_> = shared_java_libraries().map(|(guest, _)| guest).collect();
    rules.resolve_java_libraries(manifest, provided, &staged)
}

/// What a vendor partition would declare. The window delivers the pointer as
/// `SOURCE_TOUCHSCREEN`, one finger at a time, so this is the content of
/// `android.hardware.touchscreen.xml` of r1 and not of its multitouch ones.
/// Toolbars read it to keep the keyboard focus out of them.
/// `WifiManager` only exists on a device that declares the radio. The Mac has
/// one, and the app sees it turned off, as in `facades/absent.rs`.
const DEVICE_FEATURES: &str = r#"<permissions>
    <feature name="android.hardware.touchscreen" />
    <feature name="android.hardware.faketouch" />
    <feature name="android.hardware.wifi" />
</permissions>"#;

// Only the first hasSystemFeature needs the device state and APEX XML.
// Reuse the platform rules if permission installation already needed them.
pub(super) fn features(
    rules: Option<crate::android::package::system_config::Collector>,
    low_ram: bool,
) -> io::Result<crate::android::package::system_config::SystemFeatures> {
    use crate::android::package::system_config::{DeviceState, Partition};
    let mut collector = match rules {
        Some(rules) => rules,
        None => platform_rules(low_ram)?,
    };
    let base = crate::platforms::runtime::root().join("target/store");
    for doc in role_apex::documents(&base, "/etc/permissions/")? {
        collector.read(&doc, Partition::Device)?;
    }
    collector.read(DEVICE_FEATURES, Partition::Device)?;
    let props = visual_properties()?;
    let adoptable = match props.checked_value("persist.sys.adoptable")?.as_deref() {
        Some("force_on") => true,
        Some("force_off") => false,
        _ => props
            .checked_value("vold.has_adoptable")?
            .as_deref()
            .and_then(crate::android::properties::parse_bool)
            .unwrap_or(false),
    };
    Ok(collector
        .finish(&DeviceState {
            low_ram,
            adoptable,
            initial_sdk: props.get_int("ro.product.first_api_level")?.unwrap_or(0),
            vendor_api_level: props.get_int("ro.vendor.api_level")?,
            file_encrypted: props.checked_value("ro.crypto.type")?.as_deref() == Some("file"),
            // The directory profile exposes neither IncFS nor /sys/fs/erofs.
            incremental_version: 0,
            erofs_kernel: None,
        })
        .features)
}

pub(super) fn geometry<'a>(text: &'a str, anchor: &str) -> io::Result<&'a str> {
    let prefix = format!("fs {anchor} ");
    let mut rows = text
        .lines()
        .filter_map(|row| row.strip_prefix(prefix.as_str()));
    let value = rows.next().ok_or(BAD)?;
    if rows.next().is_some() || value.len() != 240 || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(BAD.into());
    }
    Ok(value)
}
const MAX: u64 = 64 * 1024 * 1024;

pub(super) fn verify(file: &File, digest: &str) -> io::Result<()> {
    if !sha256_matches(file, 0..=MAX, digest)? {
        return Err(BAD.into());
    }
    Ok(())
}

/// Only the platform definitions are process-wide. Each caller receives
/// its own empty app table before installing an APK or applying user choices.
/// Keeping the two stages separate preserves QuickCore's manifest timing
/// and distinguishes a bad image from a rejected permission declaration.
pub(super) struct PermissionSource {
    manifest: crate::android::package::Manifest,
    base: ProfileCache<crate::android::permissions::Permissions>,
}

impl PermissionSource {
    pub(super) fn registry(&self) -> io::Result<crate::android::permissions::Permissions> {
        self.base
            .get(|| crate::android::permissions::Permissions::new(&self.manifest))
            .cloned()
    }
}

pub(super) fn permission_source() -> io::Result<&'static PermissionSource> {
    static SOURCE: ProfileCache<PermissionSource> = ProfileCache::new();
    SOURCE.get(|| {
        Ok(PermissionSource {
            manifest: platform_manifest()?,
            base: ProfileCache::new(),
        })
    })
}

/// QuickCore has no staged SystemServer tree. Authenticate the exact
/// framework manifest once per process via streaming 64 KiB SHA-256 and
/// peeking only `AndroidManifest.xml` (no 34 MiB APK heap allocation).
pub(super) fn platform_manifest() -> io::Result<crate::android::package::Manifest> {
    let root = crate::platforms::runtime::root()
        .join("target/m05-aosp-profile")
        .join(package_cache::PRODUCT);
    let (guest, digest) = GRANTS[0];
    let file = source(&package_cache::directory(&root)?, guest)?;
    with_verified_apk(&file, digest, crate::android::package::platform_manifest_from_file)
}

/// The package `android`, which an app asks about to know who signed the
/// system. It is in no catalog of installed apps.
pub(super) fn platform_package() -> io::Result<crate::android::package::authority::Other> {
    use crate::android::package::{app_info::PackageState, authority, settings};
    let apk = platform_apk()?;
    let manifest = crate::android::package::platform_manifest(&apk)
        .map_err(|error| io::Error::new(BAD, error.message))?;
    Ok(authority::Other {
        installed: authority::Installed {
            manifest,
            state: PackageState {
                code_path: GRANTS[0].0.into(),
                app_id: 1000,
                se_info: "platform:privapp:targetSdkVersion=35".into(),
                primary_cpu_abi: None,
                first_install_time: IMAGE_TIME,
                last_update_time: IMAGE_TIME,
                stopped: false,
                splits: Vec::new(),
            },
            libraries: None,
            signing: Some(settings::platform_signing_info(&apk)?),
            install_source: Default::default(),
        },
        requested: Vec::new(),
    })
}

/// 2009-01-01, the time the build gives every file of the image.
const IMAGE_TIME: i64 = 1_230_768_000_000;

fn platform_apk() -> io::Result<Vec<u8>> {
    let root = crate::platforms::runtime::root()
        .join("target/m05-aosp-profile")
        .join(package_cache::PRODUCT);
    let (guest, digest) = GRANTS[0];
    let file = source(&package_cache::directory(&root)?, guest)?;
    let len = file.metadata()?.len();
    if len > MAX {
        return Err(BAD.into());
    }
    let mut apk = Vec::with_capacity(len as usize);
    file.take(MAX + 1).read_to_end(&mut apk)?;
    if apk.len() as u64 > MAX || sha256_hex(&apk) != digest {
        return Err(BAD.into());
    }
    Ok(apk)
}

/// The resource integer belongs to GRANTS[0], authenticated with the
/// platform manifest. The eight generated flags belong to this framework.jar.
/// Their extraction is recorded in AET-169 G12.4b and G10.3f.
pub(super) fn core_defaults() -> io::Result<crate::android::settings::core_settings::Defaults> {
    const FRAMEWORK: &str = "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c";
    let root = crate::platforms::runtime::root().join("target/store/sha256");
    let store = package_cache::directory(&root)?;
    let jar = source(&store, &format!("/{}/{FRAMEWORK}", &FRAMEWORK[..2]))?;
    verify(&jar, FRAMEWORK)?;
    Ok(crate::android::settings::core_settings::image_defaults())
}

/// Read only when composing the settings authority, from the owned image.
pub(super) fn settings_provider(
    timestamp: i64,
) -> io::Result<crate::android::package::parcel_info::ProviderInfo> {
    use crate::android::package::app_info::{self, SETTINGS_APK};
    let mut pins = package_cache::PINS.lines().filter_map(|row| {
        let mut fields = row.split_ascii_whitespace();
        (fields.next()? == SETTINGS_APK.trim_start_matches('/')).then(|| fields.next())
    });
    let (Some(Some(pin)), None) = (pins.next(), pins.next()) else {
        return Err(BAD.into());
    };
    let file = source(&system_image()?, SETTINGS_APK)?;
    let meta = file.metadata()?;
    let len = meta.len();
    if !meta.is_file() || len == 0 || len > MAX {
        return Err(BAD.into());
    }
    let len_usize = usize::try_from(len).map_err(|_| io::Error::from(BAD))?;
    let map = crate::platforms::memory::file::ReadOnlyMap::new(file, len_usize)?;
    let info = app_info::settings_provider(&map, pin, timestamp)?;
    if map.metadata()?.len() != len {
        return Err(BAD.into());
    }
    Ok(info)
}

pub(super) fn stage(logs: &Path, defer_packages: bool) -> io::Result<Vec<u8>> {
    let base = crate::platforms::runtime::root().join("target");
    let profiles = base.join("m05-aosp-profile");
    let system = package_cache::directory(&profiles.join(package_cache::SYSTEM))?;
    let product = package_cache::directory(&profiles.join(package_cache::PRODUCT))?;
    let store = package_cache::directory(&base.join("store/sha256"))?;
    let out = private_files::open_directory(&package_cache::directory(logs)?, b"session")?;
    let mut text = String::new();
    source(&out, "/manifest.txt")?.read_to_string(&mut text)?;
    let stat = geometry(&text, "/system/lib64/libbase.so")?;
    // The ART payload's own file system, as for the files already projected.
    let art = geometry(&text, "/apex/com.android.art/lib64/libart.so")?;
    let art_etc = format!("/{}", ART_COMPAT.trim_end_matches("/compatconfig/"));
    if text
        .lines()
        .filter_map(|row| row.split_ascii_whitespace().nth(1))
        .any(|path| path.starts_with(&art_etc))
    {
        return Err(BAD.into());
    }
    for (path, digest) in GRANTS {
        verify(&source(&product, path)?, digest)?;
    }
    let mut deferred = Vec::new();
    let mut dirs = BTreeSet::new();
    let mut manifest = private_files::open_for_append(&out, b"manifest.txt", false)?;
    writeln!(manifest, "dir /apex 0 0 0755")?;
    let mut publish = |guest: &str, digest: &str, stored: bool, defer: bool| -> io::Result<()> {
        let (parent, name) = relative(&out, guest, true)?;
        if !defer {
            let file = if stored {
                source(&store, &format!("/{}/{digest}", &digest[..2]))?
            } else {
                source(&system, guest)?
            };
            private_files::clone_file(&file, &parent, name.as_bytes())?;
            let copy = source(&out, guest)?;
            verify(&copy, digest)?;
            if stored {
                copy.set_permissions(fs::Permissions::from_mode(0o644))?;
            }
        }
        for (end, _) in guest.match_indices('/').skip(1) {
            let dir = &guest[..end];
            if !matches!(dir, "/system" | "/system/framework") && dirs.insert(dir.to_owned()) {
                writeln!(manifest, "dir {dir} 0 0 0755\nfs {dir} {stat}")?;
            }
        }
        // Early Binder workers open every advertised file. Keep both rows
        // private until all four verified copies are ready for SystemServer.
        let output: &mut dyn Write = if defer { &mut deferred } else { &mut manifest };
        writeln!(output, "file {guest} {digest} 0 0 0644\nfs {guest} {stat}")
    };
    for row in package_cache::PINS.lines() {
        let mut fields = row.split_ascii_whitespace();
        publish(
            &format!("/{}", fields.next().ok_or(BAD)?),
            fields.next().ok_or(BAD)?,
            false,
            defer_packages,
        )?;
    }
    publish(PRIVAPP.0, PRIVAPP.1, false, false)?;
    for (guest, digest) in STORE {
        publish(guest, digest, true, false)?;
    }
    let (system_rows, art_rows): (Vec<_>, Vec<_>) = compat_config()?
        .into_iter()
        .partition(|(guest, _)| guest[1..].starts_with(SYSTEM_COMPAT));
    for (guest, digest) in system_rows {
        publish(&guest, digest, true, false)?;
    }
    // Owners and modes of the r1 payload: etc and compatconfig 0:2000 0755,
    // each XML 1000:1000 0644, labelled system_file by the APEX contexts.
    for (index, (guest, digest)) in art_rows.into_iter().enumerate() {
        let (parent, name) = relative(&out, &guest, true)?;
        let file = source(&store, &format!("/{}/{digest}", &digest[..2]))?;
        private_files::clone_file(&file, &parent, name.as_bytes())?;
        let copy = source(&out, &guest)?;
        verify(&copy, digest)?;
        copy.set_permissions(fs::Permissions::from_mode(0o644))?;
        if index == 0 {
            for dir in [art_etc.clone(), format!("{art_etc}/compatconfig")] {
                writeln!(manifest, "dir {dir} 0 2000 0755\nfs {dir} {art}")?;
            }
        }
        writeln!(
            manifest,
            "file {guest} {digest} 1000 1000 0644\nfs {guest} {art}"
        )?;
    }
    for guest in [
        "/data/misc/apexdata/com.android.permission",
        "/data/misc_de/0/apexdata/com.android.permission",
        "/data/misc/critical-events",
        "/data/rollback",
        "/data/rollback-history",
        "/data/rollback-observer",
    ] {
        let (parent, name) = relative(&out, guest, true)?;
        private_files::make_directory(&parent, name.as_bytes())?;
    }
    Ok(deferred)
}

// Only the installer needs APK bodies. Installed applications retain
// the inexpensive pinned profile for queries and permission checks.
fn visit_reviewed_packages(
    mut visit: impl FnMut(&str, Vec<u8>, i64) -> io::Result<()>,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    visit_pinned_files(|file, pin, guest| {
        let before = file.metadata()?;
        if !before.is_file() || before.len() > MAX {
            return Err(BAD.into());
        }
        let mut bytes = Vec::with_capacity(before.len() as usize);
        (&file).take(MAX + 1).read_to_end(&mut bytes)?;
        private_files::same_version(&before, &file.metadata()?)?;
        if bytes.len() as u64 != before.len() || sha256_hex(&bytes) != pin {
            return Err(BAD.into());
        }
        let modified = regime::clock_millis(before.mtime(), before.mtime_nsec())?;
        visit(guest, bytes, modified)
    })
}

// InitAppsHelper.scanSystemDirs on the reviewed immutable product. Parallel
// parsing must not change the order of app IDs or the first permission owner.
pub(super) fn installation_image() -> io::Result<Vec<crate::android::package::settings::ImageApk>> {
    use crate::android::package::settings::ImageApk;
    const PACKAGES: [&str; 13] = [
        "android",
        "com.android.providers.settings",
        "com.android.location.fused",
        "com.android.packageinstaller",
        "com.android.shell",
        "android.ext.shared",
        "com.android.modulemetadata",
        "com.android.adservices.api",
        "com.android.sdksandbox",
        "com.android.safetycenter.resources",
        "com.android.permissioncontroller",
        "com.android.connectivity.resources",
        "android.ext.services",
    ];
    let mut system = std::collections::BTreeMap::new();
    visit_reviewed_packages(|path, bytes, modified| {
        let apk = ImageApk::parse(path, bytes, modified)?;
        if system.insert(apk.name().to_owned(), apk).is_some() {
            return Err(BAD.into());
        }
        Ok(())
    })?;
    if system.len() != PACKAGES.len() {
        return Err(BAD.into());
    }
    PACKAGES
        .into_iter()
        .map(|name| system.remove(name).ok_or(BAD.into()))
        .collect()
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
