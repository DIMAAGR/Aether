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
                access(everything),
                [7; 120],
                // The policy lets an app create at its own level only.
                Box::new(move |label, _| {
                    if label == created_label("s0:c9,c256,c512,c768") {
                        return Ok(rights & CREATE);
                    }
                    assert_eq!(label, LABEL);
                    Ok(rights & !CREATE)
                }),
            )
            .unwrap();
        table
    }
}

fn access(everything: bool) -> Access {
    Access {
        package: PACKAGE.into(),
        everything: Cell::new(everything),
        later: None,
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
    for above in [
        "/storage",
        "/storage/emulated",
        "/storage/emulated/",
        "/storage/self",
    ] {
        let made = table.volume_make_directory(above.as_bytes(), 0o700);
        assert_eq!(made, Ok(Some(EEXIST)), "{above}");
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
    let twice = table.attach_shared_storage(root(), access(true), [0; 120], policy());
    assert!(twice.is_err());
    let alone = Descriptors::new().attach_shared_storage(root(), access(true), [0; 120], policy());
    assert!(alone.is_err());
}

const ALL: u32 = 0xfff;

fn watch(table: &Descriptors, observer: &inotify::Observer, path: &str, mask: u32) -> i64 {
    match table.volume_watch(path.as_bytes(), false).unwrap().unwrap() {
        Ok(inode) => {
            let wd = observer.add(inode, mask);
            if let Some(directory) = table.volume_followed(path.as_bytes()) {
                observer.follow(inode, directory);
            }
            wd
        }
        Err(errno) => errno,
    }
}

fn observed(table: &mut Descriptors) -> Arc<inotify::Observer> {
    let Ok(observer) = inotify::Observer::new() else {
        panic!("no observer")
    };
    let fd = table.publish_observer(observer, 0).unwrap();
    table.observer(fd).unwrap()
}

// The expected lines are what tests/fixtures/file-observer/volume.c printed on
// the reference Android 15 for the same steps below /data.
#[test]
fn a_watched_directory_reports_what_linux_reports() {
    let storage = Storage::new();
    let mut table = storage.session(false, u32::MAX);
    let base = "/data/user/0/dev.aether.probes.isolation/w";
    let at = |name: &str| format!("{base}/{name}");
    let path = |name: &str| at(name).into_bytes();
    let make = |table: &Descriptors, path: &[u8]| table.volume_make_directory(path, 0o700);
    assert_eq!(make(&table, base.as_bytes()), Ok(Some(0)));
    let open = |table: &mut Descriptors, path: &str, flags| {
        let fd = open(table, path, flags);
        assert!(fd >= 0, "{path}: {fd}");
        fd
    };
    let observer = observed(&mut table);
    let no_open = ALL & !inotify::OPEN;
    assert_eq!(watch(&table, &observer, base, ALL), 1);
    assert_eq!(watch(&table, &observer, &at("none"), ALL), ENOENT);
    let expect = |step: &str, events: &str| {
        assert_eq!(observer.taken().join(" "), events, "{step}");
    };

    let a = open(&mut table, &at("a"), 1 | O_CREAT) as i32;
    assert_eq!(watch(&table, &observer, &at("a"), no_open), 2);
    expect("create", "1/100/a 1/20/a");
    assert_eq!(table.volume_write(a, b"one", None), Some(3));
    expect("write", "1/2/a 2/2/");
    assert_eq!(table.volume_truncate(a, 1), Some(0));
    expect("truncate", "1/2/a 2/2/");
    assert_eq!(table.volume_set_open_mode(a, 0o640), Some(0));
    expect("fchmod", "1/4/a 2/4/");
    table.close(a);
    expect("close", "1/8/a 2/8/");
    let a = open(&mut table, &at("a"), 1 | O_CREAT | O_TRUNC) as i32;
    table.close(a);
    expect("reopen-truncate", "1/20/a 1/2/a 2/2/ 1/8/a 2/8/");
    let a = open(&mut table, &at("a"), 0) as i32;
    table.close(a);
    expect("read-only", "1/20/a 1/10/a 2/10/");
    assert_eq!(table.volume_set_mode(&path("a"), 0o600), Ok(Some(0)));
    expect("chmod", "1/4/a 2/4/");
    let rename = |table: &mut Descriptors, old: &str, new: &str| {
        assert_eq!(
            table.volume_rename(&path(old), &path(new), true),
            Ok(Some(0))
        );
    };
    rename(&mut table, "a", "b");
    expect("rename", "1/40/a/+ 1/80/b/+ 2/800/");
    let c = open(&mut table, &at("c"), 1 | O_CREAT) as i32;
    table.close(c);
    assert_eq!(watch(&table, &observer, &at("c"), no_open), 3);
    expect("second", "1/100/c 1/20/c 1/8/c");
    rename(&mut table, "c", "b");
    expect("replace", "1/40/c/+ 1/80/b/+ 2/4/ 3/800/ 2/400/ 2/8000/");
    assert_eq!(make(&table, &path("d")), Ok(Some(0)));
    expect("mkdir", "1/40000100/d");
    rename(&mut table, "d", "e");
    expect("rename-directory", "1/40000040/d/+ 1/40000080/e/+");
    assert_eq!(table.volume_remove(&path("e"), true), Ok(Some(0)));
    expect("rmdir", "1/40000200/e");
    assert_eq!(table.volume_remove(&path("b"), false), Ok(Some(0)));
    expect("unlink", "3/4/ 3/400/ 3/8000/ 1/200/b");
    let f = open(&mut table, &at("f"), 1 | O_CREAT) as i32;
    expect("before-unlink", "1/100/f 1/20/f");
    assert_eq!(table.volume_remove(&path("f"), false), Ok(Some(0)));
    expect("unlink-open", "1/200/f");
    assert_eq!(table.volume_write(f, b"x", None), Some(1));
    table.close(f);
    expect("after-unlink", "1/2/f 1/8/f");
    assert_eq!(table.volume_remove(base.as_bytes(), true), Ok(Some(0)));
    expect("rmdir-watched", "1/400/ 1/8000/");
}

#[test]
fn a_file_removed_while_open_ends_its_watch_at_the_last_close() {
    let storage = Storage::new();
    let mut table = storage.session(false, u32::MAX);
    let observer = observed(&mut table);
    let file = "/data/user/0/dev.aether.probes.isolation/open";
    let fd = open(&mut table, file, 1 | O_CREAT) as i32;
    assert_eq!(watch(&table, &observer, file, ALL), 1);
    assert_eq!(table.volume_remove(file.as_bytes(), false), Ok(Some(0)));
    assert_eq!(observer.taken(), ["1/4/"]);
    table.close(fd);
    assert_eq!(observer.taken(), ["1/8/", "1/400/", "1/8000/"]);
}

#[test]
fn a_watch_also_reports_what_the_mac_changes_in_the_shared_storage() {
    let storage = Storage::new();
    let mut table = storage.session(true, u32::MAX);
    let observer = observed(&mut table);
    assert_eq!(watch(&table, &observer, "/sdcard/Download", ALL), 1);
    let on_mac = storage.0.join("s/0/Download");
    let changed = || {
        observer.collect_outside();
        observer.taken()
    };
    assert!(changed().is_empty());
    fs::write(on_mac.join("new.txt"), b"1").unwrap();
    fs::create_dir(on_mac.join("folder")).unwrap();
    assert_eq!(changed(), ["1/40000100/folder", "1/100/new.txt"]);
    fs::rename(on_mac.join("new.txt"), on_mac.join("other.txt")).unwrap();
    assert_eq!(changed(), ["1/40/new.txt/+", "1/80/other.txt/+"]);
    // How Mac apps save: a new file takes the name.
    fs::write(storage.0.join("saved"), b"2").unwrap();
    fs::rename(storage.0.join("saved"), on_mac.join("other.txt")).unwrap();
    assert_eq!(changed(), ["1/80/other.txt/+"]);
    fs::remove_file(on_mac.join("other.txt")).unwrap();
    assert_eq!(changed(), ["1/200/other.txt"]);

    // What this process does is reported once, by the operation itself.
    let fd = open(&mut table, "/sdcard/Download/own", 1 | O_CREAT) as i32;
    table.close(fd);
    assert_eq!(changed(), ["1/100/own", "1/20/own", "1/8/own"]);
    assert!(changed().is_empty());
}

#[test]
fn a_watch_needs_the_right_to_read_the_directory() {
    let storage = Storage::new();
    let mut table = storage.session(false, u32::MAX);
    let observer = observed(&mut table);
    for path in [
        "/sdcard",
        "/sdcard/Download",
        "/sdcard/Android/data/other.app",
    ] {
        assert_eq!(watch(&table, &observer, path, ALL), EACCES, "{path}");
    }
    let mut table = storage.session(true, u32::MAX);
    let observer = observed(&mut table);
    let other = "/sdcard/Android/data/other.app";
    assert_eq!(watch(&table, &observer, other, ALL), EACCES);
    assert_eq!(watch(&table, &observer, "/sdcard", ALL), 1);
}

#[test]
fn an_app_maps_its_own_files_but_never_as_code() {
    use crate::subsystems::linux::memory::AddressSpace;
    use std::os::unix::fs::FileExt;
    const PAGE: usize = 16384;
    let storage = Storage::new();
    let mut table = storage.session(true, u32::MAX);
    let mut space = AddressSpace::new();
    for (path, host) in [
        ("/data/user/0/dev.aether.probes.isolation/map", "ce/map"),
        ("/sdcard/Download/map", "s/0/Download/map"),
    ] {
        let fd = open(&mut table, path, 2 | O_CREAT) as i32;
        assert_eq!(table.volume_write(fd, b"one", None), Some(3));
        let read_only = open(&mut table, path, 0) as i32;
        let write_only = open(&mut table, path, 1) as i32;
        let mut map = |prot: u64, flags: u64, fd: i32| {
            space
                .map([0, 3, prot, flags, fd as u64, 0], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        // Shared and private, with what each descriptor may do.
        assert_eq!(map(3, 1, read_only), EACCES);
        assert_eq!(map(1, 1, write_only), EACCES);
        for flags in [1, 2] {
            assert_eq!(map(5, flags, fd), EACCES);
            assert_eq!(map(5, flags, read_only), EACCES);
        }
        let shared = map(3, 1, fd);
        let private = map(3, 2, read_only);
        let reader = map(1, 1, read_only);
        assert!(shared > 0 && private > 0 && reader > 0);
        // SAFETY: both are live read-write views of one page owned by space.
        unsafe {
            *(shared as *mut u8) = b'O';
            *(private as *mut u8).add(1) = b'N';
        }
        let page = PAGE as u64;
        assert_eq!(space.msync_probe([shared as u64, 3, 4, 0, 0, 0]), Ok(0));
        let mut text = [0; 3];
        let file = File::open(storage.0.join(host)).unwrap();
        file.read_exact_at(&mut text, 0).unwrap();
        assert_eq!(&text, b"One");
        let protect = |space: &mut AddressSpace, at: i64, prot| {
            space.mprotect([at as u64, page, prot, 0, 0, 0]).unwrap()
        };
        assert_eq!(protect(&mut space, reader, 3), EACCES);
        for at in [shared, private, reader] {
            assert_eq!(protect(&mut space, at, 5), EACCES);
            assert_eq!(space.munmap([at as u64, page, 0, 0, 0, 0]), Ok(0));
        }
    }
}

#[test]
fn an_app_writes_its_files_again_from_the_start() {
    const TRUNCATE: u32 = 0x201; // O_WRONLY | O_TRUNC
    let storage = Storage::new();
    let own = format!("/storage/emulated/0/Android/data/{PACKAGE}");
    fs::create_dir(storage.0.join("s/0/Android/data").join(PACKAGE)).unwrap();
    fs::write(
        storage.0.join(format!("s/0/Android/data/{PACKAGE}/note")),
        b"long",
    )
    .unwrap();
    for everything in [false, true] {
        let mut table = storage.session(everything, u32::MAX);
        // The sandbox of the Mac gives no app a write above the user.
        let above = storage.0.join("s");
        fs::set_permissions(&above, fs::Permissions::from_mode(0o500)).unwrap();
        let fd = open(&mut table, &format!("{own}/note"), TRUNCATE);
        fs::set_permissions(&above, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(fd >= 0, "{fd}");
        assert_eq!(
            fs::read(storage.0.join(format!("s/0/Android/data/{PACKAGE}/note"))).unwrap(),
            b""
        );
        assert_eq!(fs::read_dir(&above).unwrap().count(), 1);
    }
}

#[test]
fn an_app_sets_the_times_of_its_own_files_and_folders() {
    let storage = Storage::new();
    let mut table = storage.session(true, u32::MAX);
    let base = "/data/user/0/dev.aether.probes.isolation/t";
    assert_eq!(
        table.volume_make_directory(base.as_bytes(), 0o700),
        Ok(Some(0))
    );
    let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    let times = fs::FileTimes::new().set_modified(past);
    for (path, host) in [
        (format!("{base}/a"), "ce/t/a"),
        ("/sdcard/Download/a".into(), "s/0/Download/a"),
    ] {
        let modified = || {
            let file = fs::metadata(storage.0.join(host)).unwrap();
            file.modified().unwrap()
        };
        let fd = open(&mut table, &path, 1 | O_CREAT) as i32;
        assert_eq!(table.volume_set_open_times(fd, times), Some(0));
        assert_eq!(modified(), past);
        assert_eq!(table.volume_write(fd, b"x", None), Some(1));
        assert_ne!(modified(), past);
        assert_eq!(table.volume_set_times(path.as_bytes(), times), Ok(0));
        assert_eq!(modified(), past);
        // Neither given away nor grown past what it may have.
        assert_eq!(table.volume_set_open_owner(fd, u32::MAX, u32::MAX), Some(0));
        assert_eq!(table.volume_set_open_owner(fd, 0, 0), Some(EPERM));
        assert_eq!(table.volume_allocate(fd, 0, 0, 4096), Some(0));
        assert_eq!(table.volume_allocate(fd, 0, 0, 1), Some(0));
        assert_eq!(table.volume_allocate(fd, 3, 0, 1), Some(-95));
        assert_eq!(table.volume_allocate(fd, 0, 0, 0), Some(EINVAL));
        assert_eq!(table.volume_allocate(fd, 0, 0, i64::MAX), Some(EFBIG));
        assert_eq!(fs::metadata(storage.0.join(host)).unwrap().len(), 4096);
        assert!(matches!(
            table.volume_link(path.as_bytes()),
            Ok(Some(EEXIST | EACCES))
        ));
    }
    assert_eq!(table.volume_set_times(base.as_bytes(), times), Ok(0));
    let other = b"/sdcard/Android/data/other.app/secret";
    assert_eq!(table.volume_set_times(other, times), Ok(EACCES));
}

#[test]
fn an_open_file_or_directory_takes_the_flag_that_changes_nothing() {
    const O_NONBLOCK: u32 = 0o4000;
    const O_LARGEFILE: u32 = 0o40_0000;
    let storage = Storage::new();
    let mut table = storage.session(true, u32::MAX);
    for (path, flags) in [
        ("/sdcard/Download", O_DIRECTORY),
        ("/sdcard/Download/from mac.txt", 0),
    ] {
        let fd = open(&mut table, path, flags | O_NONBLOCK) as i32;
        assert!(fd >= 0, "{path}");
        let opened = table.fcntl(fd, 3).unwrap();
        assert_ne!(opened & i64::from(O_NONBLOCK), 0);
        // What VLC sends: the flags it read, without O_NONBLOCK.
        let blocking = opened & !i64::from(O_NONBLOCK) | i64::from(O_LARGEFILE);
        assert_eq!(table.set_status_flags(fd, blocking as u64), Ok(0));
        assert_eq!(table.fcntl(fd, 3), Ok(opened & !i64::from(O_NONBLOCK)));
        // O_APPEND would change the writes of an open file.
        assert!(table.set_status_flags(fd, 0o2000).is_err());
    }
}
