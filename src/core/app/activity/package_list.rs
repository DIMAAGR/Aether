//! PackageManager's record of the admitted visual app. Android rewrites
//! packages.list on every boot inside the private session snapshot. The Core
//! checks it after reaping the adapter and before the logs are retired. The
//! adapter keeps its broader check, including system packages, as an oracle.

use crate::core::constants::units::MIB;

use super::*;
use std::collections::HashSet;

const LIMIT: usize = MIB as usize;

fn denied(reason: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("packages.list: {reason}"),
    )
}

// Settings.writePackageListLPr: name, uid, debuggable, data path, seinfo,
// gids, profileableByShell, longVersionCode, profileable, installer. The
// seinfo carries the app's target SDK: `SELINUX_LATEST_CHANGES` is disabled
// in the platform compat config the image ships (AET-170).
pub(super) fn check(bytes: &[u8], package: &str, version: i64, target_sdk: u16) -> io::Result<()> {
    check_build(bytes, package, version, target_sdk, false)
}

/// `debuggable`: the policy allowed a debug build of this app. The row must
/// then say so, and no other package may.
pub(super) fn check_build(
    bytes: &[u8],
    package: &str,
    version: i64,
    target_sdk: u16,
    debuggable: bool,
) -> io::Result<()> {
    if bytes.len() > LIMIT {
        return Err(denied("oversized"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| denied("not UTF-8"))?;
    if !text.is_empty() && !text.ends_with('\n') {
        return Err(denied("truncated"));
    }
    // Match the exact decimal spelling of the admitted longVersionCode and SDK.
    let decimal = |field: &str, expected: i64| {
        if expected == 0 {
            return field == "0";
        }
        let digits = field.strip_prefix('-').unwrap_or(field);
        !field.starts_with('+') && !digits.starts_with('0') && field.parse() == Ok(expected)
    };
    let debug_flag = if debuggable { "1" } else { "0" };
    let mut seen = HashSet::new();
    let mut found = false;
    for line in text.lines() {
        // System rows may have extra columns. Validate even the discarded
        // tail before duplicate/debug checks, but retain only the app schema.
        let mut fields = [""; 10];
        let mut count = 0;
        for field in line.split(' ') {
            if field.is_empty() {
                return Err(denied("malformed line"));
            }
            if let Some(slot) = fields.get_mut(count) {
                *slot = field;
            }
            count += 1;
        }
        if count < 5 {
            return Err(denied("malformed line"));
        }
        if !seen.insert(fields[0]) {
            return Err(denied("duplicate package"));
        }
        if fields[2] != "0" && !(debuggable && fields[0] == package) {
            return Err(denied("debuggable package"));
        }
        if fields[0] == package {
            let [
                _,
                "10009",
                debug,
                path,
                seinfo,
                "none",
                "0",
                recorded,
                "1",
                "@null",
            ] = fields
            else {
                return Err(denied("unexpected app record"));
            };
            if count != fields.len()
                || debug != debug_flag
                || path.strip_prefix("/data/user/0/") != Some(package)
                || !seinfo
                    .strip_prefix("default:targetSdkVersion=")
                    .is_some_and(|sdk| decimal(sdk, i64::from(target_sdk)))
                || !decimal(recorded, version)
            {
                return Err(denied("unexpected app record"));
            }
            found = true;
        }
    }
    if !found {
        return Err(denied("app not recorded"));
    }
    Ok(())
}

pub(super) fn verify(logs: &Path, app: AdmittedApp) -> io::Result<()> {
    let mut dir = package_cache::directory(logs)?;
    for part in [b"session".as_slice(), b"data", b"system"] {
        dir = private_files::open_directory(&dir, part)?;
    }
    let file = private_files::open(&dir, b"packages.list", true, false, false)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > LIMIT as u64 {
        return Err(denied("not a private regular file"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    check(&bytes, app.package(), app.version(), app.target_sdk())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "dev.aether.probes.counter";
    const SYSTEM: &str = "android.ext.shared 10001 0 /data/user_de/0/android.ext.shared platform:targetSdkVersion=35:partition=system none 0 1 1 @system\n";

    fn line(fields: &[&str]) -> String {
        fields.join(" ") + "\n"
    }

    fn app(change: Option<(usize, &str)>) -> String {
        let path = format!("/data/user/0/{APP}");
        let mut fields = vec![
            APP,
            "10009",
            "0",
            path.as_str(),
            "default:targetSdkVersion=35",
            "none",
            "0",
            "1",
            "1",
            "@null",
        ];
        if let Some((i, value)) = change {
            fields[i] = value;
        }
        line(&fields)
    }

    #[test]
    fn direct_counter_row_passes_the_independent_managed_check() -> io::Result<()> {
        use crate::android::package::{app_info, inspection_for_tests};
        let manifest = inspection_for_tests::counter();
        let target = app_info::target_sdk(&manifest)?;
        let state = app_info::PackageState {
            code_path: app_info::code_path(APP, &[1; 16], &[2; 16]),
            app_id: 10009,
            se_info: app_info::default_se_info(target),
            primary_cpu_abi: None,
            first_install_time: 1,
            last_update_time: 1,
            stopped: true,
            splits: Vec::new(),
        };
        let info = app_info::application_info(&manifest, &state, 0, 0)?;
        let rules = crate::android::package::system_config::Collector::default();
        let row = info.package_list_row(rules.package_list_gids()?, None)?;
        let counter = VisualFixture::Counter.app();
        check(
            row.as_bytes(),
            counter.package(),
            counter.version(),
            counter.target_sdk(),
        )
    }

    #[test]
    fn requires_the_exact_unique_app_record() {
        let good = SYSTEM.to_owned() + &app(None);
        assert!(check(good.as_bytes(), APP, 1, 35).is_ok());
        for (i, value) in [
            (1, "10010"),
            (2, "1"),
            (3, "/data/user_de/0/dev.aether.probes.counter"),
            (4, "platform:privapp"),
            (5, "3003"),
            (7, "2"),
            (9, "com.android.vending"),
        ] {
            let text = SYSTEM.to_owned() + &app(Some((i, value)));
            assert!(check(text.as_bytes(), APP, 1, 35).is_err(), "field {i}");
        }
        let cases = [
            SYSTEM.to_owned(),
            good.clone() + &app(None),
            good.replace("@null\n", "@null extra\n"),
            good.trim_end().to_owned(),
            good.replace(" 0 /data/user_de", " 1 /data/user_de"),
            good.replace("  ", " ").replace("none 0", "none  0"),
            "short line\n".to_owned() + &app(None),
        ];
        for text in cases {
            assert!(check(text.as_bytes(), APP, 1, 35).is_err(), "{text}");
        }
        // A debug build is accepted only when declared, and only for the app.
        let debug = app(Some((2, "1")));
        assert!(check(debug.as_bytes(), APP, 1, 35).is_err());
        assert!(check_build(debug.as_bytes(), APP, 1, 35, true).is_ok());
        assert!(check_build(app(None).as_bytes(), APP, 1, 35, true).is_err());
        let system = debug.clone() + &SYSTEM.replacen(" 0 ", " 1 ", 1);
        assert!(check_build(system.as_bytes(), APP, 1, 35, true).is_err());
        assert!(check(b"\xff\n", APP, 1, 35).is_err());
        assert!(check(&vec![b'a'; LIMIT + 1], APP, 1, 35).is_err());
        assert!(check(good.as_bytes(), "dev.aether.probes.hello", 1, 35).is_err());
        // Another versionCode than the admitted row's is refused.
        assert!(check(good.as_bytes(), APP, 10, 35).is_err());
        // So is the seinfo of another target SDK, including the 10000 that
        // every app got while the image had no compat config.
        assert!(check(good.as_bytes(), APP, 1, 36).is_err());
        let latest = good.replace("targetSdkVersion=35 none", "targetSdkVersion=10000 none");
        assert!(check(latest.as_bytes(), APP, 1, 35).is_err());
    }

    #[test]
    fn reads_only_the_private_session_file() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let root =
            std::env::temp_dir().join(format!("package-list-{:032x}", u128::from_ne_bytes(nonce)));
        let system = root.join("session/data/system");
        fs::create_dir_all(&system)?;
        let list = system.join("packages.list");
        let result = (|| -> io::Result<()> {
            assert!(verify(&root, VisualFixture::Counter.app()).is_err());
            fs::write(&list, SYSTEM.to_owned() + &app(None))?;
            verify(&root, VisualFixture::Counter.app())?;
            assert!(verify(&root, VisualFixture::Hello.app()).is_err());
            fs::hard_link(&list, root.join("alias"))?;
            assert!(verify(&root, VisualFixture::Counter.app()).is_err());
            fs::remove_file(root.join("alias"))?;
            fs::rename(&list, root.join("moved"))?;
            std::os::unix::fs::symlink(root.join("moved"), &list)?;
            assert!(verify(&root, VisualFixture::Counter.app()).is_err());
            Ok(())
        })();
        fs::remove_dir_all(&root)?;
        result
    }
}
