//! The `installd` of the session: the privileged file operations PackageManager
//! asks for, ported from Android 15 r1 (`frameworks/native/cmds/installd`).
//!
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

mod app_data;
#[cfg(feature = "keystore")]
mod initial;
#[cfg(feature = "keystore")]
pub(crate) use initial::request_data;
#[cfg(feature = "keystore")]
pub use initial::serve_initial_data;
mod layout;
mod seapp;
mod storage;

use super::admission::AdmittedApp;
use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostClient, HostEvent, HostService, Service, Stability},
    wire::{Reader, Writer},
};
use app_data::{AppData, CreateArgs, Created};
use seapp::SeappContexts;
use std::{
    fs::File,
    io::{self, Write},
    os::unix::{fs::MetadataExt, net::UnixStream},
};
use std::{io::Read, os::fd::AsFd};

#[cfg(feature = "keystore")]
pub(crate) fn session_contexts() -> std::path::PathBuf {
    let file = if cfg!(feature = "bundled-runtime") {
        "config/plat_seapp_contexts"
    } else {
        "tests/fixtures/installd/plat_seapp_contexts"
    };
    crate::platforms::runtime::root().join(file)
}

pub(crate) fn verify_contexts(bytes: &[u8]) -> io::Result<()> {
    if crate::shared::algorithms::digest::sha256_hex(bytes)
        != "1c11a3948878598e79a798fb2dec66e610fccb8e3d53082c40535ca2a97fefbf"
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

/// AppDataHelper.prepareAppData and Installer.buildCreateAppDataArgs for
/// fresh, internal user-0 packages without SDK library dependencies.
#[cfg(feature = "keystore")]
pub(crate) struct DataRequest(CreateArgs);

#[cfg(feature = "keystore")]
impl DataRequest {
    const STORAGE: i32 = app_data::STORAGE_CE | app_data::STORAGE_DE;

    fn valid_identity(uid: u32, target_sdk: i32) -> bool {
        target_sdk > 0 && matches!(uid, 1000 | 2000 | 10000..=19999)
    }

    pub(crate) fn new(package: &str, uid: u32, target_sdk: i32, seinfo: &str) -> io::Result<Self> {
        if !Self::valid_identity(uid, target_sdk) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self(CreateArgs {
            package: package.to_owned(),
            app: uid as i32,
            target_sdk,
            flags: Self::STORAGE,
            seinfo: format!("{seinfo}:complete"),
            ..CreateArgs::default()
        }))
    }
}

/// Bootstrap only a private, empty lease. In particular, refuse a populated
/// directory before layout::prepare can assign its initial root identity.
#[cfg(feature = "keystore")]
pub(crate) fn prepare_empty(storage: File) -> io::Result<()> {
    let root = storage::Directory::private(storage.try_clone()?)?;
    if !root.entries()?.is_empty() {
        return Err(io::ErrorKind::DirectoryNotEmpty.into());
    }
    let data = layout::prepare(storage)?;
    if !layout::prepared_ce(&data)? {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

#[cfg(all(test, feature = "keystore"))]
pub(crate) fn check_initial_data(
    storage: File,
    requests: &[DataRequest],
    list: &str,
    app: AdmittedApp,
) -> io::Result<Vec<[u64; 2]>> {
    let data = AppData {
        data: layout::reopen(storage)?,
        contexts: SeappContexts::parse(seapp::tests::REFERENCE)?,
        authorize: Box::new(|_, _, _| Ok(())),
    };
    let mut pairs = Vec::new();
    for DataRequest(args) in requests {
        let mut row = list
            .lines()
            .map(|line| line.split_ascii_whitespace())
            .find(|fields| fields.clone().next() == Some(&args.package))
            .ok_or(io::ErrorKind::InvalidData)?;
        assert_eq!(row.nth(1), Some(args.app.to_string().as_str()));
        assert_eq!(format!("{}:complete", row.nth(2).unwrap()), args.seinfo);
        assert!(
            args.seinfo
                .contains(&format!(":targetSdkVersion={}", args.target_sdk))
        );
        let result = data.create_app_data(args);
        assert_eq!(result.status, Ok(()), "{}", args.package);
        let ce = data.data.walk(&format!("data/{}", args.package))?;
        let de = data.data.walk(&format!("user_de/0/{}", args.package))?;
        let pair = [ce.inode()?, de.inode()?];
        assert_eq!(pair, [result.ce_inode as u64, result.de_inode as u64]);
        assert_eq!(ce.identity()?, de.identity()?);
        assert_eq!(ce.identity()?.uid, args.app as u32);
        if args.package == app.package() {
            assert_eq!(data.installed_inodes(app)?, (pair[0], pair[1]));
        }
        pairs.push(pair);
    }
    Ok(pairs)
}

const DESCRIPTOR: &str = "android.os.IInstalld";

/// Transaction codes follow this order from 1, as in the pinned services.jar.
const METHODS: [&str; 52] = [
    "createUserData",
    "destroyUserData",
    "setFirstBoot",
    "createAppData",
    "createAppDataBatched",
    "reconcileSdkData",
    "restoreconAppData",
    "migrateAppData",
    "clearAppData",
    "destroyAppData",
    "fixupAppData",
    "getAppSize",
    "getUserSize",
    "getExternalSize",
    "getAppCrates",
    "getUserCrates",
    "setAppQuota",
    "moveCompleteApp",
    "dexopt",
    "controlDexOptBlocking",
    "rmdex",
    "mergeProfiles",
    "dumpProfiles",
    "copySystemProfile",
    "clearAppProfiles",
    "destroyAppProfiles",
    "deleteReferenceProfile",
    "createProfileSnapshot",
    "destroyProfileSnapshot",
    "rmPackageDir",
    "freeCache",
    "linkNativeLibraryDirectory",
    "createOatDir",
    "linkFile",
    "moveAb",
    "deleteOdex",
    "reconcileSecondaryDexFile",
    "hashSecondaryDexFile",
    "invalidateMounts",
    "isQuotaSupported",
    "prepareAppProfile",
    "snapshotAppData",
    "restoreAppDataSnapshot",
    "destroyAppDataSnapshot",
    "destroyCeSnapshotsNotSpecified",
    "tryMountDataMirror",
    "onPrivateVolumeRemoved",
    "migrateLegacyObbData",
    "cleanupInvalidPackageDirs",
    "getOdexVisibility",
    "createFsveritySetupAuthToken",
    "enableFsverity",
];

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;

const AID_ROOT: u32 = 0;
const AID_SYSTEM: u32 = 1000;

const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_UNSUPPORTED_OPERATION: i32 = -7;
const EX_SERVICE_SPECIFIC: i32 = -8;

// Linux error numbers: PackageManager reads them.
const EPERM: i32 = 1;
const ENOENT: i32 = 2;
const EIO: i32 = 5;
const EACCES: i32 = 13;
const EEXIST: i32 = 17;
const ENOTDIR: i32 = 20;
const EINVAL: i32 = 22;
const ENOSPC: i32 = 28;
const ENOSYS: i32 = 38;
const ENOTEMPTY: i32 = 39;
const ELOOP: i32 = 40;

/// `binder::Status` other than success.
#[derive(Clone, Debug, PartialEq)]
struct Failure {
    exception: i32,
    // Only EX_SERVICE_SPECIFIC carries it.
    code: i32,
    message: String,
}

impl Failure {
    fn exception(exception: i32, message: impl Into<String>) -> Self {
        Self {
            exception,
            code: 0,
            message: message.into(),
        }
    }

    fn argument(message: impl Into<String>) -> Self {
        Self::exception(EX_ILLEGAL_ARGUMENT, message)
    }

    fn service(code: i32, message: impl Into<String>) -> Self {
        Self {
            exception: EX_SERVICE_SPECIFIC,
            code,
            message: message.into(),
        }
    }

    fn io(error: &io::Error, what: impl std::fmt::Display) -> Self {
        use io::ErrorKind as Kind;
        let code = match error.kind() {
            Kind::NotFound => ENOENT,
            Kind::PermissionDenied if error.raw_os_error() == Some(EPERM) => EPERM,
            Kind::PermissionDenied => EACCES,
            Kind::AlreadyExists => EEXIST,
            Kind::NotADirectory => ENOTDIR,
            Kind::InvalidInput => EINVAL,
            Kind::StorageFull => ENOSPC,
            Kind::DirectoryNotEmpty => ENOTEMPTY,
            _ if error.raw_os_error() == Some(libc::ELOOP) => ELOOP,
            _ => EIO,
        };
        Self::service(code, format!("{what}: {error}"))
    }

    fn write(&self, reply: &mut Writer) {
        reply.i32(self.exception).string(&self.message).i32(0); // empty remote stack trace
        if self.exception == EX_SERVICE_SPECIFIC {
            reply.i32(self.code);
        }
    }
}

/// Only the supervisor selects the operation and the admitted package.
#[doc(hidden)]
pub enum Receipt {
    Creation(String),
    Installed(AdmittedApp),
}

struct Installed<'a> {
    data: AppData<'a>,
    app: AdmittedApp,
    pending: Option<UnixStream>,
}

// The supervisor verifies these fields independently. The caller owns
// the receipt type, eligibility and single-use endpoint.
fn receipt(tag: &[u8; 4], uid: u32, sdk: i32, ce: u64, de: u64, package: &str) -> Vec<u8> {
    const HEADER: usize = 4 + 4 + 4 + 8 + 8;
    let mut record = Vec::with_capacity(HEADER + package.len());
    record.extend_from_slice(tag);
    record.extend(uid.to_le_bytes());
    record.extend(sdk.to_le_bytes());
    record.extend(ce.to_le_bytes());
    record.extend(de.to_le_bytes());
    record.extend_from_slice(package.as_bytes());
    record
}

impl Service for Installed<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        // No Binder transaction can produce the private opening receipt.
        Parcel::new(answer(&mut None, &self.data, call), Vec::new())
    }

    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        let Some(stream) = &mut self.pending else {
            return Ok(None);
        };
        let mut request = [0];
        loop {
            match stream.read(&mut request) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    return Ok(self
                        .pending
                        .as_ref()
                        .map(|s| HostEvent::Readable(s.as_fd())));
                }
                Ok(1) if request[0] == b'O' => break,
                Ok(_) => return Err(io::ErrorKind::PermissionDenied.into()),
                Err(error) => return Err(error),
            }
        }
        let mut stream = self.pending.take().ok_or(io::ErrorKind::NotConnected)?;
        let (ce, de) = self.data.installed_inodes(self.app)?;
        let record = receipt(
            b"OPN1",
            FixturePrincipal::VisualProbe(self.app).uid(),
            i32::from(self.app.target_sdk()),
            ce,
            de,
            self.app.package(),
        );
        stream.write_all(&record)?;
        Ok(None)
    }
}

/// Register with the original Service Manager and answer until the session
/// ends. `storage` becomes the session's `/data`; `seapp_contexts` is the file
/// of the same image as the session policy.
#[doc(hidden)]
pub fn serve(
    channel: UnixStream,
    storage: File,
    seapp_contexts: &str,
    reopen: bool,
    proof: Option<(String, UnixStream)>,
) -> io::Result<()> {
    serve_with_receipt(
        channel,
        storage,
        seapp_contexts,
        reopen,
        proof.map(|(package, stream)| (Receipt::Creation(package), stream)),
    )
}

#[doc(hidden)]
pub fn serve_with_receipt(
    channel: UnixStream,
    storage: File,
    seapp_contexts: &str,
    reopen: bool,
    mut proof: Option<(Receipt, UnixStream)>,
) -> io::Result<()> {
    let volume = if proof.is_some() {
        if !reopen {
            return Err(io::Error::other("receipt requires reopened volume"));
        }
        Some(storage.metadata()?)
    } else {
        None
    };
    if matches!(proof, Some((Receipt::Installed(_), _))) {
        verify_contexts(seapp_contexts.as_bytes())?;
    }
    let contexts = SeappContexts::parse(seapp_contexts)?;
    let data = if reopen {
        layout::reopen(storage)?
    } else {
        layout::prepare(storage)?
    };
    let prepared = layout::prepared_ce(&data)?;
    if prepared {
        println!("installd: internal CE layout verified for user 0");
    }
    let domain = Domain::remote(channel, FixturePrincipal::Installd)?;
    let service = HostService::register(domain, "installd", Stability::System)?;
    if let (Some(meta), Some((_, stream))) = (volume, proof.as_mut()) {
        if !prepared {
            return Err(io::Error::other("missing internal CE layout"));
        }
        stream.write_all(b"ICE1")?;
        stream.write_all(&meta.dev().to_le_bytes())?;
        stream.write_all(&meta.ino().to_le_bytes())?;
    }
    println!("installd: registered");
    let app_data = AppData {
        data,
        contexts,
        authorize: Box::new(|label, class, permissions| {
            service
                .domain()
                .require_initial_access(label, class, permissions)
        }),
    };
    let mut creation = match proof {
        Some((Receipt::Installed(app), stream)) => {
            // Stay on the existing Binder loop until the owner asks to open.
            stream.set_nonblocking(true)?;
            return service.run(&mut Installed {
                data: app_data,
                app,
                pending: Some(stream),
            });
        }
        Some((Receipt::Creation(package), stream)) => Some((package, stream)),
        None => None,
    };
    service.run(&mut |call: &Call<'_>| answer(&mut creation, &app_data, call))
}

fn transaction(method: &str) -> u32 {
    let index = METHODS.iter().position(|name| *name == method);
    index.expect("method of IInstalld") as u32 + 1
}

/// Observe the service as one participant of the session sees it: None when the
/// Service Manager hides it, or the status `invalidateMounts` answered.
#[doc(hidden)]
pub fn observe(channel: UnixStream, principal: FixturePrincipal) -> io::Result<Option<i32>> {
    let client = HostClient::new(Domain::remote(channel, principal)?);
    client
        .call_by_name("installd", DESCRIPTOR, transaction("invalidateMounts"))?
        .map(|reply| Reader::new(&reply).i32())
        .transpose()
}

fn answer(
    proof: &mut Option<(String, UnixStream)>,
    app_data: &AppData<'_>,
    call: &Call<'_>,
) -> Vec<u8> {
    let mut reply = Writer::default();
    match call.code {
        PING => {}
        INTERFACE => {
            reply.string(DESCRIPTOR);
        }
        code => {
            let method = (code as usize)
                .checked_sub(1)
                .and_then(|index| METHODS.get(index))
                .copied();
            match dispatch(proof, app_data, method, call) {
                Ok(value) => return value.bytes,
                Err(failure) => {
                    eprintln!("installd: {} failed: {failure:?}", method.unwrap_or("?"));
                    failure.write(&mut reply);
                }
            }
        }
    }
    reply.bytes
}

fn dispatch(
    proof: &mut Option<(String, UnixStream)>,
    app_data: &AppData<'_>,
    method: Option<&str>,
    call: &Call<'_>,
) -> Result<Writer, Failure> {
    let mut input = Reader::new(call.parcel);
    input
        .interface(DESCRIPTOR)
        .map_err(|_| Failure::exception(EX_SECURITY, "unexpected interface token"))?;
    let Some(method) = method else {
        return Err(Failure::exception(
            EX_UNSUPPORTED_OPERATION,
            format!("unknown transaction {}", call.code),
        ));
    };
    // Upstream leaves a few methods open to any caller that finds the service.
    if !matches!(call.uid, AID_SYSTEM | AID_ROOT) {
        return Err(Failure::exception(
            EX_SECURITY,
            format!("UID {} is not expected UID {AID_SYSTEM}", call.uid),
        ));
    }
    let malformed = |_| Failure::exception(EX_BAD_PARCELABLE, format!("malformed {method}"));
    // Build the complete success parcel in one writer. Any failure drops
    // this buffer before answer writes its exception in a fresh parcel.
    let mut output = Writer::default();
    output.i32(0);
    match method {
        // The session mounts no external storage and has no project quotas, so
        // there is nothing to read again and nothing to enable.
        "invalidateMounts" | "setFirstBoot" => {}
        // InstalldNativeService.cpp:2017. Only DE would call
        // ensure_config_user_dirs. Revalidate the CE layout under this owner.
        "createUserData" => {
            if input.nullable_string().map_err(malformed)?.is_some()
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 2
                || !input.is_empty()
                || !call.objects.is_empty()
                || !matches!(layout::prepared_ce(&app_data.data), Ok(true))
            {
                return Err(Failure::exception(
                    EX_BAD_PARCELABLE,
                    "unsupported user storage",
                ));
            }
            eprintln!("installd: createUserData internal CE user 0");
        }
        "destroyCeSnapshotsNotSpecified" => {
            // r1 InstalldNativeService.cpp:1824. Only an empty rollback
            // directory and empty retain list are admitted. Never delete.
            if input.nullable_string().map_err(malformed)?.is_some()
                || input.i32().map_err(malformed)? != 0
                || input.i32().map_err(malformed)? != 0
                || !input.is_empty()
                || !call.objects.is_empty()
                || !matches!(layout::prepared_ce(&app_data.data), Ok(true))
                || !app_data
                    .data
                    .walk("misc_ce/0/rollback")
                    .and_then(|dir| dir.entries())
                    .is_ok_and(|entries| entries.is_empty())
            {
                return Err(Failure::service(
                    ENOSYS,
                    "unsupported CE snapshot inventory",
                ));
            }
            eprintln!("installd: empty CE snapshot inventory");
        }
        "rmPackageDir" => {
            let name = input.string().map_err(malformed)?;
            let path = input.string().map_err(malformed)?;
            if !input.is_empty() || !call.objects.is_empty() {
                return Err(Failure::exception(
                    EX_BAD_PARCELABLE,
                    "unexpected package arguments",
                ));
            }
            app_data.remove_stage(&name, &path)?;
        }
        "cleanupInvalidPackageDirs" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let user = input.i32().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.cleanup_invalid_package_dirs(&uuid, user, flags)?;
        }
        "fixupAppData" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.fixup_app_data(&uuid, flags)?;
        }
        "migrateAppData" => {
            let uuid = input.nullable_string().map_err(malformed)?;
            let package = input.string().map_err(malformed)?;
            let user = input.i32().map_err(malformed)?;
            let flags = input.i32().map_err(malformed)?;
            app_data.migrate_app_data(&uuid, &package, user, flags)?;
        }
        "createAppData" => {
            let args = input.parcelable(create_args).map_err(malformed)?;
            app_data::check_user(args.user)?;
            write_created(&mut output, create(proof, app_data, &args));
        }
        "createAppDataBatched" => {
            let batch = input
                .list(|item| item.parcelable(create_args))
                .map_err(malformed)?;
            for args in &batch {
                app_data::check_user(args.user)?;
            }
            output.i32(batch.len() as i32);
            for args in &batch {
                write_created(&mut output, create(proof, app_data, args));
            }
        }
        _ => {
            return Err(Failure::service(ENOSYS, format!("{method} is not ported")));
        }
    }
    Ok(output)
}

fn create(
    proof: &mut Option<(String, UnixStream)>,
    app_data: &AppData<'_>,
    args: &CreateArgs,
) -> Created {
    let created = app_data.create_app_data(args);
    // This is a separate witness for the supervisor, never a Binder reply.
    // Consume even on failure. Closing without a complete record denies launch.
    if args.flags == 3
        && args.user == 0
        && args.uuid.is_none()
        && proof
            .as_ref()
            .is_some_and(|(package, _)| package == &args.package)
        && let Some((_, mut stream)) = proof.take()
        && created.status.is_ok()
        && created.ce_inode > 0
        && created.de_inode > 0
    {
        let record = receipt(
            b"APP1",
            args.app as u32,
            args.target_sdk,
            created.ce_inode as u64,
            created.de_inode as u64,
            &args.package,
        );
        if let Err(error) = stream.write_all(&record) {
            eprintln!("installd: launch receipt: {error}");
        }
    }
    eprintln!("installd: {args:?} -> {created:?}");
    created
}

fn create_args(fields: &mut Reader<'_>) -> io::Result<CreateArgs> {
    Ok(CreateArgs {
        uuid: fields.nullable_string()?,
        package: fields.string()?,
        user: fields.i32()?,
        flags: fields.i32()?,
        app: fields.i32()?,
        previous_app: fields.i32()?,
        seinfo: fields.string()?,
        target_sdk: fields.i32()?,
    })
}

fn write_created(output: &mut Writer, created: Created) {
    let (exception, message) = match &created.status {
        Ok(()) => (0, ""),
        Err(failure) => (failure.exception, failure.message.as_str()),
    };
    output.parcelable(|fields| {
        fields
            .i64(created.ce_inode)
            .i64(created.de_inode)
            .i32(exception)
            .string(message);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::tests::Sandbox;

    pub(super) fn app_data(sandbox: &Sandbox) -> AppData<'static> {
        AppData {
            data: layout::prepare(sandbox.open()).unwrap(),
            contexts: SeappContexts::parse(seapp::tests::REFERENCE).unwrap(),
            authorize: Box::new(|_, _, _| Ok(())),
        }
    }

    fn request(fill: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut parcel = Writer::default();
        parcel.interface(DESCRIPTOR);
        fill(&mut parcel);
        parcel.bytes
    }

    fn batch(packages: &[&str]) -> Vec<u8> {
        request(|parcel| {
            parcel.i32(packages.len() as i32);
            for package in packages {
                parcel.parcelable(|fields| {
                    fields.i32(-1).string(package).i32(0).i32(3);
                    fields.i32(10_189).i32(0);
                    fields.string("default:privapp:targetSdkVersion=35:complete");
                    fields.i32(35);
                });
            }
        })
    }

    #[test]
    fn transaction_codes_follow_the_interface() {
        // As services.jar of the pinned image declares them.
        assert_eq!(transaction("createUserData"), 1);
        assert_eq!(transaction("createAppDataBatched"), 5);
        assert_eq!(transaction("cleanupInvalidPackageDirs"), 49);
        assert_eq!(transaction("enableFsverity"), 52);
    }

    #[test]
    fn installed_receipt_waits_for_private_demand_and_closes_once() -> io::Result<()> {
        use crate::android::{package::app_info::default_se_info, visual_fixture::VisualFixture};
        verify_contexts(seapp::tests::REFERENCE.as_bytes())?;
        assert!(verify_contexts(b"").is_err());
        let app = VisualFixture::Counter.app();
        let sdk = i32::from(app.target_sdk());
        let uid = FixturePrincipal::VisualProbe(app).uid();
        for request in [None, Some(b'X'), Some(b'O')] {
            let sandbox = Sandbox::new();
            let (mut control, writer) = UnixStream::pair()?;
            control.set_read_timeout(Some(std::time::Duration::from_secs(1)))?;
            writer.set_nonblocking(true)?;
            let mut installed = Installed {
                data: app_data(&sandbox),
                app,
                pending: Some(writer),
            };
            // No roots yet. Arming the wait must not inspect or create them.
            assert!(matches!(
                installed.event_source()?,
                Some(HostEvent::Readable(_))
            ));
            let Some(request) = request else {
                drop(control);
                assert!(installed.event_source().is_err());
                continue;
            };
            control.write_all(&[request])?;
            if request != b'O' {
                assert!(
                    matches!(installed.event_source(),Err(e) if e.kind()==io::ErrorKind::PermissionDenied)
                );
                continue;
            }
            let created = installed.data.create_app_data(&CreateArgs {
                package: app.package().into(),
                app: uid as i32,
                flags: 3,
                target_sdk: sdk,
                seinfo: format!("{}:complete", default_se_info(sdk)),
                ..CreateArgs::default()
            });
            created.status.unwrap();
            assert!(installed.event_source()?.is_none());
            assert!(installed.event_source()?.is_none());
            let mut bytes = Vec::new();
            control.read_to_end(&mut bytes)?;
            assert_eq!(&bytes[..4], b"OPN1");
            assert_eq!(&bytes[4..8], &uid.to_le_bytes());
            assert_eq!(&bytes[8..12], &sdk.to_le_bytes());
            assert_eq!(&bytes[12..20], &created.ce_inode.to_le_bytes());
            assert_eq!(&bytes[20..28], &created.de_inode.to_le_bytes());
            assert_eq!(&bytes[28..], app.package().as_bytes());
        }
        Ok(())
    }

    #[test]
    fn individual_receipt_requires_complete_success_for_the_selected_package() {
        let sandbox = Sandbox::new();
        let data = app_data(&sandbox);
        for (package, flags, selected, success) in [
            ("com.example", 1, "com.example", false),
            ("com.example", 3, "com.other", false),
            ("../outside", 3, "../outside", false),
            ("com.example", 3, "com.example", true),
        ] {
            let (writer, mut reader) = UnixStream::pair().unwrap();
            let mut proof = Some((selected.to_owned(), writer));
            let parcel = request(|parcel| {
                parcel.parcelable(|fields| {
                    fields.i32(-1).string(package).i32(0).i32(flags);
                    fields.i32(10_189).i32(0);
                    fields.string("default:privapp:targetSdkVersion=35:complete");
                    fields.i32(35);
                });
            });
            let reply = answer(
                &mut proof,
                &data,
                &Call {
                    node: 1,
                    pid: 1,
                    security_context: &[],
                    code: transaction("createAppData"),
                    uid: AID_SYSTEM,
                    parcel: &parcel,
                    objects: &[],
                },
            );
            assert_eq!(Reader::new(&reply).i32().unwrap(), 0);
            assert_eq!(proof.is_none(), flags == 3 && package == selected);
            drop(proof);
            let mut bytes = Vec::new();
            io::Read::read_to_end(&mut reader, &mut bytes).unwrap();
            assert_eq!(bytes.starts_with(b"APP1"), success);
        }
    }

    #[test]
    fn a_batch_reports_each_package_on_its_own() {
        let sandbox = Sandbox::new();
        let app_data = app_data(&sandbox);
        let parcel = batch(&["com.example", "../outside"]);
        let (writer, mut reader) = UnixStream::pair().unwrap();
        let mut receipt = Some(("com.example".to_owned(), writer));
        let reply = answer(
            &mut receipt,
            &app_data,
            &Call {
                node: 1,
                pid: 1,
                security_context: &[],
                code: transaction("createAppDataBatched"),
                uid: AID_SYSTEM,
                parcel: &parcel,
                objects: &[],
            },
        );
        let mut reply = Reader::new(&reply);
        assert_eq!(reply.i32().unwrap(), 0);
        let results = reply
            .list(|r| r.parcelable(|f| Ok((f.i64()?, f.i64()?, f.i32()?, f.string()?))))
            .unwrap();
        let [first, second] = results.as_slice() else {
            panic!("{results:?}");
        };
        assert!(first.0 > 0 && first.1 > 0 && first.0 != first.1);
        assert!(receipt.is_none());
        let mut bytes = Vec::new();
        io::Read::read_to_end(&mut reader, &mut bytes).unwrap();
        assert_eq!(&bytes[..4], b"APP1");
        assert_eq!(&bytes[4..8], &10189_i32.to_le_bytes());
        assert_eq!(&bytes[8..12], &35_i32.to_le_bytes());
        assert_eq!(&bytes[12..20], &first.0.to_le_bytes());
        assert_eq!(&bytes[20..28], &first.1.to_le_bytes());
        assert_eq!(&bytes[28..], b"com.example");
        assert_eq!((first.2, first.3.as_str()), (0, ""));
        assert_eq!(
            (second.0, second.1, second.2),
            (-1, -1, EX_ILLEGAL_ARGUMENT)
        );
    }

    #[test]
    fn rollback_inventory_never_deletes_an_existing_snapshot() {
        let sandbox = Sandbox::new();
        let app = app_data(&sandbox);
        let status = |count| {
            let parcel = request(|w| {
                w.i32(-1).i32(0).i32(count);
            });
            let bytes = answer(
                &mut None,
                &app,
                &Call {
                    node: 1,
                    pid: 7,
                    security_context: &[],
                    code: transaction("destroyCeSnapshotsNotSpecified"),
                    uid: AID_SYSTEM,
                    parcel: &parcel,
                    objects: &[],
                },
            );
            Reader::new(&bytes).i32().unwrap()
        };
        assert_eq!(status(0), 0);
        assert_ne!(status(1), 0);
        let dir = app.data.walk("misc_ce/0/rollback").unwrap();
        let snapshot = dir.create("42", &dir.identity().unwrap()).unwrap();
        assert_ne!(status(0), 0);
        assert_eq!(
            dir.open("42").unwrap().inode().unwrap(),
            snapshot.inode().unwrap()
        );
    }

    #[test]
    fn create_user_data_requires_prepared_internal_ce() {
        let sandbox = Sandbox::new();
        let app = app_data(&sandbox);
        let status = |user, serial, flags, uid| {
            let parcel = request(|w| {
                w.i32(-1).i32(user).i32(serial).i32(flags);
            });
            let bytes = answer(
                &mut None,
                &app,
                &Call {
                    node: 1,
                    pid: 7,
                    security_context: &[],
                    code: transaction("createUserData"),
                    uid,
                    parcel: &parcel,
                    objects: &[],
                },
            );
            Reader::new(&bytes).i32().unwrap()
        };
        assert_eq!(status(0, 0, 2, AID_SYSTEM), 0);
        assert_eq!(status(0, 0, 2, 2000), EX_SECURITY);
        for (user, serial, flags) in [(1, 0, 2), (0, 1, 2), (0, 0, 3)] {
            assert_ne!(status(user, serial, flags, AID_SYSTEM), 0);
        }
        let dir = app.data.walk("system_ce/0/backup").unwrap();
        let mut id = dir.identity().unwrap();
        id.uid = 2000;
        dir.set_identity(&id).unwrap();
        assert_ne!(status(0, 0, 2, AID_SYSTEM), 0);
        assert_eq!(dir.identity().unwrap(), id);
    }

    #[test]
    fn calls_are_refused_before_touching_storage() {
        let sandbox = Sandbox::new();
        let app_data = app_data(&sandbox);
        let parcel = batch(&["com.example"]);
        let mut wrong_interface = Writer::default();
        wrong_interface.interface("android.os.IServiceManager");
        let truncated = &parcel[..parcel.len() - 8];
        let dexopt = transaction("dexopt");
        let create_batched = transaction("createAppDataBatched");
        let empty = request(|_| {});
        let huge = request(|parcel| {
            parcel.i32(i32::MAX);
        });
        for (code, uid, parcel, exception) in [
            (create_batched, 10_189, parcel.as_slice(), EX_SECURITY),
            (create_batched, 2000, &parcel, EX_SECURITY),
            (transaction("rmPackageDir"), 2000, &parcel, EX_SECURITY),
            (
                transaction("rmPackageDir"),
                AID_SYSTEM,
                &empty,
                EX_BAD_PARCELABLE,
            ),
            (
                create_batched,
                AID_SYSTEM,
                &wrong_interface.bytes,
                EX_SECURITY,
            ),
            (create_batched, AID_SYSTEM, &[], EX_SECURITY),
            (create_batched, AID_SYSTEM, truncated, EX_BAD_PARCELABLE),
            (create_batched, AID_SYSTEM, &huge, EX_BAD_PARCELABLE),
            (dexopt, AID_SYSTEM, &empty, EX_SERVICE_SPECIFIC),
            (0, AID_SYSTEM, &empty, EX_UNSUPPORTED_OPERATION),
            (53, AID_SYSTEM, &empty, EX_UNSUPPORTED_OPERATION),
        ] {
            let reply = answer(
                &mut None,
                &app_data,
                &Call {
                    node: 1,
                    pid: 1,
                    security_context: &[],
                    code,
                    uid,
                    parcel,
                    objects: &[],
                },
            );
            let mut reply = Reader::new(&reply);
            assert_eq!(reply.i32().unwrap(), exception, "{code} {uid}");
            reply.string().unwrap();
            assert_eq!(reply.i32().unwrap(), 0);
            if exception == EX_SERVICE_SPECIFIC {
                assert_eq!(reply.i32().unwrap(), ENOSYS);
            }
            assert!(reply.i32().is_err(), "nothing follows a failure");
        }
        assert!(
            app_data
                .data
                .walk("data")
                .unwrap()
                .entries()
                .unwrap()
                .is_empty()
        );
    }
}
