use super::*;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
};

const PACKAGE: &str = "dev.aether.probes.isolation";
const EXDEV: i64 = -18;

struct Storage(PathBuf);

impl Storage {
    fn new() -> Self {
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id).unwrap();
        let root =
            std::env::temp_dir().join(format!("shared-storage-{:032x}", u128::from_ne_bytes(id)));
        for directory in ["ce", "de", "s"] {
            let path = root.join(directory);
            fs::create_dir_all(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Identity {
                uid: 10009,
                gid: 10009,
                mode: 0o700,
                label: "u:object_r:app_data_file:s0:c9,c256,c512,c768".into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        for directory in ["data/other.app", "obb", "media/other.app"] {
            fs::create_dir_all(root.join("s/0/Android").join(directory)).unwrap();
        }
        fs::create_dir(root.join("s/0/Download")).unwrap();
        // What the Finder leaves: ordinary modes and no record.
        let from_mac = root.join("s/0/Download/from mac.txt");
        fs::write(&from_mac, b"hello").unwrap();
        // Another test may change the umask of this process.
        fs::set_permissions(&from_mac, fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(root.join("s/0/Android/data/other.app/secret"), b"no").unwrap();
        fs::write(root.join("outside"), b"no").unwrap();
        symlink(root.join("outside"), root.join("s/0/Download/link")).unwrap();
        Self(root)
    }

    fn session(&self, everything: bool, rights: u32) -> Descriptors {
        let open = |name: &str| File::open(self.0.join(name)).unwrap();
        let mut table = Descriptors::new();
        table.attach_test_app_volume(open("ce"), open("de"), PACKAGE, u32::MAX);
        table
            .attach_shared_storage(
                open("s"),
                PACKAGE,
                everything,
                [7; 120],
                Box::new(move |label, _| {
                    assert_eq!(label, LABEL);
                    Ok(rights)
                }),
            )
            .unwrap();
        table
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(table: &mut Descriptors, path: &str, flags: u32) -> i64 {
    table
        .volume_open(path.as_bytes(), flags, 0o600)
        .unwrap()
        .unwrap()
}

#[test]
fn names_resolve_inside_the_user_directory_only() {
    let root = "/storage/emulated/0";
    for (path, expected) in [
        ("/sdcard", Some(root.to_owned())),
        ("/sdcard/", Some(root.to_owned())),
        ("/storage/self/primary/a", Some(format!("{root}/a"))),
        (
            "/storage/emulated/0//a/./b/../c",
            Some(format!("{root}/a/c")),
        ),
        ("/sdcard/a/../..", None),
        ("/sdcard/../../data/system", None),
        ("/storage/emulated/01", None),
        ("/storage/emulated/10/a", None),
        ("/storage/emulated", None),
        ("/sdcardx/a", None),
        ("/data/user/0", None),
    ] {
        let found = resolve(path.as_bytes()).map(|path| String::from_utf8(path).unwrap());
        assert_eq!(found, expected, "{path}");
    }
}

#[test]
fn all_files_reach_the_storage_but_not_the_directories_of_other_apps() {
    let storage = Storage::new();
    let mut table = storage.session(true, u32::MAX);
    let fd = open(&mut table, "/sdcard/Download/from mac.txt", 2);
    assert!(fd >= 0);
    let fd = fd as i32;
    assert_eq!(
        table.opened[&fd].name,
        b"/storage/emulated/0/Download/from mac.txt"
    );
    let resource = table.resource(fd).unwrap();
    let seen = resource.volume_status().unwrap();
    assert_eq!((seen.owner, seen.mode & 0o7777), ((1023, 1023), 0o660));
    // The kind of the reference, over the room of this Mac.
    let info = table.filesystem_of(resource).unwrap();
    let word = |at: usize| u64::from_le_bytes(info[at..at + 8].try_into().unwrap());
    let space = crate::platforms::private_files::space(&File::open(&storage.0).unwrap()).unwrap();
    assert_eq!((&info[..8], &info[80..]), (&[7; 8][..], &[7; 40][..]));
    assert_eq!(
        [word(8), word(16), word(72)],
        [space.block, space.blocks, space.block]
    );
    assert!(word(32) > 0 && word(32) <= word(24) && word(24) < word(16));
    assert_eq!(table.volume_write(fd, b"HELLO!", Some(0)), Some(6));
    assert_eq!(table.volume_truncate(fd, 5), Some(0));
    // The mode is what FUSE says, whatever is asked.
    assert_eq!(table.volume_set_open_mode(fd, 0o777), Some(0));
    let file = b"/sdcard/Download/from mac.txt";
    assert_eq!(table.volume_set_mode(file, 0o777), Ok(Some(0)));
    let host = storage.0.join("s/0/Download/from mac.txt");
    assert_eq!(fs::read(&host).unwrap(), b"HELLO");
    assert_eq!(fs::metadata(&host).unwrap().mode() & 0o777, 0o644);
    assert!(Identity::of(&File::open(&host).unwrap()).is_err());
    let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    let times = fs::FileTimes::new().set_modified(past);
    assert_eq!(table.volume_set_times(file, times), Ok(0));
    assert_eq!(fs::metadata(&host).unwrap().modified().unwrap(), past);

    assert_eq!(
        table.volume_make_directory(b"/sdcard/Notes", 0o700),
        Ok(Some(0))
    );
    let made = open(&mut table, "/sdcard/Notes/a.md", 1 | O_CREAT | O_EXCL);
    assert!(made >= 0);
    let moved = table.volume_rename(b"/sdcard/Notes/a.md", b"/storage/emulated/0/b.md", false);
    assert_eq!(moved, Ok(Some(0)));
    assert_eq!(
        table.opened[&(made as i32)].name,
        b"/storage/emulated/0/b.md"
    );
    assert_eq!(table.volume_remove(b"/sdcard/b.md", false), Ok(Some(0)));
    assert_eq!(table.volume_remove(b"/sdcard/Notes", true), Ok(Some(0)));
    assert!(open(&mut table, "/sdcard", O_DIRECTORY) >= 0);

    for (path, flags, errno) in [
        ("/sdcard/Android/data", O_DIRECTORY, EACCES),
        ("/sdcard/Android/data/other.app/secret", 0, EACCES),
        ("/sdcard/Android/data/other.app", O_DIRECTORY, EACCES),
        ("/sdcard/Android/obb/other.app/x", 1 | O_CREAT, EACCES),
        ("/sdcard/Download/link", 0, ELOOP),
        ("/sdcard/none", 0, ENOENT),
    ] {
        assert_eq!(open(&mut table, path, flags), errno, "{path}");
    }
    let other = b"/sdcard/Android/data/other.app";
    assert_eq!(table.volume_remove(other, true), Ok(Some(EACCES)));
    assert_eq!(
        table.volume_status(other).unwrap().unwrap().err(),
        Some(EACCES)
    );
    // Nothing moves between the private volume and this one.
    let own = b"/data/user/0/dev.aether.probes.isolation/a";
    assert_eq!(table.volume_rename(file, own, false), Ok(Some(EXDEV)));
}

#[test]
fn without_the_access_an_app_has_only_its_own_directories() {
    let storage = Storage::new();
    let mut table = storage.session(false, u32::MAX);
    for base in ["data", "obb", "media"] {
        let own = format!("/storage/emulated/0/Android/{base}/{PACKAGE}");
        assert_eq!(
            table.volume_make_directory(own.as_bytes(), 0o700),
            Ok(Some(0))
        );
        let file = format!("{own}/f");
        assert!(open(&mut table, &file, 1 | O_CREAT) >= 0);
        assert!(open(&mut table, &own, O_DIRECTORY) >= 0);
    }
    for passage in ["", "/Android", "/Android/data", "/Android/media"] {
        let path = format!("/sdcard{passage}");
        let path = path.as_bytes();
        assert!(table.volume_status(path).unwrap().unwrap().is_ok());
        assert_eq!(table.volume_access(path, 0), Ok(Some(0)));
        assert_eq!(table.volume_access(path, 4), Ok(Some(EACCES)));
        assert_eq!(table.volume_make_directory(path, 0o700), Ok(Some(EEXIST)));
        assert_eq!(table.volume_remove(path, true), Ok(Some(EACCES)));
    }
    for (path, flags) in [
        ("/sdcard", O_DIRECTORY),
        ("/sdcard/Download/from mac.txt", 0),
        ("/sdcard/Download/new", 1 | O_CREAT),
        ("/sdcard/Android/media/other.app/x", 0),
        ("/sdcard/Android/data/other.app/secret", 0),
        // The way back through its own directory changes nothing.
        (
            "/sdcard/Android/data/dev.aether.probes.isolation/../other.app/secret",
            0,
        ),
    ] {
        assert_eq!(open(&mut table, path, flags), EACCES, "{path}");
    }
    assert_eq!(
        table.volume_make_directory(b"/sdcard/Notes", 0o700),
        Ok(Some(EACCES))
    );
}

#[test]
fn the_policy_of_the_process_still_decides() {
    let storage = Storage::new();
    let mut table = storage.session(true, SEARCH | GETATTR);
    let file = "/sdcard/Download/from mac.txt";
    assert!(
        table
            .volume_status(file.as_bytes())
            .unwrap()
            .unwrap()
            .is_ok()
    );
    assert_eq!(open(&mut table, file, 0), EACCES);
    // One storage per process, and only beside the volume of an app.
    let root = || File::open(storage.0.join("s")).unwrap();
    let policy = || -> Policy { Box::new(|_, _| Ok(u32::MAX)) };
    let twice = table.attach_shared_storage(root(), PACKAGE, true, [0; 120], policy());
    assert!(twice.is_err());
    let alone = Descriptors::new().attach_shared_storage(root(), PACKAGE, true, [0; 120], policy());
    assert!(alone.is_err());
}
