//! Compile with rustc against synthetic OUT_DIR artifacts. No application
//! bundle is read or executed by this pilot.
// The standalone build has no Cargo dependencies. Supply only the platform
// flag used by Asset::verified_path, keeping the actual open and reads.
extern crate self as libc;
#[cfg(target_os = "macos")]
pub const O_NONBLOCK: i32 = 4;
#[cfg(target_os = "linux")]
pub const O_NONBLOCK: i32 = 0x800;

const SESSION: &str = concat!(
    include_str!("../../src/core/app/activity/mod.rs"),
    include_str!("../../src/core/app/activity/session/mod.rs"),
    include_str!("../../src/core/app/activity/session/adapter.rs"),
    include_str!("../../src/core/app/activity/session/collection.rs"),
);
const PRESENTER: &str = concat!(
    include_str!("../../src/core/app/activity/binder_domain/direct/presenter/mod.rs"),
    include_str!("../../src/core/app/activity/binder_domain/direct/presenter/command.rs"),
    include_str!("../../src/core/app/activity/binder_domain/direct/presenter/orders.rs"),
    include_str!("../../src/core/app/activity/binder_domain/direct/presenter/window.rs"),
);

#[test]
fn both_consumers_use_the_same_asset_keys() {
    for src in [SESSION, PRESENTER] {
        for old in [
            "web_asset(",
            "window_asset(",
            "counter_asset(",
            "script_asset(",
        ] {
            assert!(!src.contains(old), "independent resolver {old}");
        }
        assert!(src.contains("assets::executable("));
        assert!(src.contains(".verified_path()?"));
    }
    assert!(PRESENTER.contains("assets::WEB.verified_path()?"));
}

use std::{
    fs,
    io::ErrorKind,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

static ROOT_LOOKUPS: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "bundled-runtime")]
fn runtime_root() -> &'static Path {
    ROOT_LOOKUPS.fetch_add(1, Ordering::SeqCst);
    Path::new(env!("OUT_DIR")).parent().unwrap()
}

#[path = "../../src/core/app/activity/session"]
mod session {
    pub(super) mod assets;
}
use session::assets;

#[cfg(feature = "counter-audit")]
#[test]
fn audit_selection_does_not_resolve_window() {
    assert_eq!(
        assets::executable(true, true).verified_path().unwrap(),
        Path::new(env!("OUT_DIR")).join("counter-clicks")
    );
    assert_eq!(
        assets::executable(false, true).verified_path().unwrap(),
        Path::new(env!("OUT_DIR")).join("app-script")
    );
    assert_eq!(ROOT_LOOKUPS.load(Ordering::SeqCst), 0);
}

#[test]
fn missing_window_names_the_required_build_artifact() {
    let build = Path::new(env!("OUT_DIR"));
    let pilot = std::env::current_exe().unwrap();
    assert_eq!(
        build.canonicalize().unwrap(),
        pilot
            .parent()
            .unwrap()
            .join("build")
            .canonicalize()
            .unwrap()
    );
    let asset = assets::executable(false, false);
    let path = build.join("aether-window");
    assert_eq!(asset.path(), path);
    fs::remove_file(&path).unwrap();
    let missing = asset.verified_path().unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert!(missing.to_string().contains("aether-window"), "{missing}");
    assert!(!missing.to_string().contains(&build.display().to_string()));
    fs::write(&path, b"aether-windox").unwrap();
    let mismatch = asset.verified_path().unwrap_err();
    assert_eq!(mismatch.kind(), ErrorKind::InvalidData);
    assert!(mismatch.to_string().contains("aether-window"), "{mismatch}");
    fs::write(&path, b"aether-window").unwrap();
    assert_eq!(asset.verified_path().unwrap(), path);
}

#[test]
fn paths_are_once_per_key_but_files_are_rechecked() {
    let build = Path::new(env!("OUT_DIR"));
    // Refuse a regular Cargo OUT_DIR. Only the pilot's disposable directory
    // may be mutated while simulating removal and repair.
    let pilot = std::env::current_exe().unwrap();
    assert_eq!(
        build.canonicalize().unwrap(),
        pilot
            .parent()
            .unwrap()
            .join("build")
            .canonicalize()
            .unwrap()
    );
    let bundled = cfg!(feature = "bundled-runtime");
    let directory = if bundled {
        build.parent().unwrap().join("host")
    } else {
        build.to_owned()
    };
    fs::create_dir_all(&directory).unwrap();
    let window = directory.join("aether-window");
    let library = directory.join("aether-web.dylib");
    fs::write(&window, b"aether-window").unwrap();
    if !bundled {
        fs::remove_file(&library).unwrap();
    }
    let gate = std::sync::Barrier::new(4);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                gate.wait();
                assert_eq!(
                    assets::executable(false, false).verified_path().unwrap(),
                    window
                );
            });
            scope.spawn(|| {
                gate.wait();
                assert_eq!(
                    assets::WEB.verified_path().unwrap_err().kind(),
                    ErrorKind::NotFound
                );
            });
        }
    });
    fs::write(&library, b"aether-web.dylib").unwrap();
    assert_eq!(assets::WEB.verified_path().unwrap(), library);
    fs::write(&window, b"aether-web.dylib").unwrap();
    assert_eq!(
        assets::executable(false, false)
            .verified_path()
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidData
    );
    assert_eq!(assets::WEB.verified_path().unwrap(), library);
    fs::write(&window, b"aether-window").unwrap();
    assert_eq!(
        assets::executable(false, false).verified_path().unwrap(),
        window
    );
    assert_eq!(
        ROOT_LOOKUPS.load(Ordering::SeqCst),
        if bundled { 2 } else { 0 }
    );
}
