//! Data directories of each app. Ported from `InstalldNativeService.cpp`,
//! `utils.cpp` and `fs.cpp` of Android 15 r1.

use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;

mod creation;
mod migration;
mod paths;

use super::{EINVAL, ENOENT, ENOSYS, EPERM, Failure, seapp::SeappContexts, storage::Directory};
use crate::android::{
    admission::AdmittedApp, binder::FixturePrincipal, package::app_info::default_se_info,
};
use crate::subsystems::android::inode::{Identity, is_deleted_name};
use paths::{
    cache_gid, ce_path, check_package, check_volume, de_path, home_mode, open_optional,
    sandbox_paths, shared_gid, subdirectories, uid,
};
pub(super) use paths::{check_user, valid_package};
use std::{ffi::CStr, io};

pub(super) const STORAGE_DE: i32 = 1;
pub(super) const STORAGE_CE: i32 = 2;
const STORAGE_SDK: i32 = 8;
const FORCE: i32 = 1 << 13;

use crate::core::constants::android::identity::LAST_APPLICATION_UID as LAST_APP;
use crate::core::constants::android::identity::PER_USER_RANGE as USER_RANGE;
use crate::core::constants::android::identity::SYSTEM_UID as AID_SYSTEM;
const FIRST_CACHE_GID: u32 = 20_000;
const FIRST_SHARED_GID: u32 = 50_000;

const CACHE_MODE: u32 = 0o2771;
const MIN_RESTRICTED_HOME_SDK: i32 = 24;

const INODE_CACHE: &CStr = c"user.inode_cache";
const INODE_CODE_CACHE: &CStr = c"user.inode_code_cache";
const DEFAULT_STORAGE: &CStr = c"user.default";

/// `file_contexts` entry for `/data/misc/profiles/cur/<user>/<package>`.
use crate::core::constants::android::storage::PROFILE_DATA as PROFILE_LABEL;

// SELinux directory class, by permission number minus one.
const DIRECTORY: u16 = 8;
const GETATTR_SEARCH: u32 = (1 << 4) | (1 << 28);
const CREATE: u32 = (1 << 3) | (1 << 4) | (1 << 5); // create, getattr, setattr
const ADD_NAME: u32 = (1 << 2) | (1 << 25) | (1 << 28); // write, add_name, search
const REMOVE_NAME: u32 = (1 << 2) | (1 << 26) | (1 << 28); // write, remove_name, search
const RMDIR: u32 = 1 << 29;
const MOVE: u32 = (1 << 13) | (1 << 27); // rename, reparent
const RELABEL_FROM: u32 = (1 << 4) | (1 << 7);
const RELABEL_TO: u32 = 1 << 8;
const SETATTR: u32 = (1 << 4) | (1 << 5);

#[derive(Debug, Default, PartialEq)]
pub(super) struct CreateArgs {
    pub(super) uuid: Option<String>,
    pub(super) package: String,
    pub(super) user: i32,
    pub(super) flags: i32,
    pub(super) app: i32,
    pub(super) previous_app: i32,
    pub(super) seinfo: String,
    pub(super) target_sdk: i32,
}

/// Each inode stays -1 until its storage is ready, even if a later step fails.
#[derive(Debug, PartialEq)]
pub(super) struct Created {
    pub(super) ce_inode: i64,
    pub(super) de_inode: i64,
    pub(super) status: Result<(), Failure>,
}

pub(super) struct AppData<'a> {
    pub(super) data: Directory,
    pub(super) contexts: SeappContexts,
    /// Asks the session policy what the `installd` domain may do:
    /// target context, class, permissions.
    #[allow(clippy::type_complexity)]
    pub(super) authorize: Box<dyn Fn(&str, u16, u32) -> io::Result<()> + 'a>,
}

impl AppData<'_> {
    fn require(&self, label: &str, permissions: u32) -> io::Result<()> {
        (self.authorize)(label, DIRECTORY, permissions)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{EX_ILLEGAL_ARGUMENT, EX_SERVICE_SPECIFIC, layout, seapp, storage::tests::Sandbox},
        *,
    };
    use std::{
        cell::{Cell, RefCell},
        fs,
        rc::Rc,
    };

    const CONTROLLER: &str = "com.google.android.permissioncontroller";
    const PRIVILEGED: &str = "default:privapp:targetSdkVersion=35:partition=system:complete";

    fn app_data(sandbox: &Sandbox) -> AppData<'static> {
        AppData {
            data: layout::prepare(sandbox.open()).unwrap(),
            contexts: SeappContexts::parse(seapp::tests::REFERENCE).unwrap(),
            authorize: Box::new(|_, _, _| Ok(())),
        }
    }

    mod reconstrucao {
        use super::*;

        #[test]
        fn migration_rechecks_names_before_discarding_data() -> io::Result<()> {
            for (parent, home) in [
                ("data", false),
                ("user_de/0", false),
                ("data", true),
                ("user_de/0", true),
            ] {
                let sandbox = Sandbox::new();
                let mut service = app_data(&sandbox);
                service.create_app_data(&args()).status.unwrap();
                let root = sandbox.0.join("data");
                let ce = root.join("data").join(CONTROLLER);
                let de = root.join("user_de/0").join(CONTROLLER);
                fs::write(ce.join("source"), b"CE")?;
                fs::write(de.join("target"), b"DE")?;
                let path = if home {
                    format!("{parent}/{CONTROLLER}")
                } else {
                    parent.into()
                };
                let held = root.join("held");
                let original = root.join(&path);
                let identity = service.data.walk(&path)?.identity()?;
                service.authorize = Box::new(move |_, _, bits| {
                    if bits == RMDIR {
                        fs::rename(&original, &held)?;
                        use std::os::unix::fs::DirBuilderExt;
                        fs::DirBuilder::new().mode(0o700).create(&original)?;
                        let replacement = Directory::private(fs::File::open(&original)?)?;
                        replacement.set_identity(&identity)?;
                    }
                    Ok(())
                });
                let result = service.migrate_app_data(&None, CONTROLLER, 0, STORAGE_DE);
                assert!(root.join("held").exists(), "{path}");
                assert!(result.is_err(), "{path}");
                assert!(root.join(&path).is_dir());
                let saved = |home: &std::path::Path| {
                    let original = root.join(&path);
                    match home.strip_prefix(original) {
                        Ok(suffix) => root.join("held").join(suffix),
                        Err(_) => home.to_owned(),
                    }
                };
                assert_eq!(fs::read(saved(&ce).join("source"))?, b"CE");
                assert_eq!(fs::read(saved(&de).join("target"))?, b"DE");
            }
            Ok(())
        }

        #[test]
        fn migration_rechecks_all_identities_across_policy_calls() -> io::Result<()> {
            for (path, home, permission) in [
                ("data", true, SETATTR),
                ("data", true, RMDIR),
                ("data", false, RMDIR),
                ("user_de/0", false, ADD_NAME),
                ("user_de/0", true, MOVE),
            ] {
                let sandbox = Sandbox::new();
                let mut service = app_data(&sandbox);
                service.create_app_data(&args()).status.unwrap();
                let parent = service.data.walk(path)?;
                let writer = if home {
                    parent.open(CONTROLLER)?
                } else {
                    parent
                };
                let ce = service.data.walk("data")?.open(CONTROLLER)?;
                let de = service.data.walk("user_de/0")?.open(CONTROLLER)?;
                let changed = Rc::new(Cell::new(false));
                let ran = Rc::clone(&changed);
                service.authorize = Box::new(move |_, _, bits| {
                    if bits == permission {
                        let mut identity = writer.identity()?;
                        identity.uid += 1;
                        writer.set_identity(&identity)?;
                        ran.set(true);
                    }
                    Ok(())
                });
                let result = service.migrate_app_data(&None, CONTROLLER, 0, STORAGE_DE);
                assert!(changed.get());
                assert!(result.is_err(), "{path} {home} {permission}");
                assert_eq!(
                    service.data.walk("data")?.open(CONTROLLER)?.inode()?,
                    ce.inode()?
                );
                assert_eq!(
                    service.data.walk("user_de/0")?.open(CONTROLLER)?.inode()?,
                    de.inode()?
                );
                if permission == SETATTR {
                    assert!(!ce.has_mark(DEFAULT_STORAGE)?);
                }
            }
            Ok(())
        }

        #[test]
        fn migration_does_not_mark_ce_if_de_becomes_default_during_setattr() -> io::Result<()> {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            service.create_app_data(&args()).status.unwrap();
            let de = service.data.walk("user_de/0")?.open(CONTROLLER)?;
            service.authorize = Box::new(move |_, _, bits| {
                if bits == SETATTR {
                    de.mark(DEFAULT_STORAGE)?;
                }
                Ok(())
            });
            assert!(
                service
                    .migrate_app_data(&None, CONTROLLER, 0, STORAGE_CE)
                    .is_err()
            );
            assert!(
                !service
                    .data
                    .walk("data")?
                    .open(CONTROLLER)?
                    .has_mark(DEFAULT_STORAGE)?
            );
            assert!(
                service
                    .data
                    .walk("user_de/0")?
                    .open(CONTROLLER)?
                    .has_mark(DEFAULT_STORAGE)?
            );
            Ok(())
        }

        #[test]
        fn migration_rejects_a_new_default_and_honors_both_directions() -> io::Result<()> {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            service.create_app_data(&args()).status.unwrap();
            let de = service.data.walk("user_de/0")?.open(CONTROLLER)?;
            let inode = de.inode()?;
            service.authorize = Box::new(move |_, _, bits| {
                if bits == RMDIR {
                    de.mark(DEFAULT_STORAGE)?;
                }
                Ok(())
            });
            assert!(
                service
                    .migrate_app_data(&None, CONTROLLER, 0, STORAGE_DE)
                    .is_err()
            );
            assert_eq!(
                service.data.walk("user_de/0")?.open(CONTROLLER)?.inode()?,
                inode
            );

            let sandbox = Sandbox::new();
            let service = app_data(&sandbox);
            let original = service.create_app_data(&args());
            original.status.unwrap();
            for (flag, path) in [(STORAGE_DE, "user_de/0"), (STORAGE_CE, "data")] {
                for _ in 0..2 {
                    service
                        .migrate_app_data(&None, CONTROLLER, 0, flag)
                        .unwrap();
                    let moved = service.data.walk(path)?.open(CONTROLLER)?;
                    assert!(moved.has_mark(DEFAULT_STORAGE)?);
                    assert_eq!(moved.inode()? as i64, original.ce_inode);
                }
                service.create_app_data(&args()).status.unwrap();
            }
            Ok(())
        }

        #[test]
        fn deletion_rechecks_both_labels_after_authorization() -> io::Result<()> {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            let parent = service.data.walk("data")?;
            let name = "dev.fixture";
            let held = parent.create(name, &parent.identity()?)?;
            for change_parent in [true, false] {
                let home = service.data.walk("data")?;
                let writer = if change_parent {
                    home
                } else {
                    home.open(name)?
                };
                let original = writer.identity()?;
                service.authorize = Box::new(move |_, _, bits| {
                    if bits == RMDIR {
                        let mut identity = writer.identity()?;
                        identity.label = "u:object_r:changed:s0".into();
                        writer.set_identity(&identity)?;
                    }
                    Ok(())
                });
                assert!(service.delete(&parent, name, &held).is_err());
                assert_eq!(parent.open(name)?.inode()?, held.inode()?);
                (if change_parent { &parent } else { &held }).set_identity(&original)?;
            }
            Ok(())
        }

        #[test]
        fn deletion_cannot_follow_a_replacement_after_authorization() -> io::Result<()> {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            let parent = service.data.walk("data")?;
            let name = "dev.fixture";
            let held = parent.create(name, &parent.identity()?)?;
            let base = sandbox.0.join("data/data");
            let original = base.join(name);
            fs::write(original.join("old"), b"original")?;
            let root = base.clone();
            service.authorize = Box::new(move |_, _, bits| {
                if bits == RMDIR {
                    let home = root.join(name);
                    fs::rename(&home, root.join("held"))?;
                    fs::create_dir(&home)?;
                    fs::write(home.join("new"), b"replacement")?;
                }
                Ok(())
            });
            let result = service.delete(&parent, name, &held);
            assert_eq!(fs::read(base.join("held/old"))?, b"original");
            assert!(result.is_err(), "removed a different directory");
            assert_eq!(fs::read(original.join("new"))?, b"replacement");
            service.authorize = Box::new(|_, _, _| Ok(()));
            service.delete(&parent, "held", &held)?;
            assert!(!base.join("held").try_exists()?);
            assert_eq!(fs::read(original.join("new"))?, b"replacement");
            Ok(())
        }
    }

    #[test]
    fn only_the_named_system_stage_and_its_single_private_apk_are_removed() {
        use std::{fs, os::unix::fs::symlink};
        let sandbox = Sandbox::new();
        let other = Sandbox::new();
        let mut data = app_data(&sandbox);
        let name = "vmdl42.tmp";
        let path = "/data/app/vmdl42.tmp";
        let mut identity = Identity {
            uid: AID_SYSTEM,
            gid: AID_SYSTEM,
            mode: 0o775,
            label: "u:object_r:apk_tmp_file:s0".into(),
        };
        for env in [&data, &app_data(&other)] {
            env.data
                .walk("app")
                .unwrap()
                .create(name, &identity)
                .unwrap();
        }
        for invalid in [
            "vmdl0.tmp",
            "vmdl042.tmp",
            "../vmdl42.tmp",
            "vmdl2147483648.tmp",
            "real.apk",
        ] {
            assert!(
                data.remove_stage(invalid, &format!("/data/app/{invalid}"))
                    .is_err()
            );
        }
        assert!(
            data.remove_stage(name, "/data/app/../app/vmdl42.tmp")
                .is_err()
        );
        let stage = sandbox.0.join("data/app/vmdl42.tmp");
        let apk = stage.join("base.apk");
        symlink(sandbox.0.join("outside/secret"), &apk).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(&apk).unwrap();
        let file = fs::File::create(&apk).unwrap();
        identity.uid = 2000;
        identity.record(&file).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        identity.uid = AID_SYSTEM;
        identity.record(&file).unwrap();
        let extra = stage.join("unknown");
        fs::write(&extra, b"keep").unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(&extra).unwrap();
        fs::hard_link(&apk, &extra).unwrap();
        fs::rename(&extra, sandbox.0.join("alias")).unwrap();
        assert!(data.remove_stage(name, path).is_err());
        fs::remove_file(sandbox.0.join("alias")).unwrap();
        data.authorize = Box::new(|_, class, _| {
            if class == 6 {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                Ok(())
            }
        });
        assert!(data.remove_stage(name, path).is_err());
        assert!(apk.exists());
        let mut reopened = data;
        reopened.data = layout::reopen(sandbox.open()).unwrap();
        reopened.authorize = Box::new(|_, _, _| Ok(()));
        reopened.remove_stage(name, path).unwrap();
        assert!(!stage.exists());
        reopened.remove_stage(name, path).unwrap();
        symlink(sandbox.0.join("missing"), &stage).unwrap();
        assert!(reopened.remove_stage(name, path).is_err());
        fs::remove_file(&stage).unwrap();
        reopened.authorize = Box::new(|_, _, _| Err(io::ErrorKind::PermissionDenied.into()));
        assert!(reopened.remove_stage(name, path).is_err());
        reopened.authorize = Box::new(|_, _, _| Ok(()));
        assert!(other.0.join("data/app/vmdl42.tmp").exists());
        reopened.data = layout::reopen(other.open()).unwrap();
        reopened.remove_stage(name, path).unwrap();
    }

    #[test]
    fn installed_open_checks_both_existing_roots_without_repair() -> io::Result<()> {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let uid = FixturePrincipal::VisualProbe(app).uid();
        let sdk = i32::from(app.target_sdk());
        assert_eq!(
            service.installed_inodes(app).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        let args = CreateArgs {
            package: app.package().into(),
            app: uid as i32,
            target_sdk: sdk,
            flags: STORAGE_DE | STORAGE_CE,
            seinfo: format!("{}:complete", default_se_info(sdk)),
            ..CreateArgs::default()
        };
        let created = service.create_app_data(&args);
        created.status.unwrap();
        let expected = (created.ce_inode as u64, created.de_inode as u64);
        assert_eq!(service.installed_inodes(app)?, expected);
        for path in [ce_path(0), de_path(0)] {
            let dir = service.data.walk(&path)?.open(app.package())?;
            let original = dir.identity()?;
            for change in [
                (|v: &mut Identity| v.uid += 1) as fn(&mut Identity),
                |v| v.gid += 1,
                |v| v.mode ^= 1,
                |v| v.label.push_str(":c1"),
            ] {
                let mut invalid = original.clone();
                change(&mut invalid);
                dir.set_identity(&invalid)?;
                assert_eq!(
                    service.installed_inodes(app).unwrap_err().kind(),
                    io::ErrorKind::PermissionDenied
                );
                assert_eq!(dir.identity()?, invalid);
                dir.set_identity(&original)?;
            }
        }
        for path in sandbox_paths(0, args.flags) {
            let parent = service.data.walk(&path)?;
            let dir = parent.create(app.package(), &parent.identity()?)?;
            assert_eq!(service.installed_inodes(app)?, expected);
            assert_eq!(parent.open(app.package())?.inode()?, dir.inode()?);
        }
        service.authorize = Box::new(|_, class, access| {
            assert_eq!((class, access), (DIRECTORY, GETATTR_SEARCH));
            Err(io::ErrorKind::PermissionDenied.into())
        });
        assert_eq!(
            service.installed_inodes(app).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        Ok(())
    }

    fn args() -> CreateArgs {
        CreateArgs {
            package: CONTROLLER.into(),
            flags: STORAGE_CE | STORAGE_DE,
            app: 10_189,
            seinfo: PRIVILEGED.into(),
            target_sdk: 35,
            ..CreateArgs::default()
        }
    }

    fn describe(app_data: &AppData, path: &str) -> String {
        let Identity {
            uid,
            gid,
            mode,
            label,
        } = app_data.data.walk(path).unwrap().identity().unwrap();
        format!("{uid}:{gid} {mode:04o} {label}")
    }

    #[test]
    fn directories_match_the_reference_android() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let created = service.create_app_data(&args());
        assert_eq!(created.status, Ok(()));
        // Observed with ls -ldZn on the pinned reference image.
        let label = "u:object_r:privapp_data_file:s0:c189,c256,c512,c768";
        for root in ["data", "user_de/0"] {
            let path = format!("{root}/{CONTROLLER}");
            assert_eq!(
                describe(&service, &path),
                format!("10189:10189 0700 {label}")
            );
            for cache in ["cache", "code_cache"] {
                assert_eq!(
                    describe(&service, &format!("{path}/{cache}")),
                    format!("10189:20189 2771 {label}")
                );
            }
        }
        assert_eq!(
            describe(&service, &format!("misc/profiles/cur/0/{CONTROLLER}")),
            "10189:10189 0700 u:object_r:user_profile_data_file:s0"
        );
        assert_eq!(
            describe(&service, &format!("misc/profiles/ref/{CONTROLLER}")),
            "1000:50189 0770 u:object_r:user_profile_data_file:s0"
        );
        let inode = |path: &str| service.data.walk(path).unwrap().inode().unwrap() as i64;
        assert_eq!(created.ce_inode, inode(&format!("data/{CONTROLLER}")));
        assert_eq!(created.de_inode, inode(&format!("user_de/0/{CONTROLLER}")));
        // A second call keeps the same data.
        assert_eq!(service.create_app_data(&args()), created);
    }

    #[test]
    fn every_listed_reference_app_is_reproduced() {
        // From ls -ldZn on the pinned image: app, caches and reference profile.
        for (package, app, seinfo, owner, caches, reference, label) in [
            (
                "android",
                1000,
                "platform",
                "1000:1000",
                "1000:1000",
                "1000:1000",
                "system_app_data_file:s0",
            ),
            (
                "com.android.shell",
                2000,
                "platform",
                "2000:2000",
                "2000:2000",
                "1000:2000",
                "shell_data_file:s0",
            ),
            (
                "com.google.android.packageinstaller",
                10_102,
                "default",
                "10102:10102",
                "10102:20102",
                "1000:50102",
                "privapp_data_file:s0:c512,c768",
            ),
        ] {
            let sandbox = Sandbox::new();
            let service = app_data(&sandbox);
            let created = service.create_app_data(&CreateArgs {
                package: package.into(),
                app,
                seinfo: format!("{seinfo}:privapp:targetSdkVersion=35:complete"),
                ..args()
            });
            assert_eq!(created.status, Ok(()));
            let label = format!("u:object_r:{label}");
            let profile = "u:object_r:user_profile_data_file:s0";
            for root in ["data", "user_de/0"] {
                let path = format!("{root}/{package}");
                assert_eq!(describe(&service, &path), format!("{owner} 0700 {label}"));
                for cache in ["cache", "code_cache"] {
                    assert_eq!(
                        describe(&service, &format!("{path}/{cache}")),
                        format!("{caches} 2771 {label}")
                    );
                }
            }
            assert_eq!(
                describe(&service, &format!("misc/profiles/cur/0/{package}")),
                format!("{owner} 0700 {profile}")
            );
            assert_eq!(
                describe(&service, &format!("misc/profiles/ref/{package}")),
                format!("{reference} 0770 {profile}")
            );
        }
    }

    #[test]
    fn apps_for_old_releases_stay_searchable_by_others() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let old = CreateArgs {
            target_sdk: 23,
            ..args()
        };
        assert_eq!(service.create_app_data(&old).status, Ok(()));
        assert!(describe(&service, &format!("data/{CONTROLLER}")).contains(" 0751 "));
    }

    #[test]
    fn invalid_arguments_create_nothing() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let before = service.data.walk("data").unwrap().entries().unwrap();
        let cases = [
            (
                CreateArgs {
                    package: "../outside".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "..".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a..b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a.1b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a/b".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    package: "a.b-c/d".into(),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    uuid: Some("../x".into()),
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    uuid: Some("volume".into()),
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (CreateArgs { user: -1, ..args() }, EX_SERVICE_SPECIFIC),
            (
                CreateArgs {
                    user: 42_949,
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (CreateArgs { user: 10, ..args() }, EX_SERVICE_SPECIFIC),
            (CreateArgs { app: -1, ..args() }, EX_ILLEGAL_ARGUMENT),
            (
                CreateArgs {
                    app: 100_000,
                    ..args()
                },
                EX_ILLEGAL_ARGUMENT,
            ),
            (
                CreateArgs {
                    seinfo: "default:bad".into(),
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
            (
                CreateArgs {
                    previous_app: 10_001,
                    ..args()
                },
                EX_SERVICE_SPECIFIC,
            ),
        ];
        for (args, exception) in cases {
            let created = service.create_app_data(&args);
            assert_eq!((created.ce_inode, created.de_inode), (-1, -1), "{args:?}");
            assert_eq!(created.status.unwrap_err().exception, exception, "{args:?}");
        }
        assert_eq!(
            service.data.walk("data").unwrap().entries().unwrap(),
            before
        );
        for name in ["a", "a.b", "A.b_1", "com.example-_=1", "a.b-"] {
            assert!(valid_package(name), "{name}");
        }
    }

    #[test]
    fn data_of_another_app_is_not_taken_over() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let other = service.create_app_data(&CreateArgs {
            app: 10_190,
            ..args()
        });
        assert_eq!(other.status.unwrap_err().code, EPERM);
        assert!(describe(&service, &format!("data/{CONTROLLER}")).starts_with("10189:10189"));

        std::os::unix::fs::symlink("../../outside", sandbox.0.join("data/data/com.linked"))
            .unwrap();
        let linked = service.create_app_data(&CreateArgs {
            package: "com.linked".into(),
            ..args()
        });
        assert!(linked.status.is_err());
        assert_eq!(linked.ce_inode, -1);
    }

    #[test]
    fn the_session_policy_decides_every_change() {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        service.authorize = Box::new(|label, class, _| {
            assert_eq!(class, DIRECTORY);
            match label.contains("privapp_data_file") {
                true => Err(io::ErrorKind::PermissionDenied.into()),
                false => Ok(()),
            }
        });
        let created = service.create_app_data(&args());
        assert_eq!(created.ce_inode, -1);
        assert_eq!(created.status.unwrap_err().code, 13);
        // The label that was refused was not applied.
        assert!(!describe(&service, &format!("data/{CONTROLLER}")).contains("privapp"));

        // Every permission needed for a first installation is asked for once denied.
        for denied in 0.. {
            let sandbox = Sandbox::new();
            let mut service = app_data(&sandbox);
            let step = Rc::new(Cell::new(0));
            let seen = step.clone();
            service.authorize = Box::new(move |_, _, _| {
                seen.set(seen.get() + 1);
                match seen.get() - 1 == denied {
                    true => Err(io::ErrorKind::PermissionDenied.into()),
                    false => Ok(()),
                }
            });
            let status = service.create_app_data(&args()).status;
            if step.get() <= denied {
                assert_eq!(status, Ok(()));
                assert!(denied > 10);
                break;
            }
            assert!(status.is_err(), "step {denied} was not enforced");
        }
    }

    #[test]
    fn a_changed_label_reaches_the_contents() {
        let sandbox = Sandbox::new();
        let mut service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = asked.clone();
        service.authorize = Box::new(move |label, _, permissions| {
            log.borrow_mut().push((label.to_owned(), permissions));
            Ok(())
        });
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        assert!(
            asked.borrow().is_empty(),
            "an unchanged app needs no change"
        );

        let updated = CreateArgs {
            seinfo: "default:targetSdkVersion=34:complete".into(),
            ..args()
        };
        assert_eq!(service.create_app_data(&updated).status, Ok(()));
        for path in ["", "/cache", "/code_cache"] {
            assert!(
                describe(&service, &format!("data/{CONTROLLER}{path}"))
                    .ends_with("app_data_file:s0:c189,c256,c512,c768")
            );
        }
        assert!(asked.borrow().iter().any(|(_, p)| *p == RELABEL_TO));
    }

    #[test]
    fn sdk_sandbox_storage_follows_the_flag() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let with_sdk = CreateArgs {
            flags: STORAGE_CE | STORAGE_DE | STORAGE_SDK,
            ..args()
        };
        assert_eq!(service.create_app_data(&with_sdk).status, Ok(()));
        for storage in ["misc_ce", "misc_de"] {
            assert_eq!(
                describe(&service, &format!("{storage}/0/sdksandbox/{CONTROLLER}")),
                "1000:1000 0751 u:object_r:sdk_sandbox_system_data_file:s0:c512,c768"
            );
        }
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        for storage in ["misc_ce", "misc_de"] {
            let parent = service.data.walk(&format!("{storage}/0/sdksandbox"));
            assert!(parent.unwrap().entries().unwrap().is_empty());
        }
    }

    #[test]
    fn data_moves_once_to_the_default_storage() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        let created = service.create_app_data(&args());
        let migrate = |flags| service.migrate_app_data(&None, CONTROLLER, 0, flags);
        let inode = |root: &str| {
            let parent = service.data.walk(root).unwrap();
            open_optional(&parent, CONTROLLER)
                .unwrap()
                .map(|directory| directory.inode().unwrap() as i64)
        };
        // Data starts in CE storage.
        assert_eq!(migrate(STORAGE_CE), Ok(()));
        assert_eq!(inode("data"), Some(created.ce_inode));
        assert_eq!(inode("user_de/0"), Some(created.de_inode));
        assert_eq!(migrate(STORAGE_DE), Ok(()));
        assert_eq!(inode("data"), None);
        assert_eq!(inode("user_de/0"), Some(created.ce_inode));
        // PackageManager then creates the missing half again.
        assert_eq!(service.create_app_data(&args()).de_inode, created.ce_inode);
        assert_eq!(migrate(STORAGE_DE), Ok(()));
        assert_eq!(inode("user_de/0"), Some(created.ce_inode));

        for (package, user) in [("../outside", 0), ("com.absent", 0), (CONTROLLER, 10)] {
            let result = service.migrate_app_data(&None, package, user, STORAGE_DE);
            assert!(result.is_err(), "{package} {user}");
        }
    }

    #[test]
    fn cleanup_removes_only_names_no_package_can_have() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let identity = service.data.walk("data").unwrap().identity().unwrap();
        let outside = sandbox.0.join("outside");
        for root in ["data", "user_de/0"] {
            let parent = service.data.walk(root).unwrap();
            for name in ["1bad", "old==deleted==", "a b"] {
                parent.create(name, &identity).unwrap();
            }
            std::os::unix::fs::symlink(&outside, sandbox.0.join("data").join(root).join("2bad"))
                .unwrap();
        }
        let names = |root: &str| {
            let mut names: Vec<String> = service
                .data
                .walk(root)
                .unwrap()
                .entries()
                .unwrap()
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            names.sort();
            names
        };
        let cleanup = |flags| service.cleanup_invalid_package_dirs(&None, 0, flags);
        assert_eq!(cleanup(STORAGE_CE), Ok(()));
        assert_eq!(names("data"), ["2bad", CONTROLLER]);
        assert_eq!(names("user_de/0").len(), 5);
        assert_eq!(cleanup(STORAGE_DE), Ok(()));
        assert_eq!(names("user_de/0"), ["2bad", CONTROLLER]);
        // A user without storage has nothing to clean.
        assert_eq!(
            service.cleanup_invalid_package_dirs(&None, 10, STORAGE_CE),
            Ok(())
        );
        assert!(service.cleanup_invalid_package_dirs(&None, -1, 3).is_err());
    }

    #[test]
    fn fixup_moves_only_groups_of_the_app() {
        let sandbox = Sandbox::new();
        let service = app_data(&sandbox);
        assert_eq!(service.create_app_data(&args()).status, Ok(()));
        let set_gid = |path: &str, gid| {
            let directory = service.data.walk(path).unwrap();
            let mut identity = directory.identity().unwrap();
            (identity.gid, identity.mode) = (gid, 0o700);
            directory.set_identity(&identity).unwrap();
        };
        let cache = format!("data/{CONTROLLER}/cache");
        let code = format!("data/{CONTROLLER}/code_cache");
        set_gid(&cache, 10_189);
        set_gid(&code, 3003); // no group of the app
        assert_eq!(service.fixup_app_data(&None, 0), Ok(()));
        assert!(describe(&service, &cache).starts_with("10189:20189 2771"));
        assert!(describe(&service, &code).starts_with("10189:3003 0700"));
        assert!(service.fixup_app_data(&Some("x".into()), 0).is_err());

        // The noted inode finds a cache under any name.
        fs::rename(
            sandbox.0.join("data").join(&cache),
            sandbox
                .0
                .join("data")
                .join(format!("data/{CONTROLLER}/renamed")),
        )
        .unwrap();
        let renamed = format!("data/{CONTROLLER}/renamed");
        set_gid(&renamed, 10_189);
        assert_eq!(service.fixup_app_data(&None, 0), Ok(()));
        assert!(describe(&service, &renamed).starts_with("10189:20189 2771"));

        // Files an app would write have no identity yet: refused, not guessed.
        fs::write(
            sandbox
                .0
                .join("data")
                .join(format!("data/{CONTROLLER}/file")),
            b"x",
        )
        .unwrap();
        assert!(service.fixup_app_data(&None, 0).is_err());
    }
}
