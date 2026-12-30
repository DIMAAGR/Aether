//! The `installd` of the session: the privileged file operations PackageManager
//! asks for, ported from Android 15 r1 (`frameworks/native/cmds/installd`).
//!
//! Copyright (C) The Android Open Source Project, Apache License 2.0.

use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_SECURITY, EX_SERVICE_SPECIFIC,
    EX_UNSUPPORTED_OPERATION,
};

mod app_data;
mod contexts;
mod endpoint;
mod protocol;

pub(crate) use contexts::verify_contexts;
#[cfg(feature = "keystore")]
pub(crate) use contexts::{prepare_empty, session_contexts};
pub use endpoint::{observe, serve, serve_with_receipt};
#[cfg(feature = "keystore")]
use protocol::create_args;
use protocol::{answer, transaction};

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

/// AppDataHelper.prepareAppData and Installer.buildCreateAppDataArgs for
/// fresh, internal user-0 packages without SDK library dependencies.
#[cfg(feature = "keystore")]
pub(crate) struct DataRequest(CreateArgs);

#[cfg(feature = "keystore")]
impl DataRequest {
    const STORAGE: i32 = app_data::STORAGE_CE | app_data::STORAGE_DE;

    fn valid_identity(uid: u32, target_sdk: i32) -> bool {
        target_sdk > 0 && (matches!(uid, AID_SYSTEM | SHELL_UID) || APPLICATION_UIDS.contains(&uid))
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

#[cfg(feature = "keystore")]
use crate::core::constants::android::identity::{APPLICATION_UIDS, SHELL_UID};
use crate::core::constants::android::identity::{ROOT_UID as AID_ROOT, SYSTEM_UID as AID_SYSTEM};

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
    use crate::core::constants::android::storage::INSTALL_RECEIPT_HEADER_BYTES;
    let mut record = Vec::with_capacity(INSTALL_RECEIPT_HEADER_BYTES + package.len());
    record.extend_from_slice(tag);
    record.extend(uid.to_le_bytes());
    record.extend(sdk.to_le_bytes());
    record.extend(ce.to_le_bytes());
    record.extend(de.to_le_bytes());
    record.extend_from_slice(package.as_bytes());
    record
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
            let _ = writeln!(io::stderr(), "installd: launch receipt: {error}");
        }
    }
    let _ = writeln!(io::stderr(), "installd: {args:?} -> {created:?}");
    created
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::tests::Sandbox;

    #[cfg(feature = "keystore")]
    #[test]
    fn data_request_checks_uid_boundaries_and_target_sdk() {
        for uid in [1000, 2000, 10_000, 19_999] {
            assert!(DataRequest::valid_identity(uid, 35), "uid {uid}");
            assert!(!DataRequest::valid_identity(uid, 0));
            assert!(!DataRequest::valid_identity(uid, -1));
        }
        for uid in [0, 999, 1001, 1999, 2001, 9999, 20_000, u32::MAX] {
            assert!(!DataRequest::valid_identity(uid, 35), "uid {uid}");
        }
    }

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
