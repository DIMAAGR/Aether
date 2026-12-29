//! Settings.writePackageRestrictionsLPr, Android 15 r1. Initial single-app
//! user only. No mutations of an existing user's preferences or restrictions.
use super::{
    domains::Domains,
    entry::{self, Document, Header},
    signing, version,
};
use crate::android::binder::bundle::java_hash;
use crate::android::{admission::AdmittedApp, package::app_info, uuid};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use crate::android::{
    package::{
        Manifest, app_info::APPLICATION_UIDS, inspection, manifest,
        system_config::AbsentOptionalLibraries,
    },
    permissions::Permissions,
};

pub(crate) struct ImageApk {
    manifest: Manifest,
    path: String,
    pub(super) bytes: Vec<u8>,
    modified_ms: i64,
}

impl ImageApk {
    pub(crate) fn parse(path: &str, bytes: Vec<u8>, modified_ms: i64) -> io::Result<Self> {
        let manifest = if path == "/system/framework/framework-res.apk" {
            inspection::platform_manifest(&bytes).map_err(io::Error::other)?
        } else {
            let xml = inspection::manifest_xml(&bytes).map_err(io::Error::other)?;
            manifest::parse(&xml).map_err(io::Error::other)?
        };
        if manifest.declared.auto_verify {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            manifest,
            path: path.to_owned(),
            bytes,
            modified_ms,
        })
    }
    pub(crate) fn provided_java_library_names(&self) -> io::Result<Vec<String>> {
        self.manifest.provided_java_library_names()
    }

    pub(crate) fn name(&self) -> &str {
        &self.manifest.package
    }
}

struct Scanned<'a> {
    code: &'a str,
    lib: String,
    abi: Option<&'static str>,
    info: crate::android::package::app_info::ImageFields,
    signing: super::signing::Signing<'a>,
}

fn image_entry<'a>(apk: &'a ImageApk, platform: Option<&[u8]>) -> io::Result<Scanned<'a>> {
    use crate::{android::package::app_info, shared::codecs::zip::ZipArchive};
    let bad = io::ErrorKind::InvalidData;
    if apk.modified_ms < 0 {
        return Err(bad.into());
    }
    let path = apk.path.as_str();
    let m = &apk.manifest;
    if !path.ends_with(".apk")
        || !path.is_ascii()
        || path
            .split('/')
            .skip(1)
            .any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(bad.into());
    }
    let zip = ZipArchive::parse(&apk.bytes).map_err(|_| bad)?;
    let signing = super::signing::metadata(zip.trailing_data())?;
    let platform_signed =
        platform.map_or(m.package == "android", |cert| cert == signing.certificate);
    if m.shared_user_id.is_some() && !platform_signed {
        return Err(bad.into());
    }
    let mut info = app_info::image_info(m)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", m.package)))?;
    if info.target_sdk_version <= 0 || info.long_version_code < 0 {
        return Err(bad.into());
    }
    let (code, lib, privileged) = if m.package == "android" {
        if path != "/system/framework/framework-res.apk" {
            return Err(bad.into());
        }
        (path, "/system/lib64/framework-res".to_owned(), true)
    } else {
        let (dir, _) = path.rsplit_once('/').ok_or(bad)?;
        let partition = dir
            .strip_prefix("/system/")
            .or_else(|| dir.strip_prefix("/product/"))
            .or_else(|| dir.strip_prefix("/apex/")?.split_once('/').map(|(_, p)| p))
            .ok_or(bad)?;
        let (kind, leaf) = partition.split_once('/').ok_or(bad)?;
        if !matches!(kind, "app" | "priv-app") || leaf.contains('/') {
            return Err(bad.into());
        }
        (dir, format!("{dir}/lib"), kind == "priv-app")
    };
    info.flags |= app_info::FLAG_SYSTEM;
    if privileged {
        info.private_flags |= app_info::PRIVATE_FLAG_PRIVILEGED;
    }
    if path.starts_with("/product/") {
        info.private_flags |= app_info::PRIVATE_FLAG_PRODUCT;
    }
    if platform_signed {
        info.private_flags |= app_info::PRIVATE_FLAG_SIGNED_WITH_PLATFORM_KEY;
    }
    use crate::android::package::inventory::native_abi;
    let mut abi = None;
    for name in zip.entries().iter().filter_map(|e| native_abi(&e.name)) {
        if name != "arm64-v8a" {
            return Err(io::ErrorKind::Unsupported.into());
        }
        abi = Some("arm64-v8a");
    }
    Ok(Scanned {
        code,
        lib,
        abi,
        info,
        signing,
    })
}

// An admitted app can bundle libraries for several ABIs. The guest
// supports exactly one of them. An app without native code has no ABI.
fn guest_abi<'a>(abis: impl Iterator<Item = &'a str>) -> io::Result<Option<&'static str>> {
    let mut abis = abis.peekable();
    if abis.peek().is_none() {
        return Ok(None);
    }
    if abis.any(|abi| abi == "arm64-v8a") {
        Ok(Some("arm64-v8a"))
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
fn app_abi(abis: &[&str]) -> io::Result<Option<&'static str>> {
    guest_abi(abis.iter().copied())
}

#[test]
fn select_only_guest_abi() {
    assert_eq!(app_abi(&[]).unwrap(), None);
    assert_eq!(
        app_abi(&["x86", "arm64-v8a", "armeabi-v7a"])
            .unwrap()
            .as_deref(),
        Some("arm64-v8a")
    );
    assert!(app_abi(&["x86_64", "armeabi-v7a"]).is_err());
}

/// NativeLibrariesIterator only copies `lib*.so` of a release package.
fn select_libraries<'a>(
    native: &'a [crate::android::package::NativeLibrary],
    abi: &str,
    extract: bool,
    mut copy: impl FnMut(&'a crate::android::package::NativeLibrary),
) -> io::Result<()> {
    for lib in native.iter().filter(|lib| lib.abi == abi) {
        if extract {
            let name = lib.path.rsplit('/').next().unwrap_or_default();
            if name.starts_with("lib") && name.ends_with(".so") {
                copy(lib);
            }
        } else {
            // Android 16 on 16 KiB pages still extracts 4 KiB aligned entries.
            if !lib.stored || lib.data_offset % 4096 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "APK opts out of native library extraction with compressed or unaligned libraries",
                ));
            }
            if !lib.page_aligned() {
                copy(lib);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
fn copied_libraries<'a>(
    native: &'a [crate::android::package::NativeLibrary],
    abi: &str,
    extract: bool,
) -> io::Result<Vec<&'a crate::android::package::NativeLibrary>> {
    let mut copies = Vec::new();
    select_libraries(native, abi, extract, |lib| copies.push(lib))?;
    Ok(copies)
}

#[test]
fn copies_only_the_requested_libraries() {
    use crate::android::package::NativeLibrary;
    let lib = |abi: &str, name: &str, stored, data_offset| NativeLibrary {
        abi: abi.into(),
        known_abi: true,
        path: format!("lib/{abi}/{name}"),
        size: 1,
        stored,
        data_offset,
        sha256: String::new(),
    };
    let packed = [
        lib("arm64-v8a", "liba.so", false, 10),
        lib("arm64-v8a", "b.so", false, 20),
        lib("x86_64", "liba.so", false, 30),
    ];
    let copied = copied_libraries(&packed, "arm64-v8a", true).unwrap();
    assert_eq!(copied, [&packed[0]]);
    assert!(copied_libraries(&packed, "arm64-v8a", false).is_err());
    let direct = [
        lib("arm64-v8a", "liba.so", true, 0x4000),
        // Another ABI never decides for the guest.
        lib("x86_64", "liba.so", false, 30),
    ];
    assert!(
        copied_libraries(&direct, "arm64-v8a", false)
            .unwrap()
            .is_empty()
    );
    // Only the one that the pages of the host cannot map in place.
    let mixed = [
        lib("arm64-v8a", "liba.so", true, 0x4000),
        lib("arm64-v8a", "libb.so", true, 0x5000),
    ];
    assert_eq!(copied_libraries(&mixed, "arm64-v8a", false).unwrap(), [&mixed[1]]);
    let odd = [lib("arm64-v8a", "liba.so", true, 0x5010)];
    assert!(copied_libraries(&odd, "arm64-v8a", false).is_err());
    // An explicit request also copies what could be loaded in place.
    assert_eq!(
        copied_libraries(&direct, "arm64-v8a", true).unwrap().len(),
        1
    );
}

struct Scan<'a> {
    ids: Allocation,
    registry: Permissions,
    entries: Vec<Scanned<'a>>,
}

/// Fresh scan only. No removal, reuse, or allocation over a persistent volume.
struct Allocation {
    system: Vec<u32>,
    app: u32,
}

fn allocate<'a>(
    system: impl IntoIterator<Item = &'a Manifest>,
    app: &Manifest,
) -> io::Result<Allocation> {
    let bad = io::ErrorKind::InvalidData;
    let mut system = system.into_iter().peekable();
    if system.peek().is_none_or(|m| m.package != "android")
        || app.shared_user_id.is_some()
        || !manifest::is_package_name(&app.package)
    {
        return Err(bad.into());
    }
    let mut names = BTreeSet::from([app.package.as_str()]);
    let mut ordinary = APPLICATION_UIDS;
    let mut ids = Vec::with_capacity(system.size_hint().0);
    for m in system {
        if !names.insert(m.package.as_str()) {
            return Err(bad.into());
        }
        let id = match (m.package.as_str(), m.shared_user_id.as_deref()) {
            (
                "android" | "com.android.providers.settings" | "com.android.location.fused",
                Some("android.uid.system"),
            ) => 1000,
            ("com.android.shell", Some("android.uid.shell")) => 2000,
            (
                "android"
                | "com.android.providers.settings"
                | "com.android.location.fused"
                | "com.android.shell",
                _,
            ) => return Err(bad.into()),
            (name, None) if manifest::is_package_name(name) => ordinary.next().ok_or(bad)?,
            _ => return Err(bad.into()),
        };
        ids.push(id);
    }
    Ok(Allocation {
        system: ids,
        app: ordinary.next().ok_or(bad)?,
    })
}

/// Build the permission projection using the same ordered, pinned product
/// manifests as an installation. Diagnostics may compare it with a second
/// projection, without publishing grants or creating a package.
pub(crate) fn image_permissions(
    system: &[ImageApk],
    app: &Manifest,
    uid: u32,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<Permissions> {
    let platform = system.first().ok_or(io::ErrorKind::InvalidData)?;
    let mut registry = Permissions::new(&platform.manifest)?;
    for apk in &system[1..] {
        registry.register_image(&apk.manifest)?;
    }
    registry.install(uid, app, None, splits)?;
    Ok(registry)
}

/// The caller authenticates the complete product inventory before scanning.
/// No use of the installed package database to allocate IDs or order owners.
fn scan<'a>(
    system: &'a [ImageApk],
    app: &Manifest,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<Scan<'a>> {
    let ids = allocate(system.iter().map(|apk| &apk.manifest), app)?;
    let registry = image_permissions(system, app, ids.app, splits)?;
    let mut entries = Vec::with_capacity(system.len());
    let mut platform = None;
    for apk in system {
        let entry = image_entry(apk, platform)?;
        platform.get_or_insert(entry.signing.certificate);
        entries.push(entry);
    }
    Ok(Scan {
        ids,
        registry,
        entries,
    })
}

/// Reconstruct the public certificate metadata of an already bound APK.
/// This parser alone never authenticates a signature.
pub(crate) fn certificate_metadata(
    apk: &[u8],
) -> io::Result<(crate::android::package::signature::Scheme, String)> {
    use crate::android::package::signature::Scheme;
    use crate::shared::{algorithms::digest::sha256_hex, codecs::zip::ZipArchive};
    let zip = ZipArchive::parse(apk).map_err(|_| io::ErrorKind::InvalidData)?;
    let signing = signing::metadata(zip.trailing_data())?;
    let scheme = match signing.scheme {
        2 => Scheme::V2,
        3 => Scheme::V3,
        _ => return Err(io::ErrorKind::Unsupported.into()),
    };
    Ok((scheme, sha256_hex(signing.certificate)))
}

/// The native permission and seinfo profile only represents ordinary apps
/// whose signing identity does not match the installed system packages.
fn check_external_certificate<'a>(
    certificate: &[u8],
    mut image_certificates: impl Iterator<Item = &'a [u8]>,
) -> io::Result<()> {
    if image_certificates.any(|known| known == certificate) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "certificado do aplicativo coincide com pacote da imagem de plataforma",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Stamp {
    modified_ms: i64,
    updated_ms: i64,
}

// Resolve each stamp after its domain, in emission order. The serializer
// already knows the unique scanned image entry for this name.
trait PackageTimes {
    fn stamp(&mut self, name: &str, image: Option<&ImageApk>) -> io::Result<Stamp>;
}

struct InstallTimes<'a> {
    app: Stamp,
    previous: Option<super::Records<'a>>,
}

impl PackageTimes for InstallTimes<'_> {
    fn stamp(&mut self, name: &str, image: Option<&ImageApk>) -> io::Result<Stamp> {
        let Some(apk) = image else {
            return Ok(self.app);
        };
        let updated_ms = match &self.previous {
            None => self.app.updated_ms,
            Some(old) => {
                let row = old.get(name.as_bytes()).ok_or(io::ErrorKind::InvalidData)?;
                super::time(row, b"ut")?
            }
        };
        Ok(Stamp {
            modified_ms: apk.modified_ms,
            updated_ms,
        })
    }
}

// Reference captures supply both timestamps independently of the image.
#[cfg(test)]
impl<F: FnMut(&str) -> io::Result<Stamp>> PackageTimes for F {
    fn stamp(&mut self, name: &str, _: Option<&ImageApk>) -> io::Result<Stamp> {
        self(name)
    }
}

pub(crate) struct Application<'a> {
    inventory: &'a crate::android::package::Inventory,
    apk: &'a [u8],
    signing: signing::Signing<'a>,
    code: String,
    libraries: Option<AbsentOptionalLibraries>,
    /// The APKs beside the base, whose bytes the caller has verified.
    splits: &'a [SplitCode<'a>],
}

/// What the volume keeps of another APK of the app.
pub(crate) struct SplitCode<'a> {
    pub(crate) split: &'a crate::android::admission::Split,
    pub(crate) bytes: &'a [u8],
    pub(crate) native: &'a [crate::android::package::NativeLibrary],
}

pub(crate) struct PackageFiles {
    pub(crate) packages: Vec<u8>,
    pub(crate) list: String,
    pub(crate) restrictions: Vec<u8>,
}

/// Single fresh user. Code must be staged under code_path before sealing.
/// The caller supplies the mtime of that file and holds the volume lease.
impl<'a> Application<'a> {
    pub(crate) fn new(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        let app =
            AdmittedApp::for_process_digest(&inventory.sha256).ok_or(io::ErrorKind::InvalidData)?;
        if app.package() != inventory.manifest.package
            || inventory.manifest.version_code != Some(app.version())
            || app_info::target_sdk(&inventory.manifest)? != i32::from(app.target_sdk())
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let signing = signing::admitted(apk, app)?;
        Self::with_signing(inventory, apk, signing, libraries)
    }

    pub(crate) fn authenticated(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        verified: &crate::android::package::signature::VerifiedSignature,
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        if inventory.sha256 != verified.sha256
            || !crate::android::admission::package_name(&inventory.manifest.package)
            || !inventory
                .manifest
                .version_code
                .is_some_and(|version| version > 0)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let signing = signing::authenticated(apk, verified)?;
        Self::with_signing(inventory, apk, signing, libraries)
    }

    fn with_signing(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        signing: signing::Signing<'a>,
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        use crate::platforms::process::entropy;
        let mut first = [0; 16];
        let mut second = [0; 16];
        entropy(&mut first)?;
        entropy(&mut second)?;
        let code = app_info::code_path(&inventory.manifest.package, &first, &second);
        Ok(Self {
            inventory,
            apk,
            signing,
            code,
            libraries,
            splits: &[],
        })
    }

    /// Exactly the splits of the app that was admitted.
    pub(crate) fn with_splits(mut self, splits: &'a [SplitCode<'a>]) -> io::Result<Self> {
        let app = AdmittedApp::for_process_digest(&self.inventory.sha256)
            .ok_or(io::ErrorKind::InvalidData)?;
        if !splits.iter().map(|part| part.split).eq(app.splits()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.splits = splits;
        Ok(self)
    }

    pub(crate) fn splits(&self) -> &'a [SplitCode<'a>] {
        self.splits
    }

    /// The ABI of the whole app, wherever its libraries are.
    fn abi(&self) -> io::Result<Option<&'static str>> {
        let base = self.inventory.native.iter();
        let splits = self.splits.iter().flat_map(|part| part.native);
        guest_abi(base.chain(splits).map(|lib| lib.abi.as_str()))
    }

    pub(crate) fn inventory(&self) -> &'a crate::android::package::Inventory {
        self.inventory
    }

    pub(crate) fn apk(&self) -> &'a [u8] {
        self.apk
    }

    /// Libraries that NativeLibraryHelper copies into lib/<isa>, a directory
    /// it creates even for direct loads. None without code for the guest.
    /// A package that opts out of the copy must be loadable from the APK.
    pub(crate) fn extracted_libraries(
        &self,
    ) -> io::Result<Option<Vec<(&'a [u8], &'a crate::android::package::NativeLibrary)>>> {
        let Some(abi) = self.abi()? else {
            return Ok(None);
        };
        let info =
            app_info::scan_info_with_libraries(&self.inventory.manifest, self.libraries.as_ref())?;
        let extract = info.flags & app_info::FLAG_EXTRACT_NATIVE_LIBS != 0;
        let base = (self.apk, self.inventory.native.as_slice());
        let splits = self.splits.iter().map(|part| (part.bytes, part.native));
        let mut copies = Vec::new();
        for (apk, native) in std::iter::once(base).chain(splits) {
            // Stage only borrows here. A late error drops the entire selection.
            select_libraries(native, abi, extract, |lib| copies.push((apk, lib)))?;
        }
        Ok(Some(copies))
    }

    pub(crate) fn code_path(&self) -> &str {
        &self.code
    }
}

pub(crate) struct Product<'a> {
    pub(crate) system: &'a [ImageApk],
    pub(crate) profile: crate::android::package::authority::SystemPackages,
    pub(crate) rules: crate::android::package::system_config::Collector,
}

impl Product<'_> {
    pub(crate) fn files(
        mut self,
        app: Application<'_>,
        modified_ms: i64,
        installed_ms: i64,
        modules: impl Iterator<Item = &'static str> + Clone,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        inodes: impl FnOnce(&[crate::android::installd::DataRequest]) -> io::Result<Vec<[u64; 2]>>,
    ) -> io::Result<PackageFiles> {
        let bad = io::ErrorKind::InvalidData;
        let manifest = &app.inventory.manifest;
        let name = manifest.package.as_str();
        let version = manifest.version_code.ok_or(bad)?;
        let sdk = app_info::target_sdk(manifest)?;
        let target = u16::try_from(sdk).map_err(|_| bad)?;
        let scan = scan(self.system, manifest, || Ok(self.rules.take_splits()))?;
        check_external_certificate(
            app.signing.certificate,
            scan.entries.iter().map(|entry| entry.signing.certificate),
        )?;
        let packages = scan.fresh_document(
            read,
            self.system,
            &app,
            modules.clone(),
            InstallTimes {
                app: Stamp {
                    modified_ms,
                    updated_ms: installed_ms,
                },
                previous: None,
            },
        )?;
        use crate::android::installd::DataRequest;
        let mut requests = Vec::with_capacity(self.system.len());
        for ((apk, &uid), entry) in self.system.iter().zip(&scan.ids.system).zip(&scan.entries) {
            if apk.name() == self.profile.sdk_sandbox {
                continue;
            }
            let target = entry.info.target_sdk_version;
            let seinfo = super::system_se_info(
                apk.name(),
                self.profile.sdk_sandbox,
                entry.info.private_flags as u32,
                target as u32,
            );
            requests.push(DataRequest::new(apk.name(), uid, target, &seinfo)?);
        }
        requests.push(DataRequest::new(
            name,
            scan.ids.app,
            sdk,
            &app_info::default_se_info(sdk),
        )?);
        let pairs = inodes(&requests)?;
        if pairs.len() != requests.len() {
            return Err(bad.into());
        }
        let mut pairs = pairs.into_iter();
        let mut system = Vec::with_capacity(self.system.len() + modules.size_hint().0);
        for apk in self.system {
            let name = apk.name();
            let data = if name == self.profile.sdk_sandbox {
                None
            } else {
                Some(pairs.next().ok_or(bad)?)
            };
            system.push(Installed {
                name,
                first_install_ms: installed_ms,
                data,
            });
        }
        system.extend(modules.map(|name| Installed {
            name,
            first_install_ms: installed_ms,
            data: None,
        }));
        let installed_app = Installed {
            name,
            first_install_ms: installed_ms,
            data: Some(pairs.next().ok_or(bad)?),
        };
        let restrictions = restrictions(&system, &installed_app)?;
        // Reopen through the same parser used at launch before publication.
        let records = super::PackageRecords::read(&packages, name, version, target)?;
        let launch = records.state(&restrictions)?;
        if launch.data != installed_app.data
            || !launch.package.stopped
            || launch.package.app_id as u32 != scan.ids.app
            || launch.package.first_install_time != installed_ms
            || launch.package.last_update_time != installed_ms
        {
            return Err(bad.into());
        }
        let info = app_info::application_info_with_libraries(
            manifest,
            &launch.package,
            0,
            0,
            app.libraries.as_ref(),
        )?;
        let list = records.list(&info, self.profile, &self.rules)?;
        Ok(PackageFiles {
            packages,
            list,
            restrictions,
        })
    }
}

impl Product<'_> {
    /// The records after an update of the app of `before`. The packages of
    /// the image keep their times, and every package its uid and its domain.
    pub(crate) fn updated(
        mut self,
        app: &Application<'_>,
        modified_ms: i64,
        updated_ms: i64,
        modules: impl Iterator<Item = &'static str>,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        before: &[u8],
    ) -> io::Result<Vec<u8>> {
        let bad = io::ErrorKind::InvalidData;
        let manifest = &app.inventory.manifest;
        let scan = scan(self.system, manifest, || Ok(self.rules.take_splits()))?;
        check_external_certificate(
            app.signing.certificate,
            scan.entries.iter().map(|entry| entry.signing.certificate),
        )?;
        let old = super::named_records(before, b"package", Some(b"packages"))?;
        let domains = crate::android::binary_xml::domain_ids(before)?;
        let times = InstallTimes {
            app: Stamp {
                modified_ms,
                updated_ms,
            },
            previous: Some(old),
        };
        scan.document(
            version::start(read)?,
            self.system,
            app,
            modules,
            times,
            |name| domains.get(name.as_bytes()).copied().ok_or(bad.into()),
        )
    }
}

impl Scan<'_> {
    fn fresh_document(
        &self,
        read: impl FnMut(&str) -> io::Result<Option<String>>,
        system: &[ImageApk],
        app: &Application<'_>,
        modules: impl Iterator<Item = &'static str>,
        times: impl PackageTimes,
    ) -> io::Result<Vec<u8>> {
        self.document(version::start(read)?, system, app, modules, times, |_| {
            uuid::random_bytes()
        })
    }

    // Keys are assigned in scan order. Settings writes packages in ArrayMap order.
    fn document(
        &self,
        mut doc: Document,
        system: &[ImageApk],
        app: &Application<'_>,
        modules: impl Iterator<Item = &'static str>,
        mut times: impl PackageTimes,
        mut domain_id: impl FnMut(&str) -> io::Result<[u8; 16]>,
    ) -> io::Result<Vec<u8>> {
        let bad = io::ErrorKind::InvalidData;
        let m = &app.inventory.manifest;
        if system.len() != self.entries.len() {
            return Err(bad.into());
        }
        let identity = &app.signing;
        let abi = app.abi()?;
        entry::permissions(&mut doc, &self.registry)?;
        let mut tables = signing::Tables::default();
        let mut rows = BTreeMap::new();
        for (i, apk) in system.iter().enumerate() {
            tables.install(&self.entries[i].signing)?;
            if rows.insert(java_hash(apk.name()), Some(i)).is_some() {
                return Err(bad.into());
            }
        }
        tables.install(identity)?;
        if rows.insert(java_hash(&m.package), None).is_some() {
            return Err(bad.into());
        }
        let mut domains = Domains::default();
        for module in modules {
            domains.add(module, domain_id(module)?, true, false)?;
        }
        for index in rows.into_values() {
            let name = index.map_or(m.package.as_str(), |i| system[i].name());
            let auto_verify = index.is_none() && m.declared.auto_verify;
            let domain = domains.add(name, domain_id(name)?, false, auto_verify)?;
            let Stamp {
                modified_ms,
                updated_ms,
            } = times.stamp(name, index.map(|i| &system[i]))?;
            if let Some(i) = index {
                let e = &self.entries[i];
                entry::write_header(
                    &mut doc,
                    &Header {
                        name,
                        code: e.code,
                        lib: &e.lib,
                        abi: e.abi,
                        uid: self.ids.system[i],
                        modified_ms,
                        updated_ms,
                        domain,
                    },
                    &e.info,
                )?;
                tables.package(&mut doc, &e.signing)?;
            } else {
                let state = app_info::PackageState {
                    code_path: app.code.clone(),
                    app_id: self.ids.app as i32,
                    se_info: app_info::default_se_info(app_info::target_sdk(m)?),
                    primary_cpu_abi: abi.map(str::to_owned),
                    first_install_time: updated_ms,
                    last_update_time: updated_ms,
                    stopped: true,
                    splits: Vec::new(),
                };
                entry::start_package(
                    &mut doc,
                    m,
                    &state,
                    modified_ms,
                    domain,
                    app.libraries.as_ref(),
                )?;
                tables.package(&mut doc, identity)?;
            }
            doc.emit(0x33, b"package", &[])?;
        }
        for (uid, name) in [(1000u32, "android.uid.system"), (2000, "android.uid.shell")] {
            let i = self.ids.system.iter().position(|v| *v == uid).ok_or(bad)?;
            doc.emit(0x32, b"shared-user", &[])?;
            doc.emit(0x2f, b"name", name.as_bytes())?;
            doc.emit(0x6f, b"userId", &uid.to_be_bytes())?;
            tables.signatures(&mut doc, &self.entries[i].signing)?;
            doc.emit(0x33, b"shared-user", &[])?;
        }
        domains.write(&mut doc)?;
        tables.finish(&mut doc)?;
        doc.emit(0x33, b"packages", &[])?;
        doc.bytes.push(0x11);
        Ok(doc.bytes)
    }
}

#[cfg(test)]
pub(crate) fn compare_installation(
    xml: &[u8],
    system: &[ImageApk],
    apk: &[u8],
    modules: impl Iterator<Item = &'static str> + Clone,
    mut read: impl FnMut(&str) -> io::Result<Option<String>>,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<()> {
    use crate::{
        android::{admission::AdmittedApp, package::inspect},
        shared::algorithms::digest::sha256_hex,
    };
    let bad = io::ErrorKind::InvalidData;
    let app = AdmittedApp::from_digest(&sha256_hex(apk)).ok_or(bad)?;
    let inventory = inspect(apk).map_err(io::Error::other)?;
    let m = &inventory.manifest;
    assert_eq!(app.package(), m.package);
    let scanned = scan(system, m, splits)?;
    let Scan {
        ids,
        registry,
        entries,
    } = &scanned;
    let records = super::named_records(xml, b"package", Some(b"packages"))?;
    assert_eq!(records.len(), system.len() + 1);
    let mut differences = Vec::new();
    for ((apk, uid), entry) in system.iter().zip(&ids.system).zip(entries) {
        let name = apk.name();
        let row = records.get(name.as_bytes()).ok_or(bad)?;
        assert_eq!(
            row[b"ft".as_slice()],
            (9, apk.modified_ms.to_be_bytes().as_slice()),
            "{name}"
        );
        assert_eq!(
            row[b"codePath".as_slice()],
            (2, entry.code.as_bytes()),
            "{name}"
        );
        assert_eq!(
            row[b"nativeLibraryPath".as_slice()],
            (2, entry.lib.as_bytes()),
            "{name}"
        );
        assert_eq!(
            row.get(b"primaryCpuAbi".as_slice()).copied(),
            entry.abi.map(|a| (2, a.as_bytes())),
            "{name}"
        );
        for (field, value) in [
            ("publicFlags", entry.info.flags),
            ("privateFlags", entry.info.private_flags),
            ("targetSdkVersion", entry.info.target_sdk_version),
        ] {
            let (kind, expected) = row[field.as_bytes()];
            assert_eq!(kind, 6);
            let expected = i32::from_be_bytes(expected.try_into().unwrap());
            if expected != value {
                differences.push((name, field, format!("{:08x}", expected ^ value)));
            }
        }
        assert_eq!(
            row[b"version".as_slice()],
            (8, entry.info.long_version_code.to_be_bytes().as_slice()),
            "{name}"
        );
        let key = if APPLICATION_UIDS.contains(uid) {
            b"userId".as_slice()
        } else {
            b"sharedUserId"
        };
        assert_eq!(
            row.get(key),
            Some(&(6, uid.to_be_bytes().as_slice())),
            "{name}"
        );
    }
    assert_eq!(
        ids.app,
        super::installation(xml, app.package(), app.version(), app.target_sdk())?.uid
    );
    assert!(differences.is_empty(), "{differences:?}");
    println!("app uid {}", ids.app);
    super::signing::compare_signing(xml, system, app, apk)?;
    super::entry::compare_permissions(xml, registry)?;
    let reference = crate::android::binary_xml::domain_ids(xml)?;
    let stamp = |name: &str| {
        let row = records.get(name.as_bytes()).ok_or(bad)?;
        Ok(Stamp {
            modified_ms: i64::from_be_bytes(row[b"ft".as_slice()].1.try_into().map_err(|_| bad)?),
            updated_ms: super::time(row, b"ut")?,
        })
    };
    let installed = super::installation(xml, app.package(), app.version(), app.target_sdk())?;
    let actual = scanned.document(
        version::start(&mut read)?,
        system,
        &Application {
            splits: &[],
            inventory: &inventory,
            apk,
            signing: signing::admitted(apk, app)?,
            code: installed.code_path.to_owned(),
            libraries: None,
        },
        modules.clone(),
        stamp,
        |n| reference.get(n.as_bytes()).copied().ok_or(bad.into()),
    )?;
    assert_eq!(actual.iter().zip(xml).position(|(a, b)| a != b), None);
    assert_eq!(actual.len(), xml.len());
    println!(
        "complete packages.xml {} bytes, {} domains",
        actual.len(),
        reference.len()
    );
    let fresh = scanned.fresh_document(
        read,
        system,
        &Application {
            splits: &[],
            inventory: &inventory,
            apk,
            signing: signing::admitted(apk, app)?,
            code: app_info::code_path(&m.package, &[1; 16], &[2; 16]),
            libraries: None,
        },
        modules,
        stamp,
    )?;
    let current = super::installation(&fresh, app.package(), app.version(), app.target_sdk())?;
    assert_eq!(current.uid, ids.app);
    assert_eq!(current.abi, installed.abi);
    let domains = crate::android::binary_xml::domain_ids(&fresh)?;
    assert_eq!(domains.len(), reference.len());
    for (name, row) in super::named_records(&fresh, b"package", Some(b"packages"))? {
        assert!(domains[name] != reference[name]);
        assert_eq!(row[b"domainSetId".as_slice()].1, uuid::label(domains[name]));
    }
    Ok(())
}

pub(crate) struct Installed<'a> {
    pub(crate) name: &'a str,
    pub(crate) first_install_ms: i64,
    // Packages without app data (e.g. APEX) have neither inode.
    pub(crate) data: Option<[u64; 2]>,
}

pub(crate) fn restrictions(system: &[Installed<'_>], app: &Installed<'_>) -> io::Result<Vec<u8>> {
    let invalid = io::ErrorKind::InvalidData;
    if app.data.is_none() || app.name == "android" || !system.iter().any(|p| p.name == "android") {
        return Err(invalid.into());
    }
    let mut rows = BTreeMap::new();
    let mut inodes = BTreeSet::new();
    for p in system.iter().chain([app]) {
        if p.first_install_ms <= 0
            || (p.name != "android" && !super::super::manifest::is_package_name(p.name))
            || p.name.len() > u16::MAX as usize
        {
            return Err(invalid.into());
        }
        if let Some(pair) = p.data {
            for inode in pair {
                if inode == 0 || inode > i64::MAX as u64 || !inodes.insert(inode) {
                    return Err(invalid.into());
                }
            }
        }
        // ArrayMap orders equal hashes by insertion history, not name.
        if rows.insert(java_hash(p.name), p).is_some() {
            return Err(invalid.into());
        }
    }

    let mut doc = Document::default();
    doc.bytes.extend(b"ABX\0\x10");
    doc.emit(0x32, b"package-restrictions", &[])?;
    for p in rows.into_values() {
        doc.emit(0x32, b"pkg", &[])?;
        doc.emit(0x2f, b"name", p.name.as_bytes())?;
        if let Some([ce, de]) = p.data {
            doc.emit(0x8f, b"ceDataInode", &ce.to_be_bytes())?;
            doc.emit(0x8f, b"deDataInode", &de.to_be_bytes())?;
        }
        if p.name == app.name {
            doc.emit(0xcf, b"stopped", &[])?;
            doc.emit(0xcf, b"nl", &[])?;
        }
        doc.emit(
            0x9f,
            b"first-install-time",
            &p.first_install_ms.to_be_bytes(),
        )?;
        doc.emit(0x33, b"pkg", &[])?;
    }
    for tag in [
        b"preferred-activities".as_slice(),
        b"persistent-preferred-activities",
        b"crossProfile-intent-filters",
        b"default-apps",
    ] {
        doc.emit(0x32, tag, &[])?;
        doc.emit(0x33, tag, &[])?;
    }
    doc.emit(0x33, b"package-restrictions", &[])?;
    doc.bytes.push(0x11);
    Ok(doc.bytes)
}

#[cfg(test)]
mod tests {
    use super::super::{named_records, on_component_use, time, user_state};
    use super::*;

    #[test]
    fn ordinary_installation_refuses_certificates_of_the_platform_image() -> io::Result<()> {
        let image = [b"platform".as_slice(), b"other-system-app".as_slice()];
        check_external_certificate(b"own-test-certificate", image.into_iter())?;
        for certificate in image {
            assert_eq!(
                check_external_certificate(certificate, image.into_iter())
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::Unsupported,
            );
        }
        Ok(())
    }

    #[test]
    fn only_reviewed_shared_users_skip_ordinary_allocation() -> io::Result<()> {
        let make = |name: &str, shared: Option<&str>| Manifest {
            package: name.into(),
            shared_user_id: shared.map(str::to_owned),
            ..Manifest::default()
        };
        let mut image = [
            make("android", Some("android.uid.system")),
            make("dev.first", None),
            make("com.android.shell", Some("android.uid.shell")),
            make("dev.second", None),
        ];
        let app = make("dev.app", None);
        let ids = allocate(&image, &app)?;
        assert_eq!(ids.system, [1000, 10000, 2000, 10001]);
        assert_eq!(ids.app, 10002);
        assert!(allocate(&image[1..], &app).is_err());
        assert!(allocate(&image, &image[1]).is_err());
        assert!(allocate(&image, &make("dev.app", Some("android.uid.system"))).is_err());
        image[1].shared_user_id = Some("android.uid.shell".into());
        assert!(allocate(&image, &app).is_err());
        Ok(())
    }

    #[test]
    fn new_user_has_one_stopped_app_and_no_shared_directory() -> io::Result<()> {
        let platform = Installed {
            name: "android",
            first_install_ms: 1,
            data: Some([1, 2]),
        };
        let module = Installed {
            name: "dev.module",
            first_install_ms: 2,
            data: None,
        };
        let system = [platform, module];
        let app = Installed {
            name: "dev.Aa",
            first_install_ms: 3,
            data: Some([3, 4]),
        };
        let bytes = restrictions(&system, &app)?;
        let read = |b| named_records(b, b"pkg", Some(b"package-restrictions"));
        let users = read(&bytes)?;
        assert_eq!(users.len(), 3);
        assert_eq!(user_state(&users, app.name)?, (3, true));
        assert_eq!(user_state(&users, "dev.module")?, (2, false));
        let active = on_component_use(&bytes, app.name)?.unwrap();
        assert_eq!(user_state(&read(&active)?, app.name)?, (3, false));
        assert!(on_component_use(&active, app.name)?.is_none());
        for data in [
            None,
            Some([0, 5]),
            Some([5, 5]),
            Some([1, 5]),
            Some([5, u64::MAX]),
        ] {
            assert!(restrictions(&system, &Installed { data, ..app }).is_err());
        }
        for name in ["android", "dev.module", "bad/path", "dev."] {
            assert!(restrictions(&system, &Installed { name, ..app }).is_err());
        }
        assert!(
            restrictions(
                &system,
                &Installed {
                    first_install_ms: 0,
                    ..app
                }
            )
            .is_err()
        );
        let [platform, module] = system;
        let collision = Installed {
            name: "dev.BB",
            ..module
        };
        assert_eq!(java_hash(collision.name), java_hash(app.name));
        assert!(restrictions(&[platform, collision], &app).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires retained user-0 package restrictions and package name"]
    fn initial_records_match_after_first_component_use() -> io::Result<()> {
        let invalid = io::ErrorKind::InvalidData;
        let dir =
            std::path::PathBuf::from(std::env::var_os("AETHER_LIST_REFERENCE").ok_or(invalid)?);
        let package = std::env::var("AETHER_RESTRICTIONS_APP").map_err(|_| invalid)?;
        let bytes = std::fs::read(dir.join("users/0/package-restrictions.xml"))?;
        let records = named_records(&bytes, b"pkg", Some(b"package-restrictions"))?;
        let mut system = Vec::new();
        let mut app = None;
        for (name, row) in records {
            let data = super::super::data_inodes(&row)?;
            let p = Installed {
                name: std::str::from_utf8(name).map_err(|_| invalid)?,
                first_install_ms: time(&row, b"first-install-time")?,
                data,
            };
            if p.name == package {
                app = Some(p)
            } else {
                system.push(p)
            }
        }
        let initial = restrictions(&system, &app.ok_or(invalid)?)?;
        let actual = on_component_use(&initial, &package)?.ok_or(invalid)?;
        assert_eq!(actual, bytes);
        Ok(())
    }
}
