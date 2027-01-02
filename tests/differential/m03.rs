//! Entradas distintas que exercitam o mesmo runner Bionic do M02.
use super::{bionic_resources, root, sha256};
use aether::android::runtime::Role;
use aether::execution::process::{self, Artifact};
use std::{fs, process::ExitCode};

// Only the captured statfs geometry is needed, never the probe executable.
fn data_filesystem() -> Result<[u8; 120], Box<dyn std::error::Error>> {
    #[cfg(feature = "bundled-runtime")]
    {
        bionic_resources::decode_filesystem(include_str!("data-filesystem.txt").trim())
    }
    #[cfg(not(feature = "bundled-runtime"))]
    bionic_resources::filesystem(
        &root().join("essentials/probes/managed/binder/files"),
        "/data/local/tmp/aether-diff/libaether_binder_probe.so",
    )
}

/// Host file and digest of a canonical runtime integration (ADR 080, AET-156).
fn runtime_integration(
    integration: aether::android::runtime::Integration,
) -> (std::path::PathBuf, &'static str) {
    (
        root()
            .join(aether::android::runtime::HOST_DIRECTORY)
            .join(integration.file),
        integration.sha256,
    )
}

// Only the canonical managed server receives this reference media closure.
// Publishing a file makes it available to Bionic, which loads it on request.
type MediaComponent = (&'static str, std::path::PathBuf, &'static str);

fn reference_media_components(
    canonical_server: bool,
    enabled: bool,
    local: bool,
) -> Result<Vec<MediaComponent>, &'static str> {
    if !canonical_server || !enabled {
        return Ok(Vec::new());
    }
    let catalog = include_str!("../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv");
    include_str!("media-jni.lock")
        .lines()
        .map(|guest| {
            let image = if local && guest == "/system/lib64/libmedia_jni.so" {
                "/system/lib64/libmedia_jni-local.so"
            } else {
                guest
            };
            let digest = catalog
                .lines()
                .find(|row| row.split_whitespace().last() == Some(image))
                .and_then(|row| row.split_whitespace().next())
                .ok_or("imagem de mídia ausente")?;
            let name = image
                .strip_prefix("/system/lib64/")
                .ok_or("caminho de mídia inválido")?;
            Ok((guest, root().join("essentials/android/media").join(name), digest))
        })
        .collect()
}

#[test]
fn reference_media_closure_requires_canonical_server_and_preserves_original_soundpool() {
    // The app, visual app and noncanonical server never select the canonical role.
    for local in [false, true] {
        assert!(
            reference_media_components(false, true, local)
                .unwrap()
                .is_empty()
        );
        assert!(
            reference_media_components(true, false, local)
                .unwrap()
                .is_empty()
        );
        let files = reference_media_components(true, true, local).unwrap();
        assert_eq!(files.len(), 9);
        let (_, path, digest) = files
            .iter()
            .find(|(guest, _, _)| *guest == "/system/lib64/libsoundpool.so")
            .unwrap();
        assert!(path.ends_with("essentials/android/media/libsoundpool.so"));
        assert_eq!(
            *digest,
            "307a46c2a31fe98b41a8f0de0ae763baf962c5a2e487ee399070dede161fa4aa"
        );
        assert_eq!(process::art_file_relro(digest), Some(0x18000..0x1c000));
        let (_, path, _) = files
            .iter()
            .find(|(guest, _, _)| *guest == "/system/lib64/libmedia_jni.so")
            .unwrap();
        assert!(path.ends_with(if local {
            "libmedia_jni-local.so"
        } else {
            "libmedia_jni.so"
        }));
    }
}

const ART_ENTRY: &str = "/apex/com.android.art/bin/dalvikvm64";
const NAMESPACE_ENTRY: &str = "/data/local/tmp/aether-diff/m03-namespace/linker-namespace";
const ART_REFERENCE_ENTRY: &str = "/data/local/tmp/aether-diff/art-reference-probe";
const ART_BITMAP_ENTRY: &str = "/data/local/tmp/aether-diff/art-bitmap-probe";
const PROCFS_ENTRY: &str = "/data/local/tmp/aether-diff/procfs-probe";
const PROCFS_MEMORY_ENTRY: &str = "/data/local/tmp/aether-diff/procfs-memory-probe";
const CLOCK_BENCH_ENTRY: &str = "/data/local/tmp/aether-diff/clock-bench";
const ART_CLOCK_ENTRY: &str = "/data/local/tmp/aether-diff/clock-contract";
const UNIX_STREAM_ENTRY: &str = "/data/local/tmp/aether-diff/unix-stream-probe";
const BINDER_MANAGER_ENTRY: &str = "/system/bin/servicemanager";
const BINDER_PROCESS_STATE_ENTRY: &str = "/data/local/tmp/aether-diff/binder-process-state";
const BINDER_UAPI_ENTRY: &str = "/data/local/tmp/aether-diff/binder-uapi";
const BINDER_PROVIDER_ENTRY: &str = "/data/local/tmp/aether-diff/binder-provider";
const APEX_PROVIDER_ENTRY: &str = "/data/local/tmp/aether-diff/apex-service";
const APEX_QUERY_ENTRY: &str = "/data/local/tmp/aether-diff/apex-query";
const PROJECTED_ART_APEX: &str = "/system/apex/com.android.art.apex";
const PROJECTED_ART_APEX_DIGEST: &str =
    "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d";
const PROJECTED_ART_APEX_INVENTORY: &str =
    "com.android.art\t352090000\t/system/apex/com.android.art.apex\n";
// Role APEX assembled and signed on the Mac, then verified and projected by
// tests/fixtures/aosp-profile/apex-tools/projection.py, in inventory order.
const ROLE_APEX: [(&str, &str); 3] = [
    (
        "com.android.permission",
        "9c42fc3c710dcf03ca831d299a31cc58469a9c3d4eafec424d408ccabfc18e02",
    ),
    (
        "com.android.extservices",
        "8a67f64688afec67a9268d38fe4cb5881de2f686f6f9af1d9e95256fd61ccfd3",
    ),
    (
        "com.android.adservices",
        "daaae2ccfbf27fa9eac53aaa3a15da7201638d8e10854413441c65116deee563",
    ),
];
fn tethering_apex() -> (&'static str, &'static str) {
    // The LAB prepares the same reviewed role payload from this lock.
    include_str!("../../src/core/app/activity/role_apex.lock")
        .lines()
        .find_map(|row| {
            let mut fields = row.split_ascii_whitespace();
            let module = fields.next()?;
            if module != "com.android.tethering" {
                return None;
            }
            let container = fields.nth(3)?;
            (fields.next().is_some() && fields.next().is_none()).then_some((module, container))
        })
        .expect("pinned Tethering APEX")
}

fn role_apexes() -> impl Iterator<Item = (&'static str, &'static str)> {
    ROLE_APEX
        .into_iter()
        .chain(std::env::var_os("AETHER_TEST_TETHERING_APEX").map(|_| tethering_apex()))
}

const APP_PROCESS_ENTRY: &str = "/system/bin/app_process64";
const BINDER_RPC_ENTRY: &str = "/data/local/tmp/aether-diff/binder-rpc";
const FRAMEWORK_ENTRY: &str = "/data/local/tmp/aether-diff/m05-framework.dex";
const HISTORICAL_APP_ENTRY: &str = "/data/local/tmp/aether-diff/m05-app-specialization.dex";
const FRAMEWORK_JAR: &str = "/system/framework/framework.jar";
const SERVER_JAR: &str = "/system/framework/services.jar";
const SERVER_ART_JAR: &str = "/apex/com.android.art/javalib/service-art.jar";
const SERVER_DEVICE_CONFIG_JAR: &str =
    "/apex/com.android.configinfrastructure/javalib/service-configinfrastructure.jar";
const SERVER_DEVICE_CONFIG_SHA256: &str =
    "00c4f39b753c60b2b1ed7804cb4cc9461742d3e03962deb693df567235060cfd";
const SHARED_SERVICES: &[(&str, &str, u64)] = &[
    (
        "/apex/com.android.appsearch/javalib/service-appsearch.jar",
        "f2512f6a0ddcb804fee1879e4547b9b89e843dbd1d42b5b12a393af15477d4f2",
        847991,
    ),
    (
        "/apex/com.android.healthfitness/javalib/service-healthfitness.jar",
        "87b5e4c4410fce264801d631b4558f233549b3925abafc779d6b2f8e0c6ffc8e",
        427050,
    ),
    (
        "/apex/com.android.media/javalib/service-media-s.jar",
        "de29d58225d63fd685b7d63e52244b5bde9fc2a89ed664e2f37ec39fd6984742",
        21202,
    ),
    (
        "/apex/com.android.ondevicepersonalization/javalib/service-ondevicepersonalization.jar",
        "171d46a77ec22cd6306c8ba683054c1d854df8e133e542a49eb09d9660ab15d8",
        10474,
    ),
];
const COMPANIONS: &[(&str, &str, u64)] = &[
    (
        "/apex/com.android.os.statsd/javalib/service-statsd.jar",
        "0e52ebf4eead53242813adb94bb80c462b719f3c83fb8d38a50d7156e3856b6f",
        40374,
    ),
    (
        "/apex/com.android.profiling/javalib/service-profiling.jar",
        "ecb7fa2ca1937af21439bc67c03a04b0a850d0d114380355a3db0691279363ce",
        486766,
    ),
    (
        "/apex/com.android.scheduling/javalib/service-scheduling.jar",
        "47dc586e72732a89ffe178ae392b2349c63b2ffd2231468ee77dbfdd7078fdf7",
        40017,
    ),
];
const SERVER_CONNECTIVITY_JAR: &str =
    "/apex/com.android.tethering/javalib/service-connectivity.jar";
const SERVER_CONNECTIVITY_SHA256: &str =
    "8b3c8273f3ee72fec006e1a6c1bc84336930a47cc282dd1fe281f98fa535283f";
const SERVER_PERMISSION_JAR: &str = "/apex/com.android.permission/javalib/service-permission.jar";
const SERVER_SERVICE_CLASSPATH: &str =
    "/system/framework/services.jar:/apex/com.android.art/javalib/service-art.jar";
const FRAMEWORK_QUEUE: &str = "/system/lib64/libaether_framework_queue.so";
const FRAMEWORK_ASSETS: &str = "/system/lib64/libaether_framework_assets.so";
const FRAMEWORK_ASSET_MANAGER: &str = "/system/lib64/libaether_framework_asset_manager.so";
const FRAMEWORK_RESOURCES: &str = "/system/framework/framework-res.apk";
const FRAMEWORK_RESOURCES_PIN: &str =
    "301aa36a99e84c1c9e18f3c4bb460a4d45a275472796d3746a8f2778db9dd746";
const FRAMEWORK_LAUNCHER: &str = "/apex/com.android.art/bin/aether-framework-launch";
const SYSTEM_SERVER_LAUNCHER: &str = "/apex/com.android.art/bin/aether-system-server-launch";
const SYSTEM_SERVER_PROCESS: &str =
    "/apex/com.android.art/lib64/libaether_system_server_process.so";
const FRAMEWORK_PROCESS: &str = "/apex/com.android.art/lib64/libaether_framework_process.so";
const CONSCRYPT_JAR: &str = "/apex/com.android.conscrypt/javalib/conscrypt.jar";
const ACTIVITY_MAINLINE: &str = include_str!("activity-mainline.lock");
const FRAMEWORK_BINDER: &str = "/system/lib64/libaether_framework_binder.so";
// Probe dex and module variants of tests/fixtures/r8-divergence-probe, in argument order.
const R8_PROBE: [(&str, &str, &str); 5] = [
    (
        "/data/local/tmp/aether-diff/r8-classes.dex",
        "classes.dex",
        "73307f5836b030bf6427f3dfcb1cea408f445625a45b5178428e6c103322aa8b",
    ),
    (
        "/data/local/tmp/aether-diff/r8-permission-build.jar",
        "permission-build.jar",
        "60a63b126c3f2cb3f4663f348ac3dad8e6213b5d5b7cb5d59210bfe3ee05d830",
    ),
    (
        "/data/local/tmp/aether-diff/r8-permission-r1.dex",
        "permission-r1.dex",
        "4646f24f7573159e48b3cc445dd71ef39daa6228ff490aad6895d85a104348bf",
    ),
    (
        "/data/local/tmp/aether-diff/r8-sdksandbox-build.jar",
        "sdksandbox-build.jar",
        "4c5fb8bf35b799789402fac2461f56bd7694bd47ff7068093133b8c4d2c3b45f",
    ),
    (
        "/data/local/tmp/aether-diff/r8-sdksandbox-r1.dex",
        "sdksandbox-r1.dex",
        "30e2f1092a94d87287ff8a68b359a49e518e33e7cd410ccf0f40a5485978aaca",
    ),
];
const INSTALL_CLIENT: &str = "/data/local/tmp/aether-diff/install-activity.dex";
const VISUAL_CLIENT_SHA: &str = "9c0cfcf6ac736a097e678008a931e1162f04f2bb25dbc68c4e007a7b948d7ec9";
const SERIAL_CLIENT_SHA: &str = "ebe3b093033d6d6bfc0d6d1d2b88125aa7238a3d11727f22b56ad8830be11ff2";
const DIRECT_CLIENT_SHA: &str = "be2494cd46bc58e9ab0480d39dfb71b58a50694ddaf6fb9fd3870e76c7b15045";
const HOME_INSTALL_CLIENT_SHA: &str =
    "cf18b2acc9d590e389bb7e42311d383bd8107f413bead9b5ed7d47d9d7143d79";
const INSTALL_CLIENT_SHA: &str = "8457d4547257f8e6cdd052d788414644b13edabb646677e9c6bc2810ddcdedb1";
const LEGACY_INSTALL_CLIENT_SHA: &str =
    "19ad6df7b456f756ca7a96fa6019ccd6e34b1c9eadf622f7e77aa3cb7c39ac5b";
use aether::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
const ACTIVITY_APK: &str = "/data/local/tmp/aether-diff/activity-probe.apk";
const READY_AREA: &str = "/dev/__properties__/u:object_r:servicemanager_prop:s0";
const SERIAL_AREA: &str = "/dev/__properties__/properties_serial";
const FRAMEWORK_PROPERTIES: &str =
    include_str!("../../src/core/app/activity/framework_properties.lock");
const BCP: &str = concat!(
    "-Xbootclasspath:",
    "/apex/com.android.art/javalib/core-oj.jar:",
    "/apex/com.android.art/javalib/core-libart.jar:",
    "/apex/com.android.art/javalib/okhttp.jar:",
    "/apex/com.android.art/javalib/bouncycastle.jar:",
    "/apex/com.android.art/javalib/apache-xml.jar:",
    "/apex/com.android.i18n/javalib/core-icu4j.jar",
);
const ARTD_DIGEST: &str = "0e9f6a527df464cf19fe713634f65e24084b9d746168adc22daf282e549e0c95";
const ART_ENV: &[&str] = &[
    "ANDROID_ROOT=/data/local/tmp/aether-diff/art-root",
    "ANDROID_ART_ROOT=/apex/com.android.art",
    "ANDROID_I18N_ROOT=/apex/com.android.i18n",
    "ANDROID_TZDATA_ROOT=/apex/com.android.tzdata",
    "ANDROID_DATA=/data",
];
/// The rest of Android 15's init.environ.rc `on early-init` exports, read
/// from the API 35 reference system image. init's services inherit them.
/// StorageManagerService.getVolumeList builds the legacy volume from
/// EXTERNAL_STORAGE, so without it every getExternalStorageDirectory call
/// fails in SystemServer (AET-149, build 41).
const INIT_ENVIRON: &[&str] = &[
    // init sets _PATH_DEFPATH, read from the pinned libc, before the exports.
    "PATH=/product/bin:/apex/com.android.runtime/bin:/apex/com.android.art/bin:/system_ext/bin:/system/bin:/system/xbin:/odm/bin:/vendor/bin:/vendor/xbin",
    "ANDROID_BOOTLOGO=1",
    "ANDROID_ASSETS=/system/app",
    "ANDROID_STORAGE=/storage",
    "EXTERNAL_STORAGE=/sdcard",
    "ASEC_MOUNTPOINT=/mnt/asec",
];

fn binder_fixture_principal(
    value: &str,
) -> Result<aether::linux::BinderFixturePrincipal, Box<dyn std::error::Error>> {
    match value {
        "shell" => Ok(aether::linux::BinderFixturePrincipal::Shell),
        role if role.starts_with("visual-") => {
            let app = AdmittedApp::all()
                .find(|app| role.strip_prefix("visual-") == Some(app.stem()))
                .ok_or("unknown visual role")?;
            Ok(aether::linux::BinderFixturePrincipal::VisualProbe(app))
        }
        "activity-probe" => Ok(aether::linux::BinderFixturePrincipal::ActivityProbe),
        "home-probe" => Ok(aether::linux::BinderFixturePrincipal::HomeProbe),
        "android-ui" => Ok(aether::linux::BinderFixturePrincipal::SystemUi),
        "servicemanager" => Ok(aether::linux::BinderFixturePrincipal::ServiceManager),
        "system_server" => Ok(aether::linux::BinderFixturePrincipal::SystemServer),
        "artd" => Ok(aether::linux::BinderFixturePrincipal::Artd),
        "apexd" => Ok(aether::linux::BinderFixturePrincipal::Apexd),
        #[cfg(feature = "keystore")]
        "keystore" => Ok(aether::linux::BinderFixturePrincipal::Keystore),
        "gatekeeperd" => Ok(aether::linux::BinderFixturePrincipal::Gatekeeper),
        "audioserver" => Ok(aether::linux::BinderFixturePrincipal::AudioServer),
        "netd" => Ok(aether::linux::BinderFixturePrincipal::Netd),
        "storaged" => Ok(aether::linux::BinderFixturePrincipal::Storaged),
        "vold" => Ok(aether::linux::BinderFixturePrincipal::Vold),
        "installd" => Ok(aether::linux::BinderFixturePrincipal::Installd),
        "lmkd" => Ok(aether::linux::BinderFixturePrincipal::Lmkd),
        "hal_graphics_allocator_default" => {
            Ok(aether::linux::BinderFixturePrincipal::GraphicsAllocator)
        }
        "hal_health_default" => Ok(aether::linux::BinderFixturePrincipal::Health),
        _ => Err("identidade Binder não admitida".into()),
    }
}

#[cfg(feature = "keystore")]
pub(super) fn keystore(args: &[String]) -> ExitCode {
    use std::{io::Read, os::unix::fs::MetadataExt};
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [fd, dir, identity, mode] = args else {
            return Err("invalid custodian arguments".into());
        };
        let provision = match mode.as_str() {
            "create" => true,
            "reopen" => false,
            _ => return Err("invalid opening mode".into()),
        };
        let fds = [fd.parse::<i32>()?, dir.parse()?, identity.parse()?];
        if fds[0] == fds[1] || fds[0] == fds[2] || fds[1] == fds[2] {
            return Err("duplicate descriptor".into());
        }
        let mut source = fs::File::from(inherited_binder_fd(identity)?);
        let meta = source.metadata()?;
        let directory = fs::File::from(inherited_binder_fd(dir)?);
        if !meta.is_file()
            || meta.nlink() != 1
            || meta.len() != 16
            || meta.mode() & 0o7777 != 0o600
            || meta.uid() != directory.metadata()?.uid()
        {
            return Err("invalid identity".into());
        }
        let mut id = [0; 16];
        source.read_exact(&mut id)?;
        drop(source);
        aether::android::keystore::serve(inherited_policy_stream(fd)?, directory, id, provision)?;
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("keystore: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn gatekeeper(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        if let [fd, role, mode] = args
            && mode == "observe"
        {
            let visible = aether::android::gatekeeper::visible(
                inherited_policy_stream(fd)?,
                binder_fixture_principal(role)?,
            )?;
            println!("{}", if visible { "found" } else { "not found" });
            return Ok(());
        }
        let [fd, dir] = args else {
            return Err("invalid gatekeeper arguments".into());
        };
        if fd.parse::<i32>()? == dir.parse::<i32>()? {
            return Err("duplicate descriptor".into());
        }
        aether::android::gatekeeper::serve(
            inherited_policy_stream(fd)?,
            fs::File::from(inherited_binder_fd(dir)?),
        )?;
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gatekeeper: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn audioserver(args: &[String]) -> ExitCode {
    use aether::android::audio;
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        match args {
            [fd] => audio::serve(inherited_policy_stream(fd)?, false)?,
            [fd, flag] if flag == "--parameters" => {
                audio::serve(inherited_policy_stream(fd)?, true)?
            }
            [fd, role] => audio::observe(
                inherited_policy_stream(fd)?,
                binder_fixture_principal(role)?,
            )?,
            _ => return Err("invalid audioserver session".into()),
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("audioserver: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn netd(args: &[String]) -> ExitCode {
    use aether::android::netd;
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        match args {
            [fd] => netd::serve(inherited_policy_stream(fd)?, false)?,
            [fd, option] if option == "--dnsresolver" => {
                netd::serve(inherited_policy_stream(fd)?, true)?
            }
            [fd, role] => println!(
                "netd: visible={}",
                netd::visible(
                    inherited_policy_stream(fd)?,
                    binder_fixture_principal(role)?
                )?
            ),
            _ => return Err("invalid netd session".into()),
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("netd: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn storaged(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [fd, directory] = args else {
            return Err("invalid storaged arguments".into());
        };
        if fd.parse::<i32>()? == directory.parse::<i32>()? {
            return Err("duplicate descriptor".into());
        }
        aether::android::storaged::serve(
            inherited_policy_stream(fd)?,
            fs::File::from(inherited_binder_fd(directory)?),
        )?;
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("storaged: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn vold(args: &[String]) -> ExitCode {
    use aether::android::vold;
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        match args {
            [fd, role, code] => {
                let reply = vold::observe(
                    inherited_policy_stream(fd)?,
                    binder_fixture_principal(role)?,
                    code.parse()?,
                )?;
                println!("{reply:?}");
            }
            [fd, slot, metadata, mounts, users, layout @ ..] => {
                let users = users
                    .split_terminator(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;
                // No BootControl or metadata reader is authorized in this profile.
                // Mere presence cannot establish slot success or marker contents.
                let slot_state = match slot.as_str() {
                    "absent" => None,
                    _ => return Err("unverified BootControl state".into()),
                };
                let marker = match metadata.as_str() {
                    "absent" => None,
                    _ => return Err("unverified checkpoint metadata".into()),
                };
                let boot = vold::DirectoryBoot::admit(slot_state, marker, mounts.parse()?, users)?;
                let boot = match layout {
                    [] => boot,
                    [state] if state == "verified-ce" => boot.with_prepared_ce(),
                    [state, channel, media] if state == "verified-ce" => {
                        let fds = [fd.parse::<i32>()?, channel.parse()?, media.parse()?];
                        if fds[0] == fds[1] || fds[0] == fds[2] || fds[1] == fds[2] {
                            return Err("duplicate storage descriptor".into());
                        }
                        boot.with_prepared_ce()
                            .with_launch_storage(inherited_policy_stream(channel)?)
                            .with_media_directory(fs::File::from(inherited_binder_fd(media)?))?
                    }
                    [state, channel] if matches!(state.as_str(), "verified-ce" | "internal-ce") => {
                        if channel.parse::<i32>()? == fd.parse::<i32>()? {
                            return Err("duplicate storage descriptor".into());
                        }
                        let channel = inherited_policy_stream(channel)?;
                        let boot = boot.with_prepared_ce();
                        if state == "internal-ce" {
                            boot.with_internal_storage(channel)?
                        } else {
                            boot.with_launch_storage(channel)
                        }
                    }
                    _ => return Err("unverified storage layout".into()),
                };
                vold::serve(inherited_policy_stream(fd)?, boot)?;
            }
            _ => return Err("invalid vold session".into()),
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("vold: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The session installd: a host process that holds its Binder channel and the
/// private directory that becomes `/data`.
pub(super) fn installd(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        use std::os::unix::fs::OpenOptionsExt;
        let [channel, storage, seapp_contexts, mode @ ..] = args else {
            return Err("uso: installd CANAL DIRETORIO SEAPP_CONTEXTS".into());
        };
        #[cfg(feature = "keystore")]
        if let [request] = mode
            && seapp_contexts == "--fresh-data"
        {
            let descriptors = [channel, storage, request]
                .map(|value| value.parse::<i32>())
                .into_iter()
                .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
            if descriptors.len() != 3 {
                return Err("descritores duplicados na criação de dados".into());
            }
            return Ok(aether::android::installd::serve_initial_data(
                inherited_policy_stream(channel)?,
                fs::File::from(inherited_binder_fd(storage)?),
                inherited_policy_stream(request)?,
            )?);
        }
        let mut pinned = None;
        let (mode, proof) = match mode {
            [flag, option, fd, target]
                if flag == "--reopen"
                    && matches!(option.as_str(), "--receipt" | "--installed-receipt") =>
            {
                use aether::android::{admission::AdmittedApp, installd::Receipt};
                let receipt = if option == "--installed-receipt" {
                    // Reject every alias before taking ownership of any descriptor.
                    let data = storage.parse::<i32>()?;
                    if data == fd.parse::<i32>()? || data == channel.parse::<i32>()? {
                        return Err("descritor de dados duplicado".into());
                    }
                    #[cfg(feature = "keystore")]
                    if let Some(code) = std::env::var_os("AETHER_HOST_INSTALLED_CODE_FD") {
                        let code = code.to_str().ok_or("invalid installed code descriptor")?;
                        if [data, fd.parse::<i32>()?, channel.parse::<i32>()?]
                            .contains(&code.parse::<i32>()?)
                        {
                            return Err("duplicate installed code descriptor".into());
                        }
                        aether::activity::bind_installed_worker(
                            inherited_binder_fd(code)?.into(),
                            target,
                        )?;
                    }
                    pinned = Some(fs::File::from(inherited_binder_fd(storage)?));
                    Receipt::Installed(
                        AdmittedApp::for_process_digest(target)
                            .ok_or("identidade de instalação ausente")?,
                    )
                } else {
                    Receipt::Creation(target.clone())
                };
                if fd.parse::<i32>()? == channel.parse::<i32>()? {
                    return Err("canal de recibo duplicado".into());
                }
                (&mode[..1], Some((receipt, inherited_policy_stream(fd)?)))
            }
            _ => (mode, None),
        };
        Ok(aether::android::installd::serve_with_receipt(
            inherited_policy_stream(channel)?,
            match pinned {
                Some(data) => data,
                None => fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                    .open(storage)?,
            },
            &fs::read_to_string(seapp_contexts)?,
            match mode {
                [] => false,
                [flag] if flag == "--reopen" => true,
                _ => return Err("modo de volume inválido".into()),
            },
            proof,
        )?)
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("installd: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The session lmkd: a host process that holds its channel to the authority.
/// The property areas and channel, the script of pressure levels and the three
/// limits of the budget are optional.
pub(super) fn lmkd(args: &[String]) -> ExitCode {
    use aether::android::lmkd::{Budget, Config, serve};
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [channel, areas, properties, script, budget @ ..] = args else {
            return Err(
                "uso: lmkd CANAL AREAS CANAL_PROPRIEDADES ROTEIRO [PISO TETO MINIMO]".into(),
            );
        };
        let optional = |fd: &String| (fd != "-").then(|| inherited_policy_stream(fd)).transpose();
        Ok(serve(Config {
            channel: inherited_policy_stream(channel)?,
            properties: optional(properties)?.map(|channel| (areas.into(), channel)),
            budget: match budget {
                [] => Budget::of_host()?,
                [floor, limit, min_reclaim] => Budget {
                    floor: floor.parse()?,
                    limit: limit.parse()?,
                    min_reclaim: min_reclaim.parse()?,
                },
                _ => return Err("o orçamento tem três limites".into()),
            },
            script: optional(script)?,
        })?)
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("lmkd: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn artd_observer(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [fd] = args else {
            return Err("artd-observer CANAL".into());
        };
        Ok(aether::android::observe_artd(inherited_policy_stream(fd)?)?)
    };
    if let Err(error) = run() {
        eprintln!("artd observer: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Report whether a participant reaches installd through the Service Manager.
pub(super) fn installd_observer(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [channel, role] = args else {
            return Err("uso: installd-observer CANAL PAPEL".into());
        };
        let channel = inherited_policy_stream(channel)?;
        match aether::android::installd::observe(channel, binder_fixture_principal(role)?)? {
            Some(status) => println!("installd: status {status}"),
            None => println!("installd: not found"),
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("installd-observer: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn graphics_allocator(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        use aether::android::graphics_allocator;
        use std::io::Write;
        match args {
            [channel] => graphics_allocator::serve(inherited_policy_stream(channel)?)?,
            [channel, flag, signal] if flag == "--registered" => {
                if channel.parse::<i32>()? == signal.parse::<i32>()? {
                    return Err("duplicate allocator descriptor".into());
                }
                let mut owner = inherited_policy_stream(signal)?;
                graphics_allocator::serve_with_registration(
                    inherited_policy_stream(channel)?,
                    move || owner.write_all(b"G"),
                )?;
            }
            _ => return Err("uso: graphics-allocator CANAL [--registered CANAL]".into()),
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("graphics-allocator: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The words of the answers that a participant gets from the battery HAL.
/// The battery HAL of the session: a host process that holds its Binder channel.
pub(super) fn health(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [channel] = args else {
            return Err("uso: health CANAL".into());
        };
        Ok(aether::android::health::serve(inherited_policy_stream(
            channel,
        )?)?)
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("health: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The words of the answers that a participant gets from the battery HAL.
pub(super) fn health_observer(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [channel, role, codes @ ..] = args else {
            return Err("uso: health-observer CANAL PAPEL CODIGO...".into());
        };
        let codes = codes
            .iter()
            .map(|code| code.parse())
            .collect::<Result<Vec<u32>, _>>()?;
        let answers = aether::android::health::observe(
            inherited_policy_stream(channel)?,
            binder_fixture_principal(role)?,
            &codes,
        )?;
        for (code, answer) in codes.iter().zip(answers) {
            match answer {
                Some(bytes) => {
                    print!("{code} ");
                    let mut separator = "";
                    for word in bytes.chunks(4) {
                        let mut padded = [0; 4];
                        padded[..word.len()].copy_from_slice(word);
                        print!("{separator}{:08x}", u32::from_le_bytes(padded));
                        separator = " ";
                    }
                    println!();
                }
                None => println!("{code} not found"),
            }
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("health-observer: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(super) fn broker(args: &[String]) -> ExitCode {
    let run = || -> Result<(), Box<dyn std::error::Error>> {
        let [policy, rest @ ..] = args else {
            return Err("canal da política Binder ausente".into());
        };
        let mut descriptors = std::collections::BTreeSet::new();
        descriptors.insert(policy.parse::<i32>()?);
        let (display, rest) = match rest {
            [flag, owner, rest @ ..] if flag == "--private-display" => {
                let config = aether::display::visual_configuration()?;
                (
                    Some((
                        owner.parse::<usize>()?,
                        aether::display::private_display(config)?,
                    )),
                    rest,
                )
            }
            _ => (None, rest),
        };
        let (display, rest) = match rest {
            [flag, fd, rest @ ..]
                if matches!(flag.as_str(), "--visual-preview" | "--visual-window") =>
            {
                let (owner, grant) = display.ok_or("preview sem display")?;
                if !descriptors.insert(fd.parse::<i32>()?) {
                    return Err("descritor de preview repetido".into());
                }
                let (events, rest) = if flag == "--visual-window" {
                    let [input, tail @ ..] = rest else {
                        return Err("missing input channel".into());
                    };
                    if !descriptors.insert(input.parse::<i32>()?) {
                        return Err("duplicate input channel".into());
                    }
                    (Some(inherited_policy_stream(input)?), tail)
                } else {
                    (None, rest)
                };
                (
                    Some((
                        owner,
                        grant.with_preview(inherited_policy_stream(fd)?, events)?,
                    )),
                    rest,
                )
            }
            _ => (display, rest),
        };
        let (control, rest) = match rest {
            [flag, fd, rest @ ..] if flag == "--display-control" => {
                let (_, grant) = display.as_ref().ok_or("controle sem display")?;
                if !descriptors.insert(fd.parse::<i32>()?) {
                    return Err("descritor de controle repetido".into());
                }
                (
                    Some((inherited_policy_stream(fd)?, grant.revocation())),
                    rest,
                )
            }
            _ => (None, rest),
        };
        let (artd, rest) = match rest {
            [flag, fd, rest @ ..] if flag == "--artd-control" => {
                if !descriptors.insert(fd.parse::<i32>()?) {
                    return Err("controle do artd repetido".into());
                }
                (Some(inherited_policy_stream(fd)?), rest)
            }
            _ => (None, rest),
        };
        let (activity_launch, no_metrics, rest) = match rest {
            [flag, tail @ ..] if flag == "--install-no-metrics" => (None, true, tail),
            [flag, fd, rest @ ..]
                if matches!(
                    flag.as_str(),
                    "--system-user-home"
                        | "--system-user-home-no-metrics"
                        | "--direct-activity"
                        | "--direct-activity-no-metrics"
                        | "--direct-provision"
                        | "--direct-provision-no-metrics"
                        | "--direct-visual"
                        | "--direct-visual-no-metrics"
                ) =>
            {
                if !descriptors.insert(fd.parse::<i32>()?) {
                    return Err("duplicate Activity launch channel".into());
                }
                let provision = flag.starts_with("--direct-provision");
                let (offers, rest) = if provision || flag.starts_with("--direct-visual") {
                    let [signal, tail @ ..] = rest else {
                        return Err("missing visual scheduling endpoint".into());
                    };
                    if !descriptors.insert(signal.parse::<i32>()?) {
                        return Err("duplicate visual scheduling endpoint".into());
                    }
                    (Some(inherited_policy_stream(signal)?), tail)
                } else {
                    (None, rest)
                };
                (
                    Some(if let Some(signal) = offers {
                        let channel = inherited_policy_stream(fd)?;
                        if provision {
                            aether::linux::ActivityLaunch::Provision(channel, signal)
                        } else {
                            aether::linux::ActivityLaunch::Visual(channel, signal)
                        }
                    } else if flag.starts_with("--direct-activity") {
                        aether::linux::ActivityLaunch::Direct(inherited_policy_stream(fd)?)
                    } else {
                        aether::linux::ActivityLaunch::SystemHome(inherited_policy_stream(fd)?)
                    }),
                    flag.ends_with("-no-metrics"),
                    rest,
                )
            }
            _ => (None, false, rest),
        };
        let (properties, rest) = match rest {
            [flag, directory, property_peers, store, rest @ ..] if flag == "--properties" => {
                let mut peers = Vec::new();
                for participant in property_peers.split(',') {
                    let (fd, role) = participant
                        .split_once(':')
                        .ok_or("participante de propriedades inválido")?;
                    if !descriptors.insert(fd.parse::<i32>()?) {
                        return Err("descritor de propriedades repetido".into());
                    }
                    peers.push((
                        inherited_policy_stream(fd)?,
                        binder_fixture_principal(role)?,
                    ));
                }
                let userdata = (store != "-").then(|| std::path::PathBuf::from(store));
                (
                    Some((std::path::PathBuf::from(directory), peers, userdata)),
                    rest,
                )
            }
            _ => (None, rest),
        };
        let (readiness, participants) = match rest {
            [flag, socket, context, serial, participants @ ..] if flag == "--readiness" => {
                for fd in [socket, context, serial] {
                    if !descriptors.insert(fd.parse::<i32>()?) {
                        return Err("descritor Binder repetido".into());
                    }
                }
                (Some((socket, context, serial)), participants)
            }
            _ => (None, rest),
        };
        if no_metrics
            && activity_launch.is_none()
            && (artd.is_none() || properties.is_none() || readiness.is_none())
        {
            return Err("installation requires supervised private properties".into());
        }
        let mut admitted = Vec::new();
        for participant in participants {
            let fields: Vec<_> = participant.split(':').collect();
            let (fd, role, notify) = match fields.as_slice() {
                [fd, role] => (*fd, *role, None),
                [fd, role, read, write] => {
                    for endpoint in [read, write] {
                        if !descriptors.insert(endpoint.parse::<i32>()?) {
                            return Err("descritor Binder repetido".into());
                        }
                    }
                    (
                        *fd,
                        *role,
                        Some([inherited_binder_fd(read)?, inherited_binder_fd(write)?]),
                    )
                }
                _ => return Err("participante Binder inválido".into()),
            };
            if !descriptors.insert(fd.parse::<i32>()?) {
                return Err("descritor Binder repetido".into());
            }
            admitted.push((
                inherited_policy_stream(fd)?,
                binder_fixture_principal(role)?,
                notify,
            ));
        }
        let policy = inherited_policy_stream(policy)?;
        let supervise = move || -> Result<(), Box<dyn std::error::Error>> {
            if let Some((socket, context, serial)) = readiness {
                let endpoint = inherited_policy_stream(socket)?;
                let context = fs::File::from(inherited_binder_fd(context)?);
                let serial = fs::File::from(inherited_binder_fd(serial)?);
                // SAFETY: the supervisor creates private copies, retains their
                // lengths and gives every worker read-only views before guest entry.
                unsafe {
                    if let Some((root, peers, userdata)) = properties {
                        aether::linux::supervise_session_with_display(
                            policy,
                            admitted,
                            (endpoint, context, serial),
                            (root, userdata, activity_launch, no_metrics),
                            peers,
                            display,
                            artd,
                        )?;
                    } else if display.is_some() {
                        return Err("perfil de prontidão sem composição de display".into());
                    } else {
                        aether::linux::supervise_binder_readiness_fixture(
                            policy, admitted, endpoint, context, serial,
                        )?;
                    }
                }
            } else if properties.is_some() {
                return Err("o perfil exige a área serial de propriedades da sessão".into());
            } else if let Some((owner, display)) = display {
                aether::linux::supervise_private_display(policy, admitted, owner, display)?;
            } else {
                aether::linux::supervise_binder_context_fixture(policy, admitted)?;
            }
            Ok(())
        };
        let Some((mut channel, control)) = control else {
            return supervise();
        };
        let shutdown = channel.try_clone()?;
        std::thread::scope(|scope| {
            let observer = scope.spawn(move || -> std::io::Result<()> {
                use std::io::{Read, Write};
                let mut command = [0];
                let result = channel.read_exact(&mut command);
                control.revoke();
                match result {
                    Ok(()) if command == [1] => channel.write_all(&[1]),
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(()),
                    Ok(()) => Err(std::io::ErrorKind::InvalidData.into()),
                    Err(e) => Err(e),
                }
            });
            let status = supervise();
            let _ = shutdown.shutdown(std::net::Shutdown::Both);
            observer
                .join()
                .map_err(|_| "controle de revogação interrompido")??;
            status
        })
    };
    if let Err(error) = run() {
        eprintln!("erro: domínio Binder: {error}");
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn inherited_binder_fd(value: &str) -> Result<std::os::fd::OwnedFd, Box<dyn std::error::Error>> {
    use std::os::fd::FromRawFd;
    let fd: i32 = value.parse()?;
    // SAFETY: F_GETFD validates the supervisor's inherited descriptor.
    if fd < 3 || unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 {
        return Err("canal Binder inválido".into());
    }
    // SAFETY: the fixture supervisor transfers ownership of this private descriptor once.
    Ok(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) })
}

fn open_private_device_root(path: impl AsRef<std::path::Path>) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;

    fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

fn check_hosted_profile(outside: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let excluded: i32 = std::env::var("AETHER_TEST_EXCLUDED")?.parse()?;
    // SAFETY: F_GETFD only queries a descriptor number. It never assumes ownership.
    if unsafe { libc::fcntl(excluded, libc::F_GETFD) } != -1
        || std::io::Error::last_os_error().raw_os_error() != Some(libc::EBADF)
    {
        return Err("unexpected inherited descriptor".into());
    }
    if fs::read(root().join("outside"))? != b"A" {
        return Err("missing bundle resource".into());
    }
    for name in ["outside", "indirect"] {
        if fs::File::open(outside.join(name))
            .err()
            .and_then(|e| e.raw_os_error())
            != Some(libc::EPERM)
        {
            return Err("external file not confined".into());
        }
    }
    let port: u16 = std::env::var("AETHER_TEST_PORT")?.parse()?;
    if std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
        .err()
        .and_then(|e| e.raw_os_error())
        != Some(libc::EPERM)
    {
        return Err("unexpected network result".into());
    }
    eprintln!("hosted sandbox: bundle allowed, direct/link/network EPERM, excluded EBADF");
    Ok(())
}

pub(super) fn inherited_policy_stream(
    value: &str,
) -> Result<std::os::unix::net::UnixStream, Box<dyn std::error::Error>> {
    Ok(inherited_binder_fd(value)?.into())
}

fn publish_projected_art_apex(archive: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let file = Artifact::Apex
        .open(archive, PROJECTED_ART_APEX_DIGEST)
        .map_err(|err| format!("pacote diverge da APEX ART 0004: {err}"))?;
    aether::linux::publish_readonly_file(PROJECTED_ART_APEX.as_bytes(), file)?;
    Ok(())
}

/// Whether the composed role APEX own this path. The reference image must then
/// not provide it: a module never mixes the two builds.
fn projected_role_path(path: &str) -> bool {
    std::env::var_os("AETHER_TEST_ROLE_APEX").is_some()
        && role_apexes().any(|(module, _)| {
            path.strip_prefix("/apex/")
                .and_then(|rest| rest.strip_prefix(module))
                .is_some_and(|rest| rest.starts_with('/'))
        })
}

/// Publishes the verified role containers at /system/apex and returns the
/// inventory rows they add after the ART 0004 row. Without a role set the
/// session keeps the ART-only inventory.
fn publish_role_apexes(system_fs: Option<[u8; 120]>) -> Result<String, Box<dyn std::error::Error>> {
    let Some(listing) = std::env::var_os("AETHER_TEST_ROLE_APEX") else {
        return Ok(String::new());
    };
    let listing = fs::read_to_string(listing)?;
    let rows: Vec<_> = listing.lines().collect();
    if rows.len() != role_apexes().count() {
        return Err("conjunto de APEX de papel incompleto".into());
    }
    let mut inventory = String::new();
    for (row, (module, digest)) in rows.into_iter().zip(role_apexes()) {
        let Some((name, host)) = row.split_once('\t') else {
            return Err("linha inválida na lista de APEX de papel".into());
        };
        if name != module {
            return Err(format!("APEX de papel fora de ordem: {name}").into());
        }
        let file = Artifact::Apex
            .open(std::path::Path::new(host), digest)
            .map_err(|err| format!("contêiner fora da projeção verificada: {module}: {err}"))?;
        let guest = format!("/system/apex/{module}.apex");
        aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
        if let Some(stat) = system_fs {
            aether::linux::publish_filesystem(guest.as_bytes(), stat)?;
        }
        inventory.push_str(&format!("{module}\t352090000\t{guest}\n"));
    }
    Ok(inventory)
}

const SYSTEM_SERVER_CLASSPATH: &str = include_str!("activity-system-server-classpath.lock");
/// The module that answers `SdkExtensions`, in the place r1 gives it. The
/// session sets no extension version, so an app reads zero: no extensions.
const APP_SDKEXT: &str = include_str!("app-sdkext.lock");

fn app_bcp() -> String {
    let jar = APP_SDKEXT
        .trim()
        .split_once(' ')
        .expect("digest and path")
        .1;
    let next = "/apex/com.android.tethering/javalib/framework-connectivity.jar";
    server_bcp().replace(next, &format!("{jar}:{next}"))
}

fn server_bcp() -> String {
    let class_path = SYSTEM_SERVER_CLASSPATH
        .lines()
        .map(|entry| entry.split_once(' ').expect("digest and path").1)
        .collect::<Vec<_>>()
        .join(":");
    format!("{class_path}:{FRAMEWORK_ENTRY}")
}
fn publish_art_service(
    objects: &std::path::Path,
    volume: [u8; 120],
) -> Result<(), Box<dyn std::error::Error>> {
    let object = |digest: &str| objects.join(&digest[..2]).join(digest);
    for (name, digest) in [
        (
            "libartservice.so",
            "a223b9977d3db4a8a046f5d1032a3fa9faea252e10e52d210c65bb6cd2be8a35",
        ),
        (
            "libarttools.so",
            "be63fb838b37cd14395ff6808410486f4861d23e6a233ece06ce1d934fb718ca",
        ),
    ] {
        let file = Artifact::Library.open(&object(digest), digest)?;
        let path = format!("/apex/com.android.art/lib64/{name}");
        aether::linux::publish_readonly_file(path.as_bytes(), file)?;
        aether::linux::publish_filesystem(path.as_bytes(), volume)?;
        aether::linux::publish_file_relro(
            path.as_bytes(),
            process::art_file_relro(digest).ok_or("RELRO do artd ausente")?,
        )?;
    }
    Ok(())
}

// The staging owner keeps the files immutable during the session. Publish
// the descriptor that was hashed, even if the directory entry later changes.
fn verified_classpath_file(path: &std::path::Path, digest: &str) -> std::io::Result<fs::File> {
    Artifact::Classpath
        .open(path, digest)
        .map_err(|err| unpinned_classpath(path, err))
}

fn unpinned_classpath(path: &std::path::Path, err: std::io::Error) -> std::io::Error {
    std::io::Error::new(
        err.kind(),
        format!(
            "classpath fora da referência fixada: {}: {err}",
            path.display()
        ),
    )
}

fn publish_framework_jar(
    staged: &std::path::Path,
    system_fs: [u8; 120],
) -> Result<(), Box<dyn std::error::Error>> {
    let jar = staged.join("framework.jar");
    let jar = verified_classpath_file(
        &jar,
        "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c",
    )?;

    aether::linux::publish_readonly_file(FRAMEWORK_JAR.as_bytes(), jar)?;
    aether::linux::publish_filesystem(FRAMEWORK_JAR.as_bytes(), system_fs)?;
    Ok(())
}

fn publish_framework_probe(artifacts: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let probe = artifacts.join("framework/classes.dex");
    let probe = verified_classpath_file(
        &probe,
        "99d04bbdb7afee83fb0768fcb6f36579d456b112fbeb908f1e0b60c33541b74d",
    )?;
    aether::linux::publish_readonly_file(FRAMEWORK_ENTRY.as_bytes(), probe)?;
    Ok(())
}
// AppSearchModule is in the managed class path. Only its loader decides
// when to load Icing. Publish no native code in the application worker.
fn publish_appsearch() -> Result<(), Box<dyn std::error::Error>> {
    let mount = bionic_resources::decode_filesystem(include_str!("appsearch-fs.txt").trim())?;
    let objects = root().join("essentials/android/store/sha256");
    for row in include_str!("appsearch-native.lock").lines() {
        let mut fields = row.split_whitespace();
        let (Some(digest), Some(size), Some(guest), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("invalid AppSearch manifest".into());
        };
        if !matches!(
            guest.strip_prefix("/apex/com.android.appsearch/lib64/"),
            Some("libc++.so" | "libicing.so" | "libprotobuf-cpp-lite.so")
        ) || projected_role_path(guest)
        {
            return Err("unexpected AppSearch namespace".into());
        }
        let relro = process::art_file_relro(digest).ok_or("missing AppSearch RELRO")?;
        let size = size.parse::<u64>()?;
        let path = objects.join(&digest[..2]).join(digest);
        let file = Artifact::Library
            .open_with(&path, &[digest], size..=size)
            .map_err(|e| {
                format!("AppSearch {guest}: {e} (tests/differential/prepare-appsearch.py)")
            })?;
        if !file.metadata()?.permissions().readonly() {
            return Err("writable AppSearch artifact".into());
        }
        aether::linux::publish_system_image_node(guest.as_bytes(), file, 1000, 1000, 0o644)?;
        aether::linux::publish_filesystem(guest.as_bytes(), mount)?;
        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
    }
    Ok(())
}

// The bytes of the three libraries are checked where they exist: by
// prepare-appsearch.py when it stores them, and by `publish_appsearch` on each
// managed launch. The pins, the admission and the authority need no Android image.
#[test]
fn appsearch_pins_match_the_native_namespace_and_require_managed_authority() {
    let own = root().join("tests/fixtures/elf-abi/build/libaether_abi.so");
    let size = std::fs::metadata(&own).unwrap().len();
    let mut names = Vec::new();
    for row in include_str!("appsearch-native.lock").lines() {
        let fields = row.split_whitespace().collect::<Vec<_>>();
        let [digest, pinned, guest] = fields.as_slice() else {
            panic!("invalid AppSearch manifest")
        };
        let span = process::art_file_relro(digest).unwrap();
        assert!(!span.is_empty());
        assert_eq!((span.start | span.end) % 16384, 0);
        assert!(span.end as u64 <= pinned.parse::<u64>().unwrap().next_multiple_of(16384));
        assert!(!projected_role_path(guest));
        let refused = Artifact::Library
            .open_with(&own, &[digest], size..=size)
            .unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidData);
        let file = std::fs::File::open(&own).unwrap();
        let denied =
            aether::linux::publish_system_image_node(guest.as_bytes(), file, 1000, 1000, 0o644)
                .unwrap_err();
        assert_eq!(denied.kind(), std::io::ErrorKind::PermissionDenied);
        names.push(
            guest
                .strip_prefix("/apex/com.android.appsearch/lib64/")
                .unwrap(),
        );
    }
    assert_eq!(
        names,
        ["libc++.so", "libicing.so", "libprotobuf-cpp-lite.so"]
    );
}

fn publish_system_assets(manifest: &str) -> Result<(), Box<dyn std::error::Error>> {
    publish_system_assets_with(manifest, None, false).map(drop)
}

/// Publish the manifest and verify one more pinned file in the same group, for the caller.
/// With `on_demand` a font is only checked when the guest first opens it (AET-043).
fn publish_system_assets_with(
    manifest: &str,
    also: Option<(std::path::PathBuf, &str)>,
    on_demand: bool,
) -> Result<Option<fs::File>, Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    let mut wanted = Vec::from_iter(also);
    let extra = wanted.len();
    for row in manifest.lines() {
        let mut fields = row.split_whitespace();
        let (Some(digest), Some(size), Some(guest), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("invalid asset manifest".into());
        };
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid asset digest".into());
        }
        let path = root()
            .join("essentials/android/store/sha256")
            .join(&digest[..2])
            .join(digest);
        let size = size.parse::<u64>()?;
        if on_demand && guest.starts_with("/system/fonts/") {
            let file = Artifact::open_unread(&path)?;
            if !file.metadata()?.permissions().readonly() {
                return Err(format!("invalid system asset {guest}").into());
            }
            aether::linux::publish_system_image_unverified(guest.as_bytes(), file, digest, size)?;
            continue;
        }
        wanted.push((path, digest));
        rows.push((guest, size));
    }
    let mut files = Artifact::Asset.open_all(&wanted).into_iter();
    let first = files.by_ref().take(extra).next().transpose()?;
    for ((guest, size), file) in rows.into_iter().zip(files) {
        let file = file?;
        let found = file.metadata()?;
        if found.len() != size || !found.permissions().readonly() {
            return Err(format!("invalid system asset {guest}").into());
        }
        aether::linux::publish_system_image_node(guest.as_bytes(), file, 0, 0, 0o644)?;
    }
    Ok(first)
}

const MAPPER: &str = "/system/lib64/mapper.aether.so";
fn publish_mapper(
    artifacts: &std::path::Path,
    guest: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    const DIGEST: &str = "8a450f3a148bc62b1221e3a988c5d66b9089186a6283bc1a4e94b85f1b29fe90";
    let file = Artifact::Library.open_with(
        &artifacts.join("graphics/mapper.aether.so"),
        &[DIGEST],
        13560..=13560,
    )?;
    aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
    aether::linux::publish_filesystem(
        guest.as_bytes(),
        bionic_resources::filesystem(&artifacts.join("bionic/files"), "/system/lib64/libc++.so")?,
    )?;
    aether::linux::publish_file_relro(
        guest.as_bytes(),
        process::art_file_relro(DIGEST).ok_or("mapper sem RELRO")?,
    )?;
    Ok(())
}

#[path = "hwui_catalog.rs"]
mod hwui_catalog;

fn publish_activity_hwui(
    staged: &std::path::Path,
    snapshot: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let profile = std::path::PathBuf::from(
        std::env::var_os("AETHER_TEST_WINDOW_MANAGER_PROFILE").ok_or("perfil HWUI ausente")?,
    );
    let system = bionic_resources::filesystem(snapshot, "/system/lib64/libbase.so")?;
    let i18n = bionic_resources::filesystem(snapshot, "/apex/com.android.i18n/lib64/libicu.so")?;
    // Only the DT_NEEDED closure, never the server JNI or the whole profile.
    let mut guests = Vec::new();
    let mut wanted = Vec::new();
    for (guest, digest, from_window) in hwui_catalog::selected()? {
        let (file, mount) = if guest == "/apex/com.android.i18n/lib64/libandroidicu.so" {
            (staged.join("libandroidicu.so"), i18n)
        } else {
            let name = guest
                .strip_prefix("/system/lib64/")
                .ok_or("biblioteca HWUI fora do sistema")?;
            let path = if from_window {
                profile.join("system/lib64").join(name)
            } else {
                staged.join(name)
            };
            (path, system)
        };
        guests.push((guest, mount));
        wanted.push((file, digest));
    }
    let files = Artifact::Library.open_all(&wanted);
    for (((guest, mount), file), (_, digest)) in guests.into_iter().zip(files).zip(&wanted) {
        let file = file.map_err(|err| format!("HWUI divergente: {guest}: {err}"))?;
        let relro = process::art_file_relro(digest).ok_or("RELRO de HWUI ausente")?;
        aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
        aether::linux::publish_filesystem(guest.as_bytes(), mount)?;
        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
    }
    Ok(())
}

/// What an installed app may link against: the public list the Core wrote into
/// its snapshot, and the NDK libraries that no framework closure projects.
fn publish_ndk_libraries(
    root: &std::path::Path,
    snapshot: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    const ART: &str = include_str!("../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv");
    const LIST: &str = "/system/etc/public.libraries.txt";
    let system = bionic_resources::filesystem(snapshot, "/system/lib64/libbase.so")?;
    let expected = aether::PUBLIC_LIBRARIES;
    let list = Artifact::Asset.open_with(
        &snapshot.join(&LIST[1..]),
        &[sha256(expected.as_bytes()).as_str()],
        0..=expected.len() as u64,
    )?;
    // nativeloader opens it with O_NOFOLLOW.
    aether::linux::publish_readonly_file_with_owner(LIST.as_bytes(), list, 0, 0)?;
    aether::linux::publish_filesystem(LIST.as_bytes(), system)?;
    for guest in include_str!("ndk-libraries.lock").lines() {
        let digest = ART
            .lines()
            .find(|row| row.split_ascii_whitespace().next_back() == Some(guest))
            .and_then(|row| row.split_ascii_whitespace().next())
            .ok_or("NDK library without a digest")?;
        let name = guest.rsplit('/').next().ok_or("NDK library path")?;
        let file = Artifact::Library
            .open(&root.join("essentials/android/ndk").join(name), digest)
            .map_err(|err| format!("{guest}: {err} (tests/differential/extract-ndk.sh)"))?;
        let relro = process::art_file_relro(digest).ok_or("NDK library without RELRO")?;
        aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
        aether::linux::publish_filesystem(guest.as_bytes(), system)?;
        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
    }
    Ok(())
}

fn publish_connectivity_native(
    artifacts: &std::path::Path,
    staged: &std::path::Path,
    snapshot: &std::path::Path,
    client: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = staged.join("apex.libraries.config.txt");
    let config = Artifact::Asset.open(
        &config,
        "d37921d804080ae5111f77bd82bd900ccef86ad632533bea90ea1d3fb666bd5a",
    )?;
    aether::linux::publish_readonly_file(b"/linkerconfig/apex.libraries.config.txt", config)?;
    let projected = projected_role_path(SERVER_CONNECTIVITY_JAR);
    let mount = if projected && client {
        bionic_resources::filesystem(
            snapshot,
            "/apex/com.android.tethering/javalib/framework-connectivity.jar",
        )?
    } else if projected {
        bionic_resources::filesystem(snapshot, "/apex/com.android.tethering/lib64")?
    } else {
        bionic_resources::decode_filesystem(include_str!("activity-connectivity-fs.txt").trim())?
    };
    let stats = std::env::var_os("AETHER_TEST_NETWORK_STATS").is_some();
    if projected && !client && !stats {
        return Err("tethering requires the NetworkStats profile".into());
    }
    for entry in include_str!("activity-connectivity-native.lock").lines() {
        let (digest, guest) = entry
            .split_once(' ')
            .ok_or("manifesto de conectividade inválido")?;
        let name = guest
            .strip_prefix("/apex/com.android.tethering/lib64/")
            .ok_or("namespace de conectividade inválido")?;
        if client {
            if !matches!(
                name,
                "libframework-connectivity-jni.so" | "libframework-connectivity-tiramisu-jni.so"
            ) {
                continue;
            }
        } else if name == "libframework-connectivity-jni.so" {
            continue;
        }
        let digest = if stats && name == "libservice-connectivity.so" {
            "38c499e8097439be324573d624fbf18f7b35bb683257e551b0b7bf2509a2c47b"
        } else {
            digest
        };
        if !client
            && !stats
            && matches!(
                name,
                "libandroid_net_connectivity_com_android_net_module_util_jni.so"
                    | "libframework-connectivity-tiramisu-jni.so"
            )
        {
            continue;
        }
        // The reference APEX contains byte-identical copies of these system libraries.
        let path = if projected {
            snapshot.join(&guest[1..])
        } else {
            match name {
                "libbase.so" | "libcutils.so" | "libc++.so" => {
                    snapshot.join("system/lib64").join(name)
                }
                "libservice-connectivity.so" if stats => {
                    artifacts.join("probes/network-stats").join(name)
                }
                "libandroid_net_connectivity_com_android_net_module_util_jni.so"
                | "libframework-connectivity-tiramisu-jni.so"
                | "libframework-connectivity-jni.so"
                | "libnetdutils.so"
                | "libnetworkstats.so"
                | "libservice-connectivity.so" => staged.join(name),
                _ => return Err("biblioteca de conectividade fora do perfil".into()),
            }
        };
        let file = Artifact::Library.open(&path, digest).map_err(|err| {
            format!("biblioteca de conectividade fora da referência: {name}: {err}")
        })?;
        let relro = process::art_file_relro(digest).ok_or("RELRO de conectividade ausente")?;
        if projected {
            aether::linux::publish_system_image_node(guest.as_bytes(), file, 1000, 1000, 0o644)?;
        } else {
            aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
        }
        aether::linux::publish_filesystem(guest.as_bytes(), mount)?;
        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
    }
    Ok(())
}

fn publish_conscrypt_jar(
    staged: &std::path::Path,
    system_fs: [u8; 120],
) -> Result<(), Box<dyn std::error::Error>> {
    let conscrypt = staged.join("conscrypt.jar");
    let conscrypt = verified_classpath_file(
        &conscrypt,
        "c498f63443a847805325ff5bdf7f13afb8fc01c089e0c555db5586d471e5d54c",
    )?;
    let guest = CONSCRYPT_JAR.as_bytes();
    aether::linux::publish_readonly_file(guest, conscrypt)?;
    aether::linux::publish_filesystem(guest, system_fs)?;
    Ok(())
}
fn publish_mainline(
    staged: &std::path::Path,
    manifest: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut guests = Vec::new();
    let mut wanted = Vec::new();
    for entry in manifest.lines() {
        let (digest, guest) = entry.split_once(' ').ok_or("entrada Mainline inválida")?;
        if digest == "-" {
            continue; // Validated by the base ART, Conscrypt, or framework profile.
        }
        if projected_role_path(guest) {
            continue; // The verified projection already published its own JAR.
        }
        let name = guest.rsplit('/').next().ok_or("nome de JAR ausente")?;
        guests.push(guest);
        wanted.push((staged.join(name), digest));
    }
    let files = Artifact::Classpath.open_all(&wanted);
    for ((guest, file), (path, _)) in guests.into_iter().zip(files).zip(&wanted) {
        let file = file.map_err(|err| unpinned_classpath(path, err))?;
        aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
    }
    Ok(())
}

/// ICU4J reads its zones only here. Without them `java.time` knows no region.
fn publish_icu_zones(staged: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    for row in include_str!("activity-icu-zoneinfo.lock").lines() {
        let (digest, guest) = row.split_once("  ").ok_or("registro ICU inválido")?;
        let path = staged.join(guest.rsplit('/').next().ok_or("nome ICU ausente")?);
        let file = Artifact::Asset.open(&path, digest)?;
        aether::linux::publish_readonly_file_with_owner(guest.as_bytes(), file, 1000, 1000)?;
    }
    Ok(())
}

fn publish_binder_session_snapshot(
    directory: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    publish_session_with(directory, super::publish_session_snapshot)
}

type SnapshotPublisher = fn(&std::path::Path, &[&str]) -> Result<(), Box<dyn std::error::Error>>;

fn publish_session_with(
    directory: &std::path::Path,
    publish: SnapshotPublisher,
) -> Result<(), Box<dyn std::error::Error>> {
    let mutable = fs::read_to_string(directory.join("mutable-properties.txt"));
    let mutable = match mutable {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let paths: Vec<_> = [READY_AREA, SERIAL_AREA]
        .into_iter()
        .chain(mutable.lines())
        .collect();
    publish(directory, &paths)?;
    for path in paths {
        if !path
            .strip_prefix("/dev/__properties__/")
            .is_some_and(|name| {
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_:-,".contains(&b))
            })
        {
            return Err("contexto de propriedades da sessão inválido".into());
        }
        aether::linux::publish_readonly_file_with_owner(
            path.as_bytes(),
            fs::File::open(directory.join(path.trim_start_matches('/')))?,
            0,
            0,
        )?;
    }
    Ok(())
}

/// The label rules libselinux consults, from the image of the session policy.
fn publish_file_contexts(staged: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    for (path, digest) in [
        (
            "/system/etc/selinux/plat_file_contexts",
            "dfba7e39eae2737ab051638b2220cb68509d6d51cc0c8e7079303da5e4a54555",
        ),
        (
            "/system_ext/etc/selinux/system_ext_file_contexts",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "/vendor/etc/selinux/vendor_file_contexts",
            "df705da6b4a021fd3e7c12d1c2fc27230a70ec12270a17a8375ee701b80065db",
        ),
    ] {
        let host = staged.join(path.rsplit('/').next().unwrap());
        let file = Artifact::Asset
            .open(&host, digest)
            .map_err(|err| format!("rótulos de arquivo divergentes: {path}: {err}"))?;
        aether::linux::publish_package_install_policy(path.as_bytes(), file)?;
    }
    Ok(())
}

fn publish_selinux_projection(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    publish_selinuxfs(root)?;
    for (path, digest) in [
        (
            "/system/etc/selinux/plat_service_contexts",
            "59ed05aad51dc3d792f032532f9f1ab6e3e6cd652ad4f9f54d33d40795d45fc3",
        ),
        (
            "/system_ext/etc/selinux/system_ext_service_contexts",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
    ] {
        let host = root.join(path.trim_start_matches('/'));
        let file = Artifact::Asset
            .open(&host, digest)
            .map_err(|err| format!("snapshot SELinux divergente: {path}: {err}"))?;
        aether::linux::publish_readonly_file(path.as_bytes(), file)?;
    }
    Ok(())
}

fn publish_selinuxfs(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use aether::linux::{publish_filesystem, publish_readonly_file};

    let mount = "/sys/fs/selinux";
    let permissions = "/sys/fs/selinux/class/service_manager/perms";
    let files = [
        (mount, None),
        ("/sys/fs/selinux/class/service_manager", None),
        (permissions, None),
        ("/sys/fs/selinux/status", None),
        ("/sys/fs/selinux/enforce", Some("1")),
        ("/sys/fs/selinux/deny_unknown", Some("1")),
        ("/sys/fs/selinux/mls", Some("1")),
        ("/sys/fs/selinux/class/service_manager/index", Some("100")),
        ("/sys/fs/selinux/class/service_manager/perms/add", Some("1")),
        (
            "/sys/fs/selinux/class/service_manager/perms/find",
            Some("2"),
        ),
        (
            "/sys/fs/selinux/class/service_manager/perms/list",
            Some("3"),
        ),
    ];
    let fs_info =
        bionic_resources::decode_filesystem(fs::read_to_string(root.join("statfs.hex"))?.trim())?;
    if u64::from_le_bytes(fs_info[..8].try_into()?) != 0xf97cff8c {
        return Err("tipo de filesystem SELinux divergente".into());
    }
    let status = root.join("sys/fs/selinux/status");
    let bytes = fs::read(&status)?;
    let fields: Vec<_> = bytes
        .chunks_exact(4)
        .take(5)
        .map(|field| u32::from_le_bytes(field.try_into().unwrap()))
        .collect();
    if bytes.len() != aether::linux::PAGE_SIZE || fields != [1, 0, 1, 0, 1] {
        return Err("página de estado SELinux divergente".into());
    }
    for (path, expected) in files {
        let host = root.join(path.trim_start_matches('/'));
        if let Some(expected) = expected
            && fs::read_to_string(&host)?.trim() != expected
        {
            return Err(format!("snapshot SELinux divergente: {path}").into());
        }
        publish_readonly_file(path.as_bytes(), fs::File::open(host)?)?;
        publish_filesystem(path.as_bytes(), fs_info)?;
    }
    Ok(())
}

/// Select the installed APK metadata supplied by the supervisor. The lab
/// ActivityProbe has its own authenticated fixture digest, distinct from an
/// admitted visual package and from HOME. None of these fields grants Binder.
fn probe_code<'a>(
    installed: Option<&'a std::ffi::OsStr>,
    legacy: Option<&'a std::ffi::OsStr>,
    home: bool,
    activity: bool,
) -> Result<(Option<AdmittedApp>, Option<&'a str>), &'static str> {
    if (home && activity) || (installed.is_some() && legacy.is_some()) {
        return Err("conflicting installed APK profiles");
    }
    let Some(digest) = installed.or(legacy) else {
        return Ok((None, None));
    };
    let digest = digest.to_str().ok_or("invalid installed APK digest")?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("invalid installed APK digest");
    }
    if legacy.is_some() {
        if !activity || AdmittedApp::from_digest(digest).is_some() {
            return Err("unexpected historical ActivityProbe digest");
        }
        return Ok((None, Some(digest)));
    }
    if home {
        return Ok((None, Some(digest)));
    }
    if !activity {
        return Err("installed visual APK without an Activity sequence");
    }
    let app = AdmittedApp::for_process_digest(digest).ok_or("installed visual APK not admitted")?;
    Ok((Some(app), Some(digest)))
}

#[test]
fn installed_probe_selection_preserves_historical_and_pinned_profiles() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let unlisted = OsStr::new("0000000000000000000000000000000000000000000000000000000000000000");
    assert_eq!(probe_code(None, None, false, true), Ok((None, None)));
    assert_eq!(
        probe_code(Some(unlisted), None, true, false),
        Ok((None, unlisted.to_str()))
    );
    assert_eq!(
        probe_code(None, Some(unlisted), false, true),
        Ok((None, unlisted.to_str()))
    );
    assert!(probe_code(Some(unlisted), None, false, true).is_err());
    assert!(probe_code(None, Some(unlisted), true, false).is_err());
    assert!(probe_code(None, Some(unlisted), false, false).is_err());
    assert!(probe_code(Some(unlisted), Some(unlisted), false, true).is_err());
    assert!(probe_code(None, None, true, true).is_err());
    for malformed in [
        OsStr::new(""),
        OsStr::new("xyz"),
        OsStr::from_bytes(&[0xff]),
    ] {
        assert!(probe_code(Some(malformed), None, false, true).is_err());
        assert!(probe_code(None, Some(malformed), false, true).is_err());
    }
    for app in AdmittedApp::all() {
        let digest = OsStr::new(app.digest());
        assert_eq!(
            probe_code(Some(digest), None, false, true),
            Ok((Some(app), Some(app.digest())))
        );
        assert!(probe_code(None, Some(digest), false, true).is_err());
        assert!(probe_code(Some(digest), None, false, false).is_err());
    }
}

fn launch(profile: &str, args: &[String], trace: bool) -> Result<i64, Box<dyn std::error::Error>> {
    // Check the excluded slot before the snapshot opens hundreds of files.
    // A later F_GETFD could observe an unrelated file reusing that number.
    if let Some(outside) = std::env::var_os("AETHER_TEST_OUTSIDE") {
        check_hosted_profile(std::path::Path::new(&outside))?;
    }
    let root = root();
    let artifacts = root.join("essentials");
    let outputs = root.join("target/differential");
    let transport_fd;
    let transport_argv;
    let binder_rpc_args;
    let binder_rpc_argv;
    let binder_granted_fd;
    let activity_env_storage;
    let activity_env;
    let framework_bcp;
    let high_heap = profile == "dex-high-heap";
    // `verify` ao final confere todas as referências do heap antes e depois
    // de cada coleta. Fica fora das medições, porque prolonga as pausas.
    let (args, verify) = match args {
        [rest @ .., last] if high_heap && last == "verify" => (rest, true),
        _ => (args, false),
    };
    let queue_probe = matches!(args, [case, _, mode] if case == "framework" && mode == "queue");
    let binder_probe = matches!(args, [case, _, mode] if case == "framework" && mode == "binder");
    let dispatch_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "dispatch");
    let original_incfs =
        matches!(args, [case, _, mode] if case == "framework" && mode == "assets-original");
    let asset_manager_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "asset-manager");
    let hosted_resources_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "asset-manager-hosted");
    let launch_activity =
        matches!(args, [case, _, mode] if case == "framework" && mode == "launch-activity");
    let installer = launch_activity
        || matches!(args, [case, _, mode] if case == "framework" && mode == "install-activity");
    let signed_digest = if installer {
        if std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD").is_none() {
            return Err("installer needs an admitted shell".into());
        }
        let digest = std::env::var("AETHER_TEST_ACTIVITY_HASH")?;
        if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("invalid Activity Probe digest".into());
        }
        digest
    } else {
        String::new()
    };
    let visual_digest = if launch_activity {
        std::env::var("AETHER_TEST_VISUAL_DIGEST").unwrap_or_default()
    } else {
        signed_digest.clone()
    };
    // Any app of the admission registry, SDK fixture or reviewed row.
    let shell_fixture = AdmittedApp::from_digest(&visual_digest).map(AdmittedApp::file);
    let activity_thread_probe = installer
        || matches!(args, [case, _, mode] if case == "framework" && mode == "activity-thread");
    let home_app = std::env::var_os("AETHER_TEST_HOME_SEQUENCE").is_some();
    let activity_probe = std::env::var_os("AETHER_TEST_PROBE_SEQUENCE").is_some();
    let installed = std::env::var_os("AETHER_TEST_INSTALLED_HASH");
    let legacy = std::env::var_os("AETHER_TEST_ACTIVITY_PROBE_INSTALLED_HASH");
    #[cfg(feature = "keystore")]
    if let Some(fd) = std::env::var_os("AETHER_HOST_INSTALLED_CODE_FD") {
        if !activity_probe
            || home_app
            || legacy.is_some()
            || !activity_thread_probe
            || std::env::var_os("AETHER_HOST_WAIT_FOR_ACTIVITY").as_deref() != Some("1".as_ref())
            || std::env::var_os("AETHER_HOST_CONFINEMENT").is_none()
            || std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD").is_none()
        {
            return Err("unexpected installed code descriptor".into());
        }
        let digest = installed
            .as_deref()
            .and_then(|v| v.to_str())
            .ok_or("missing installed hash")?;
        let code = inherited_binder_fd(fd.to_str().ok_or("invalid installed code descriptor")?)?;
        aether::activity::bind_installed_worker(code.into(), digest)?;
    }
    let (visual, probe_digest) = probe_code(
        installed.as_deref(),
        legacy.as_deref(),
        home_app,
        activity_probe,
    )?;
    let probe_app = home_app || activity_probe;
    if probe_app && std::env::var_os("AETHER_TEST_SYSTEM_UI_SEQUENCE").is_some() {
        return Err("conflicting launch profiles".into());
    }
    let ui_start = std::env::var(if home_app {
        "AETHER_TEST_HOME_SEQUENCE"
    } else if probe_app {
        "AETHER_TEST_PROBE_SEQUENCE"
    } else {
        "AETHER_TEST_SYSTEM_UI_SEQUENCE"
    })
    .ok()
    .map(|s| s.parse::<i64>())
    .transpose()?
    .map(|seq| format!("seq={seq}"));
    if ui_start.is_some()
        && (installer
            || !activity_thread_probe
            || std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD").is_none())
    {
        return Err("expected supervised ActivityThread".into());
    }
    let process_name_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "process-name");
    let server_classes_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "server-classes");
    let server_bootstrap_probe = matches!(args, [case, _, mode] if case == "framework" && matches!(mode.as_str(), "server-bootstrap" | "server-rule-updates"));
    if server_bootstrap_probe && std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD").is_none()
    {
        return Err("SystemServer requer domínio Binder concedido pelo supervisor".into());
    }
    let system_server_launcher = server_bootstrap_probe
        && std::env::var_os("AETHER_TEST_SESSION_PROPERTY_CLIENT_FD").is_some();
    let system_server_jni = if system_server_launcher {
        match std::env::var("AETHER_TEST_NATIVE_SYSTEM_SERVER_JNI").as_deref() {
            Ok("stock") => Some((
                "libandroid_servers-reference.so",
                "88d06f6a8ed0b2c50f835de7ecabf4f7a5832c8e9868cd5a597fd61b4b18b810",
                0xb4000..0xc0000,
            )),
            Ok("selective") => Some((
                "libandroid_servers-selective.so",
                "28a96d52bdf9cf0e1ab3ccd3357fc75282e69951c185eeb42f1ee12863ab9bc5",
                0..0x4000,
            )),
            Ok("hwui-policy") => Some((
                "libandroid_servers-hwui-policy.so",
                "a3b6ce84a92083dd5d65b1b08a115750ce4e7c6ffb21f940741e45b25acd7ce1",
                0..0x4000,
            )),
            Ok("power-stats") => Some((
                "libandroid_servers-power-stats.so",
                "0fc92217d8b1e3cb83bd0e7346f15f3aa2b68e0c29510e3fe56bee8abd97ce60",
                0x4000..0x8000,
            )),
            Ok("istats") => Some((
                "libandroid_servers-istats.so",
                "c48f2e9217beba4f839fcc86ab911911fef16ce58e67bb134d50ef2c9259b8d8",
                0x8000..0xc000,
            )),
            Ok("package-clock") => Some((
                "libandroid_servers-package-clock.so",
                "3195cc0b9baabf7f9b752b4f146b252f592d20ec6e45248fa06c7988e709990f",
                0x6c000..0x74000,
            )),
            Ok("audio-policy") => Some((
                "libandroid_servers-audio-policy.so",
                "dcba48339c8ae35e03d2f757b0f4e1c0a98d725ae7e29895680ca9dc3a4da437",
                0xe8000..0xf4000,
            )),
            Ok("audio-client") => Some((
                "libandroid_servers-audio-client.so",
                "64c69b8a2df520ee78456ff2be191e368d78ec19b93091ef30e8b7169c9e4333",
                0xe4000..0xf4000,
            )),
            Ok("window-manager") => Some((
                "libandroid_servers-package-window-manager-surface-session.so",
                "a035cbc160c7566120e2ae58c3eed8bd5846b417300681ce9a28e7e134665a0e",
                0xe4000..0xf4000,
            )),
            Ok("package-vibrator") => Some((
                "libandroid_servers-package-vibrator.so",
                "4516c5c121f3b081a0b623709a635f72b26182a0adce5b135341e6d5708bd8b1",
                0x6c000..0x74000,
            )),
            Ok("package-hint") => Some((
                "libandroid_servers-package-hint.so",
                "88752c4e7feb857cefc9191fdeb96acd4f23a405b45c6e124e64a04745fd221d",
                0x60000..0x64000,
            )),
            Ok("package-settings") => Some((
                "libandroid_servers-package-settings.so",
                "2769565e1c553e3e63da415767ca082c38ec31610a152919c56ed8bdcb0374fd",
                0x5c000..0x60000,
            )),
            Ok("package-abi") => Some((
                "libandroid_servers-package-abi.so",
                "3818c127695503e7508567b05f160fcc9c03ad68596177b602f68df1b382e8cb",
                0x20000..0x24000,
            )),
            Ok("package-signature") => Some((
                "libandroid_servers-package-signature.so",
                "2d184113c56543e444fbf0a0d14ca00ee9e1da43f464450b8e55db134d790187",
                0x1c000..0x20000,
            )),
            Ok("user-verity") => Some((
                "libandroid_servers-user-verity.so",
                "5ea1debd26f7b0e5904e137a37261e4ea6dbe06c712ee4d3da4f3572c53690a8",
                0x1c000..0x20000,
            )),
            Ok("display-xml") => Some((
                "libandroid_servers-display-xml.so",
                "f6d846c0ed676db21e80ee1188ce7a3a72d907812da4e906c9ecf3929027e021",
                0x1c000..0x20000,
            )),
            Ok("display-device") => Some((
                "libandroid_servers-display-device.so",
                "583e5740cc0c6eba9f5a48fb2257ca80bedd6ef24dac7c2703ec0e03c066fb51",
                0x1c000..0x20000,
            )),
            Ok("display-events") => Some((
                "libandroid_servers-display-events.so",
                "f51ea94e22d79acd1ab9bb886959941bd2e3e65227c291119dcce0147a03fa7c",
                0x18000..0x20000,
            )),
            Ok("display-color") => Some((
                "libandroid_servers-display-color.so",
                "01fe5f9668c53a1ba91a34cae7a7a6bc446ceb6827b594e15f98f72da6bca1e6",
                0x18000..0x1c000,
            )),
            Ok("private-display") => Some((
                "libandroid_servers-private-display.so",
                "040b5abf9c784d8bd4c47bddaeadb3d6ba60290cb16831841dd20a92696a07fe",
                0x14000..0x1c000,
            )),
            Ok("power-bootstrap") => Some((
                "libandroid_servers-power-bootstrap.so",
                "cd7b64f456d2e6bd9cfeab8b67d5c7dd7de1cc5ba3c3feb536f2b07b6386c459",
                0x14000..0x18000,
            )),
            Ok("power-init") => Some((
                "libandroid_servers-power-init.so",
                "1b3be657902c6595a7ecdc42a54795e37e0dfd7597ee6f262c8985af251dfe76",
                0x14000..0x18000,
            )),
            Ok("suspend-blocker") => Some((
                "libandroid_servers-suspend-blocker.so",
                "c3abe5b8e843646fdb1dff2ad329754bff3ec8191c18a0f47972cbdd180d31d0",
                0x14000..0x18000,
            )),
            Ok("incremental") => Some((
                "libandroid_servers-incremental.so",
                "3fd1c4efa3f48322ae81ea7f729f21707be5ab13fdd961e550dc30f099f3dae9",
                0x14000..0x18000,
            )),
            Ok("memory-pressure") => Some((
                "libandroid_servers-memory-pressure.so",
                "2b918c428f18613cae09721351e344b9d0afc4e6b73f29d4f75f84cf09350fc7",
                0x14000..0x18000,
            )),
            Ok("meminfo") => Some((
                "libandroid_servers-meminfo.so",
                "849af1666bcb188fb229de92254c31d1e5be11feaa00a1af1e42b795e572a772",
                0x8000..0x10000,
            )),
            Ok("memtrack") => Some((
                "libandroid_servers-memtrack.so",
                "645de0b4699d74b7a26178d571da561bb2fab42a246613b5418658b7305e9e1f",
                0x8000..0xc000,
            )),
            Err(std::env::VarError::NotPresent) => None,
            _ => return Err("controle de JNI do SystemServer inválido".into()),
        }
    } else {
        None
    };
    let server_window_manager = system_server_jni.as_ref().is_some_and(|(name, _, _)| {
        matches!(
            *name,
            "libandroid_servers-package-window-manager-surface-session.so"
                | "libandroid_servers-audio-client.so"
                | "libandroid_servers-audio-policy.so"
        )
    });
    let window_manager_profile = if server_window_manager {
        Some(std::path::PathBuf::from(
            std::env::var_os("AETHER_TEST_WINDOW_MANAGER_PROFILE")
                .ok_or("perfil WindowManager ausente")?,
        ))
    } else {
        None
    };
    let server_vibrator = system_server_jni.as_ref().is_some_and(|(name, _, _)| {
        matches!(
            *name,
            "libandroid_servers-package-vibrator.so"
                | "libandroid_servers-package-clock.so"
                | "libandroid_servers-package-window-manager-surface-session.so"
                | "libandroid_servers-audio-client.so"
                | "libandroid_servers-audio-policy.so"
        )
    });
    let server_hint = server_vibrator
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-package-hint.so");
    let server_package_settings = server_hint
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-package-settings.so");
    let server_power_init = server_package_settings
        || system_server_jni.as_ref().is_some_and(|(name, _, _)| {
            matches!(
                *name,
                "libandroid_servers-power-init.so"
                    | "libandroid_servers-power-bootstrap.so"
                    | "libandroid_servers-private-display.so"
                    | "libandroid_servers-display-color.so"
                    | "libandroid_servers-display-events.so"
                    | "libandroid_servers-display-device.so"
                    | "libandroid_servers-display-xml.so"
                    | "libandroid_servers-user-verity.so"
                    | "libandroid_servers-package-signature.so"
                    | "libandroid_servers-package-abi.so"
            )
        });
    let server_incremental = server_power_init
        || system_server_jni.as_ref().is_some_and(|(name, _, _)| {
            matches!(
                *name,
                "libandroid_servers-incremental.so" | "libandroid_servers-suspend-blocker.so"
            )
        });
    let server_pressure = server_incremental
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-memory-pressure.so");
    let server_meminfo = server_pressure
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-meminfo.so");
    let server_memtrack = server_meminfo
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-memtrack.so");
    let server_istats = server_memtrack
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-istats.so");
    let server_power_stats = server_istats
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-power-stats.so");
    let server_art_service = server_power_stats
        || system_server_jni
            .as_ref()
            .is_some_and(|(name, _, _)| *name == "libandroid_servers-hwui-policy.so");
    // The process loads the pinned libandroid_runtime.so, which then owns every
    // framework JNI binding it defines (ADR 080, AET-156). The public
    // SystemServer runs the original AndroidRuntime::startReg and a
    // libandroid_servers without runtime copies (I2b). The other SystemServer
    // JNI variants are laboratory controls that still carry those copies, and
    // the shell installer does not load the original: both keep the
    // self-contained libraries, each the single owner in its process.
    let canonical_server = system_server_jni
        .as_ref()
        .is_some_and(|(name, _, _)| *name == "libandroid_servers-audio-policy.so");
    let canonical_runtime = ui_start.is_some() || canonical_server;
    let framework_launcher = activity_thread_probe || process_name_probe || system_server_launcher;
    let asset_manager_probe = asset_manager_probe
        || hosted_resources_probe
        || activity_thread_probe
        || server_bootstrap_probe;
    let crypto_probe = matches!(args, [case, _, mode] if case == "framework" && mode == "crypto");
    let r8_divergence_probe =
        matches!(args, [case, _, mode] if case == "framework" && mode == "r8-divergence");
    // The R8 probe needs the same Binder and Trace JNI as the manifest probe, without the APK.
    let manifest_probe = r8_divergence_probe
        || matches!(args, [case, _, mode] if case == "framework" && mode == "manifest");
    let assets_probe = original_incfs
        || asset_manager_probe
        || manifest_probe
        || matches!(args, [case, _, mode] if case == "framework" && mode == "assets");
    let (dex, class) = match (profile, args) {
        ("dex-high-heap", [argument, ..])
            if cfg!(feature = "runner-diagnostics") && argument == "art-controls" =>
        {
            (
                "/data/local/tmp/aether-diff/m03-art-controls.dex",
                "ArtPhaseControls",
            )
        }
        ("dex-high-heap", [case, ..]) if case == "resolution" => (
            "/data/local/tmp/aether-diff/m03-resolution.dex",
            "ResolutionProbe",
        ),
        ("dex-high-heap", [case, _]) if case == "hidden-api" => (
            "/data/local/tmp/aether-diff/m03-hidden-api.dex",
            "HiddenApiProbe",
        ),
        ("dex-high-heap", [case]) if case == "jni" => {
            ("/data/local/tmp/aether-diff/m04-jni.dex", "JniProbe")
        }
        ("dex-high-heap", [case]) if case == "binder" => {
            ("/data/local/tmp/aether-diff/m05-binder.dex", "BinderProbe")
        }
        ("dex-high-heap", [case, ..]) if case == "framework" => (FRAMEWORK_ENTRY, "FrameworkProbe"),
        ("dex-high-heap", [case, ..]) if case == "properties" => (
            "/data/local/tmp/aether-diff/m05-properties.dex",
            "PropertiesProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "throughput" => (
            "/data/local/tmp/aether-diff/m03-throughput.dex",
            "ArtThroughputProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "references" => (
            "/data/local/tmp/aether-diff/m03-references.dex",
            "HighHeapDexProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "barriers" => (
            "/data/local/tmp/aether-diff/m03-barriers.dex",
            "HighHeapBarrierProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "memory" => (
            "/data/local/tmp/aether-diff/m03-memory.dex",
            "ArtMemoryProbe",
        ),
        _ => ("/data/local/tmp/aether-diff/m03-probe.dex", "DexProbe"),
    };
    let server_permission =
        server_art_service && std::env::var_os("AETHER_TEST_PERMISSION_SERVICE").is_some();
    let server_device_config =
        server_permission && std::env::var_os("AETHER_TEST_DEVICE_CONFIG_SERVICE").is_some();
    let standalone =
        server_bootstrap_probe && std::env::var_os("AETHER_TEST_CONNECTIVITY_SERVICE").is_some();
    let companions = standalone && std::env::var_os("AETHER_TEST_COMPANIONS").is_some();
    let mut standalone_jars = Vec::new();
    if companions {
        standalone_jars.extend(COMPANIONS.iter().map(|row| row.0));
    }
    standalone_jars.push(SERVER_CONNECTIVITY_JAR);
    let standalone_jars = standalone_jars.join(":");
    let mut server_classpath = if companions {
        if !projected_role_path("/apex/com.android.adservices/javalib/service-sdksandbox.jar") {
            return Err("companions require the verified AdServices projection".into());
        }
        // Relative order from the API 35 SYSTEMSERVERCLASSPATH. AdServices
        // comes from the signed role projection, not from the loose JARs.
        [
            SERVER_JAR,
            "/apex/com.android.adservices/javalib/service-adservices.jar",
            "/apex/com.android.adservices/javalib/service-sdksandbox.jar",
            SHARED_SERVICES[0].0,
            SERVER_ART_JAR,
            SERVER_DEVICE_CONFIG_JAR,
            SHARED_SERVICES[1].0,
            SHARED_SERVICES[2].0,
            SHARED_SERVICES[3].0,
            SERVER_PERMISSION_JAR,
        ]
        .join(":")
    } else if server_art_service {
        SERVER_SERVICE_CLASSPATH.to_owned()
    } else {
        SERVER_JAR.to_owned()
    };
    // Keep the relative order of the included jars in SYSTEMSERVERCLASSPATH.
    if server_device_config && !companions {
        server_classpath.push(':');
        server_classpath.push_str(SERVER_DEVICE_CONFIG_JAR);
    }
    if server_permission && !companions {
        server_classpath.push(':');
        server_classpath.push_str(SERVER_PERMISSION_JAR);
    }
    let historical_app = ui_start.is_some() && visual.is_none();
    let boot_class_path = if class == "FrameworkProbe" {
        // SystemServiceRegistry eagerly resolves the same framework wrappers
        // in the child. This is the boot class path, without services.jar.
        framework_bcp = if historical_app {
            format!("-Xbootclasspath:{}:{HISTORICAL_APP_ENTRY}", server_bcp())
        } else if probe_app && visual.is_some() {
            format!("-Xbootclasspath:{}", app_bcp())
        } else if system_server_launcher || ui_start.is_some() {
            format!("-Xbootclasspath:{}", server_bcp())
        } else if activity_thread_probe || server_bootstrap_probe {
            let class_path = ACTIVITY_MAINLINE
                .lines()
                .map(|entry| entry.split_once(' ').expect("hash e JAR").1)
                .collect::<Vec<_>>()
                .join(":");
            let entry = if installer {
                INSTALL_CLIENT
            } else {
                FRAMEWORK_ENTRY
            };
            format!("{BCP}:{FRAMEWORK_JAR}:{CONSCRYPT_JAR}:{class_path}:{entry}")
        } else if asset_manager_probe || crypto_probe {
            format!("{BCP}:{FRAMEWORK_JAR}:{CONSCRYPT_JAR}:{FRAMEWORK_ENTRY}")
        } else if queue_probe
            || assets_probe
            || binder_probe
            || dispatch_probe
            || process_name_probe
            || server_classes_probe
        {
            format!("{BCP}:{FRAMEWORK_JAR}:{FRAMEWORK_ENTRY}")
        } else {
            format!("{BCP}:{FRAMEWORK_JAR}")
        };
        framework_bcp.as_str()
    } else {
        BCP
    };
    let art_entry = if system_server_launcher {
        SYSTEM_SERVER_LAUNCHER
    } else if framework_launcher {
        FRAMEWORK_LAUNCHER
    } else {
        ART_ENTRY
    };
    let install_fd;
    let visual_mode;
    let direct_server = server_bootstrap_probe
        && std::env::var_os("AETHER_TEST_DIRECT_SERVER").as_deref()
            == Some(std::ffi::OsStr::new("1"));
    // AET-170 step 6: a supervised app receives in its ART what r1's
    // nativePostForkChild and applicationInit give it, before any app code.
    // FrameworkProbe is on the boot class path, in the platform domain.
    let specialization = ui_start.as_ref().map(|_| {
        // The historical ActivityProbe, Home and android:ui all target 35.
        // The signed visual admission table supplies the other targets.
        let target = visual.map_or(35, |app| app.target_sdk());
        let disabled = aether::android::runtime::art_disabled_changes(target)
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        (
            format!("target-sdk={target}"),
            format!("art-disabled={disabled}"),
        )
    });
    let verbose = if cfg!(feature = "runner-diagnostics")
        && (server_bootstrap_probe || historical_app)
        && std::env::var_os("AETHER_TEST_OWN_JNI_INVENTORY")
            .as_deref()
            .is_some_and(|value| value == "1")
    {
        "-verbose:gc,image,heap,jni"
    } else {
        "-verbose:gc,image,heap"
    };
    let mut art_argv = vec![
        art_entry,
        "-Xint",
        "-Xusejit:false",
        "-Xnoimage-dex2oat",
        "-Ximage:/data/local/tmp/aether-diff/no-boot.art",
        boot_class_path,
        verbose,
        "-cp",
        if installer { INSTALL_CLIENT } else { dex },
        if installer {
            "InstallActivityProbe"
        } else if direct_server {
            "HeadlessServer"
        } else if historical_app {
            "HistoricalAppProbe"
        } else {
            class
        },
    ];
    // An installed app logs through logd, and may move its standard error.
    if activity_thread_probe && std::env::var_os("AETHER_TEST_INSTALLED_PATH").is_some() {
        let offset = std::env::var("AETHER_LOG_UTC_OFFSET").ok();
        aether::linux::admit_log(offset.and_then(|v| v.parse().ok()).unwrap_or(0));
    } else {
        art_argv.insert(6, "-Xuse-stderr-logger");
    }
    if activity_thread_probe
        && probe_app
        && visual.is_some_and(|app| app.is(VisualFixture::Counter))
        && std::env::var_os("AETHER_TEST_COUNTER_TEXT").as_deref()
            == Some(std::ffi::OsStr::new("1"))
    {
        art_argv.insert(1, "-Daether.counter.text=true");
    }
    if direct_server && verbose == "-verbose:gc,image,heap,jni" {
        art_argv.insert(1, "-Daether.own.debug.memory=true");
    }
    if direct_server
        && std::env::var_os("AETHER_TEST_VISUAL_SERVER").is_some()
        && std::env::var_os("AETHER_TEST_COUNTER_CLICKS").as_deref()
            == Some(std::ffi::OsStr::new("1"))
    {
        art_argv.insert(1, "-Daether.counter.trace=true");
    }
    if system_server_jni.is_some() {
        art_argv.insert(1, "-Djava.library.path=/system/lib64");
    }
    if matches!(profile, "dex" | "dex-high-heap") {
        match args {
            [] => {}
            [case, mode]
                if case == "resolution"
                    && class == "ResolutionProbe"
                    && matches!(mode.as_str(), "linkage" | "missing-class") =>
            {
                art_argv.push(mode);
            }
            // The probe stays in the application domain. The options are the
            // ones an admitted user app receives, one at a time (AET-170).
            [case, mode] if case == "hidden-api" && class == "HiddenApiProbe" => {
                let policy = aether::android::runtime::USER_APP_HIDDEN_API_POLICY;
                art_argv.splice(
                    1..1,
                    match mode.as_str() {
                        "off" => vec![],
                        "policy" => vec![policy],
                        "target-26" => vec![policy, "-Xtarget-sdk-version:26"],
                        "target-28" => vec![policy, "-Xtarget-sdk-version:28"],
                        "target-36" => vec![policy, "-Xtarget-sdk-version:36"],
                        _ => return Err("modo de API oculta inválido".into()),
                    },
                );
            }
            [case] if case == "jni" && class == "JniProbe" => {}
            [case] if case == "binder" && class == "BinderProbe" => {}
            [case, _] if case == "framework" && class == "FrameworkProbe" => {}
            [_, _, _] if queue_probe => art_argv.extend(["queue", FRAMEWORK_QUEUE]),
            [_, _, _] if binder_probe => art_argv.extend(["binder", FRAMEWORK_BINDER]),
            [_, _, _] if dispatch_probe => {
                art_argv.extend(["dispatch", FRAMEWORK_BINDER, FRAMEWORK_QUEUE]);
            }
            [_, _, _] if crypto_probe => art_argv.push("crypto"),
            [_, _, _] if process_name_probe => art_argv.push("process-name"),
            [_, _, _] if server_classes_probe => art_argv.extend(["server-classes", SERVER_JAR]),
            [_, _, _] if server_bootstrap_probe => {
                if canonical_server {
                    let mode = if args[2] == "server-rule-updates" {
                        "server-rule-updates-canonical"
                    } else {
                        "server-bootstrap-canonical"
                    };
                    art_argv.extend([mode, FRAMEWORK_BINDER, server_classpath.as_str()]);
                } else {
                    art_argv.extend([
                        args[2].as_str(),
                        FRAMEWORK_BINDER,
                        FRAMEWORK_ASSET_MANAGER,
                        FRAMEWORK_QUEUE,
                        server_classpath.as_str(),
                    ]);
                }
                if standalone {
                    art_argv.push(&standalone_jars);
                }
            }
            [_, _, _] if installer => {}
            [_, _, _] if activity_thread_probe => {
                if let Some(seq) = &ui_start {
                    art_argv.extend([
                        if home_app {
                            "home-app"
                        } else if probe_app && visual.is_some() {
                            "hello-app"
                        } else if probe_app {
                            "probe-app"
                        } else {
                            "system-ui"
                        },
                        FRAMEWORK_BINDER,
                        FRAMEWORK_ASSET_MANAGER,
                        seq.as_str(),
                    ]);
                    if let Some((target, disabled)) = &specialization {
                        if probe_app {
                            art_argv
                                .insert(1, aether::android::runtime::USER_APP_HIDDEN_API_POLICY);
                        }
                        art_argv.extend([target.as_str(), disabled.as_str()]);
                    }
                } else {
                    art_argv.extend([
                        "activity-thread",
                        FRAMEWORK_BINDER,
                        FRAMEWORK_ASSET_MANAGER,
                        FRAMEWORK_QUEUE,
                    ]);
                }
            }
            [_, _, _] if asset_manager_probe => {
                art_argv.extend([
                    "asset-manager",
                    FRAMEWORK_BINDER,
                    FRAMEWORK_ASSET_MANAGER,
                    ACTIVITY_APK,
                ]);
            }
            [_, _, _] if r8_divergence_probe => {
                art_argv.extend(["r8-divergence", FRAMEWORK_BINDER, FRAMEWORK_ASSET_MANAGER]);
                art_argv.extend(R8_PROBE.iter().map(|(guest, _, _)| *guest));
            }
            [_, _, _] if manifest_probe => {
                art_argv.extend([
                    "manifest",
                    FRAMEWORK_BINDER,
                    FRAMEWORK_ASSET_MANAGER,
                    ACTIVITY_APK,
                ]);
            }
            [_, _, _] if assets_probe => {
                art_argv.extend(["assets", FRAMEWORK_ASSETS, ACTIVITY_APK]);
            }
            [case] if case == "properties" && class == "PropertiesProbe" => {}
            [case, mode]
                if class == "PropertiesProbe" && case == "properties" && mode == "publication" =>
            {
                art_argv.push("publication");
            }
            [argument] if argument == "throw" => art_argv.push("throw"),
            [argument]
                if high_heap
                    && matches!(
                        argument.as_str(),
                        "references" | "barriers" | "memory" | "throughput"
                    ) => {}
            [argument, rest @ ..]
                if class == "ArtPhaseControls"
                    && argument == "art-controls"
                    && (rest.is_empty() || rest == ["reverse"]) =>
            {
                art_argv.extend(rest.iter().map(String::as_str));
            }
            _ => return Err("argumento fora da prova".into()),
        }
        if high_heap {
            // O resumo de GC no encerramento inclui coletas curtas que o log omite.
            art_argv.splice(
                1..1,
                [
                    if verify {
                        "-Xgc:SS,preverify,postverify"
                    } else {
                        "-Xgc:SS"
                    },
                    "-Xms16m",
                    "-Xmx256m",
                    "-XX:DumpGCPerformanceOnShutdown",
                ],
            );
        }
    }
    // The r1 packages signed by the local authority, staged by binder-domain.py.
    let aosp_profile = std::env::var_os("AETHER_TEST_AOSP_PROFILE").map(std::path::PathBuf::from);
    let platform_scan =
        server_bootstrap_probe && std::env::var_os("AETHER_TEST_PLATFORM_SCAN").is_some();
    let system_path;
    let standalone_path;
    let mut binder_env;
    if standalone && !(platform_scan && server_device_config) {
        return Err("standalone connectivity requires the SystemServer profile".into());
    }
    let art_env = if class == "BinderProbe" || platform_scan {
        binder_env = ART_ENV
            .iter()
            .copied()
            .map(|env| {
                if env.starts_with("ANDROID_ROOT=") {
                    if platform_scan {
                        "ANDROID_ROOT=/system"
                    } else {
                        "ANDROID_ROOT=/data/local/tmp/aether-diff/binder-root"
                    }
                } else {
                    env
                }
            })
            .collect::<Vec<_>>();
        if platform_scan {
            binder_env.extend(INIT_ENVIRON);
        }
        if standalone {
            system_path = format!("SYSTEMSERVERCLASSPATH={server_classpath}");
            standalone_path = format!("STANDALONE_SYSTEMSERVER_JARS={standalone_jars}");
            binder_env.extend([system_path.as_str(), standalone_path.as_str()]);
        }
        binder_env.as_slice()
    } else if activity_probe {
        // An app inherits the environment of init through the zygote. Its
        // nativeloader reads the public library list under ANDROID_ROOT.
        binder_env = [ART_ENV, INIT_ENVIRON].concat();
        for env in &mut binder_env {
            if visual.is_some() && env.starts_with("ANDROID_ROOT=") {
                *env = "ANDROID_ROOT=/system";
            }
        }
        binder_env.as_slice()
    } else {
        ART_ENV
    };
    let artd_env;
    let artd_bcp;
    let dex2oat_bcp;
    let property_argv;
    let (entry, path, argv, env) = match profile {
        "namespace" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            bionic_resources::publish_snapshot(&outputs.join("namespace/files"))?;
            (
                NAMESPACE_ENTRY,
                root.join("tests/fixtures/linker-namespace/build/linker-namespace"),
                &[NAMESPACE_ENTRY][..],
                &[][..],
            )
        }
        "dex" | "dex-high-heap" => {
            let snapshot = if high_heap {
                "art/high-heap-apex/files"
            } else {
                "art/files"
            };
            let snapshot = match std::env::var_os("AETHER_TEST_ANDROID_SNAPSHOT") {
                Some(directory) if high_heap => std::path::PathBuf::from(directory),
                _ => artifacts.join(snapshot),
            };
            if (class == "BinderProbe" || activity_thread_probe || server_bootstrap_probe)
                && let Some(fd) = std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD")
            {
                let fd = fd.into_string().map_err(|_| "descritor Binder inválido")?;
                aether::stages::timed("worker.session_snapshot", || {
                    publish_binder_session_snapshot(&snapshot)
                })
                    .map_err(|err| format!("Binder snapshot: {err}"))?;
                if server_bootstrap_probe
                    && let Some(archive) = std::env::var_os("AETHER_TEST_PROJECTED_APEX")
                {
                    publish_projected_art_apex(std::path::Path::new(&archive))?;
                    // This is the preinstalled archive on /system, not the active APEX mount.
                    let system_fs =
                        bionic_resources::filesystem(&snapshot, "/system/lib64/libbase.so")?;
                    aether::linux::publish_filesystem(PROJECTED_ART_APEX.as_bytes(), system_fs)?;
                    publish_role_apexes(Some(system_fs))?;
                }
                if let Some(fd) = std::env::var_os("AETHER_TEST_SESSION_PROPERTY_CLIENT_FD") {
                    let fd = fd
                        .into_string()
                        .map_err(|_| "descritor de propriedades inválido")?;
                    aether::linux::attach_session_property_client_fixture(
                        inherited_policy_stream(&fd)?,
                    )?;
                }
                aether::linux::admit_binder_remote_fixture(
                    inherited_policy_stream(&fd)?,
                    if server_bootstrap_probe {
                        aether::linux::BinderFixturePrincipal::SystemServer
                    } else if home_app {
                        aether::linux::BinderFixturePrincipal::HomeProbe
                    } else if let Some(app) = visual.filter(|_| probe_app) {
                        aether::linux::BinderFixturePrincipal::VisualProbe(app)
                    } else if probe_app {
                        aether::linux::BinderFixturePrincipal::ActivityProbe
                    } else if ui_start.is_some() {
                        aether::linux::BinderFixturePrincipal::SystemUi
                    } else {
                        aether::linux::BinderFixturePrincipal::Shell
                    },
                )?;
                if server_bootstrap_probe
                    && let Some(root) = std::env::var_os("AETHER_TEST_USER_STORE")
                {
                    use aether::linux::verity::IntegrityEnvironment;
                    use std::io::Write;
                    use std::os::unix::fs::OpenOptionsExt;
                    let root = std::path::Path::new(&root);
                    let dir = |path: std::path::PathBuf| {
                        fs::OpenOptions::new()
                            .read(true)
                            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                            .open(path)
                    };
                    let anchor = dir(root.join("anchor"))?;
                    let objects = dir(root.join("objects"))?;
                    let env = if std::env::var_os("AETHER_TEST_REOPEN_USERS").is_some() {
                        let id = fs::read(root.join("identity"))?
                            .try_into()
                            .map_err(|_| "invalid environment identity")?;
                        IntegrityEnvironment::open(anchor, objects, id)?
                    } else {
                        let store = IntegrityEnvironment::create(anchor, objects)?;
                        let mut id = fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .mode(0o600)
                            .open(root.join("identity"))?;
                        id.write_all(&store.identity())?;
                        id.sync_all()?;
                        dir(root.to_path_buf())?.sync_all()?;
                        store
                    };
                    aether::linux::grant_private_user_records(
                        dir(snapshot.join("data/system/users"))?,
                        env,
                    )?;
                }
                if server_permission {
                    use std::io::Read;
                    use std::os::unix::fs::OpenOptionsExt;
                    for (path, digest) in [
                        (
                            if platform_scan {
                                "/system/etc/selinux/plat_mac_permissions.xml"
                            } else {
                                "/data/local/tmp/aether-diff/art-root/etc/selinux/plat_mac_permissions.xml"
                            },
                            if aosp_profile.is_some() {
                                "0d8ff3383e2791b17c41e34e1b436d26ade495bde9448e520eb54295e7957dc0"
                            } else {
                                "2fd5ca8e7157079fed9bd3595c83918c71017edfb8d08d765727e86fead78bc3"
                            },
                        ),
                        (
                            "/system_ext/etc/selinux/system_ext_mac_permissions.xml",
                            "9fc6e3bc49b67055ec3e2059f5fce7c7e5b72069697d82f963aec4dd2d61fcf0",
                        ),
                        (
                            "/vendor/etc/selinux/vendor_mac_permissions.xml",
                            "5dd587b84d7db230355c039d84f381367af4338725a21e9a7c71c2baeb582c44",
                        ),
                    ] {
                        let host = match &aosp_profile {
                            Some(profile) if path.starts_with("/system/") => {
                                profile.join(path.trim_start_matches('/'))
                            }
                            _ => std::path::Path::new(&args[1])
                                .join(path.rsplit('/').next().unwrap()),
                        };
                        let file = fs::OpenOptions::new()
                            .read(true)
                            .custom_flags(libc::O_NOFOLLOW)
                            .open(host)?;
                        let mut bytes = Vec::new();
                        (&file).take(65537).read_to_end(&mut bytes)?;
                        if bytes.len() > 65536 || sha256(&bytes) != digest {
                            return Err("política MAC divergente".into());
                        }
                        aether::linux::publish_package_install_policy(path.as_bytes(), file)?;
                    }
                }
                if server_bootstrap_probe
                    && std::env::var_os("AETHER_TEST_DISPLAY_STORAGE").is_some()
                {
                    if std::env::var_os("AETHER_TEST_PACKAGE_STORAGE").is_some() {
                        publish_selinuxfs(&artifacts.join("android/uapi/selinux-projection"))?;
                        publish_file_contexts(std::path::Path::new(&args[1]))?;
                        aether::linux::grant_private_package_state()?;
                    } else {
                        aether::linux::grant_private_display_state()?;
                    }
                }
                if server_bootstrap_probe
                    && let Some(root) = std::env::var_os("AETHER_TEST_DATA_VOLUME")
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    let root = fs::OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                        .open(root)?;
                    aether::linux::grant_data_volume(root)?;
                    if std::env::var_os("AETHER_TEST_RECOVERY_INDEX").as_deref()
                        == Some(std::ffi::OsStr::new("1"))
                    {
                        aether::linux::grant_recovery_index()?;
                    }
                }
                if let Some(boot) = std::env::var_os("AETHER_TEST_BOOT_ID") {
                    aether::linux::grant_shared_memory(fs::File::open(boot)?)?;
                }
                if server_bootstrap_probe
                    && let Some(root) = std::env::var_os("AETHER_TEST_DEVICE_ROOT")
                {
                    aether::linux::grant_private_device_root(open_private_device_root(root)?)?;
                    aether::linux::grant_eventhub_power()?;
                }
                for path in [
                    "/data/misc/apexdata/com.android.permission",
                    "/data/misc_de/0/apexdata/com.android.permission",
                    "/data/misc/critical-events",
                    "/data/rollback",
                    "/data/rollback-history",
                    "/data/rollback-observer",
                ] {
                    use std::os::unix::fs::OpenOptionsExt;
                    let directory = snapshot.join(&path[1..]);
                    if server_bootstrap_probe && directory.try_exists()? {
                        let directory = fs::OpenOptions::new()
                            .read(true)
                            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                            .open(directory)?;
                        aether::linux::grant_private_server_state(path.as_bytes(), directory)?;
                    }
                }
                if server_bootstrap_probe
                    && std::env::var_os("AETHER_TEST_COMPILER_PROPERTIES").is_some()
                {
                    use std::os::unix::fs::{FileExt, OpenOptionsExt};
                    let file = fs::OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_NOFOLLOW)
                        .open(std::path::Path::new(&args[1]).join("exported_pm_prop"))?;
                    let mut bytes = vec![0; 128 * 1024];
                    file.read_exact_at(&mut bytes, 0)?;
                    if file.metadata()?.len() != bytes.len() as u64
                        || sha256(&bytes)
                            != "3806f0dbc75dfc6813579a9e0bd99153dd47957df32fc8d37d9eea9bb0e49b7d"
                    {
                        return Err("área de propriedades do PackageManager divergente".into());
                    }
                    aether::linux::publish_package_manager_properties(file)?;
                }
                if server_bootstrap_probe && snapshot.join("data/system/ifw").try_exists()? {
                    use std::os::unix::fs::OpenOptionsExt;
                    let directory = snapshot.join("data/system/ifw");
                    let rules = fs::OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
                        .open(&directory)?;
                    let file = fs::OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_NOFOLLOW)
                        .open(directory.join("aether.xml"))?;
                    use std::os::unix::fs::FileExt;
                    let expected = include_bytes!("../fixtures/system-server/intent-firewall.xml");
                    let mut bytes = vec![0; expected.len()];
                    file.read_exact_at(&mut bytes, 0)?;
                    if file.metadata()?.len() != bytes.len() as u64 || bytes != expected {
                        return Err("conteúdo fora da fixture privada de regras".into());
                    }
                    aether::linux::publish_private_system_directory(
                        b"/data/system/ifw",
                        rules,
                        vec![(b"aether.xml".to_vec(), file)],
                    )?;
                }
            } else if asset_manager_probe {
                let properties: Vec<_> = FRAMEWORK_PROPERTIES
                    .lines()
                    .map(|line| line.split_once(' ').expect("digest e propriedade"))
                    .collect();
                let owned_paths: Vec<_> = properties.iter().map(|(_, path)| *path).collect();
                bionic_resources::publish_snapshot_except(&snapshot, &owned_paths)?;
                for (digest, guest) in properties {
                    let file = snapshot.join(guest.trim_start_matches('/'));
                    if sha256(&fs::read(&file)?) != digest {
                        return Err(format!(
                            "área de propriedades fora da referência fixada: {guest}"
                        )
                        .into());
                    }
                    // Read-only Android property areas retain their reference owner.
                    aether::linux::publish_readonly_file_with_owner(
                        guest.as_bytes(),
                        fs::File::open(file)?,
                        0,
                        0,
                    )?;
                }
            } else {
                bionic_resources::publish_snapshot(&snapshot)?;
            }
            if matches!(
                class,
                "ResolutionProbe"
                    | "HiddenApiProbe"
                    | "JniProbe"
                    | "BinderProbe"
                    | "PropertiesProbe"
            ) {
                let managed = artifacts.join("probes/managed");
                let fixture = match class {
                    "JniProbe" => "jni",
                    "BinderProbe" => "binder",
                    "PropertiesProbe" => "properties",
                    "HiddenApiProbe" => "hidden-api",
                    _ => "resolution",
                };
                let directory = managed.join(fixture);
                if !matches!(class, "ResolutionProbe" | "HiddenApiProbe") {
                    bionic_resources::publish_snapshot(&directory.join("files"))?;
                }
                aether::linux::publish_readonly_file(
                    dex.as_bytes(),
                    fs::File::open(directory.join("classes.dex"))?,
                )?;
            }
            if class == "ArtPhaseControls" {
                aether::linux::publish_readonly_file(
                    dex.as_bytes(),
                    fs::File::open(artifacts.join("art/phase-controls/classes.dex"))?,
                )?;
            }
            if class == "FrameworkProbe" {
                let system_fs =
                    bionic_resources::filesystem(&snapshot, "/system/lib64/libbase.so")?;
                aether::stages::timed("worker.framework_jar", || {
                    publish_framework_jar(std::path::Path::new(&args[1]), system_fs)
                })
                .map_err(|err| format!("framework jar: {err}"))?;
                // The shell has its own pinned InstallActivityProbe entry in both
                // class paths. It never loads FrameworkProbe.
                if direct_server {
                    let visual = std::env::var_os("AETHER_TEST_VISUAL_SERVER").is_some();
                    let path = artifacts.join(if visual {
                        "framework/visual-v2/classes.dex"
                    } else {
                        "framework/direct/classes.dex"
                    });
                    const SERVER: &str =
                        "885eabbd20b3933baaf1fdfcce19761334ee6ea330cfdf305e33b3e283930e68";
                    let pins: &[&str] = if visual || canonical_server {
                        &[SERVER]
                    } else {
                        &[
                            SERVER,
                            "d83cfc0cf08c5050b5f0d5237db1bb29db0e02e2a2637537a9d6dc39a7e2f4d4",
                            "be914adbce47ac8bfd88768f84928945ead067a656f4481e069376a5c87e38fe",
                            "c83291809c8b33a39dc7e331ab501abdd9efd9a048932cf1f828090d0e31ce24",
                            "8cc8a4df3d18f06339cc8af50923f6871957f8013f126878afbce3e1f4c95306",
                            "8b96574a4c34df477ca5a5f073dd24356a366be6e41fa0fa61e98504f6f936eb",
                        ]
                    };
                    let probe = Artifact::Classpath
                        .open_with(&path, pins, 0..=u64::MAX)
                        .map_err(|err| {
                            format!(
                                "classpath fora da referência fixada: {}: {err}",
                                path.display()
                            )
                        })?;
                    aether::linux::publish_readonly_file(FRAMEWORK_ENTRY.as_bytes(), probe)?;
                } else if probe_app && visual.is_some() {
                    let probe = verified_classpath_file(
                        &artifacts.join("framework/visual-worker-v11/classes.dex"),
                        "6495fad64d88cfa3d8c8e7c29194c15d14dfc62b8d67fcb3955100665097a195",
                    )?;
                    aether::linux::publish_readonly_file(FRAMEWORK_ENTRY.as_bytes(), probe)?;
                } else if !installer {
                    publish_framework_probe(&artifacts)?;
                    if historical_app {
                        let probe = verified_classpath_file(
                            &artifacts.join("framework/app-specialization/classes.dex"),
                            "5643b9f102c6aedfd2185120b877c21b43b34f23e084c70ff1a0d816435f9f56",
                        )?;
                        aether::linux::publish_readonly_file(
                            HISTORICAL_APP_ENTRY.as_bytes(),
                            probe,
                        )?;
                    }
                }
                if (standalone && !canonical_server) || probe_app {
                    let (library, digest) = if canonical_runtime {
                        runtime_integration(aether::android::runtime::CLASS_LOADER)
                    } else {
                        (
                            artifacts.join("framework/libaether_classloader.so"),
                            "3b8deb8b2c8b19e73ce6dcecae9053e1dd5bc131921f8a823637f50088f6599f",
                        )
                    };
                    let verified = Artifact::Library
                        .open(&library, digest)
                        .map_err(|err| format!("ClassLoaderFactory JNI: {err}"))?;
                    let guest = b"/system/lib64/libaether_classloader.so";
                    let relro = process::art_file_relro(digest)
                        .ok_or("RELRO de ClassLoaderFactory ausente")?;
                    aether::linux::publish_readonly_file(guest, verified)?;
                    aether::linux::publish_filesystem(guest, system_fs)?;
                    aether::linux::publish_file_relro(guest, relro)?;
                }
                if companions {
                    let art_fs = bionic_resources::filesystem(
                        &snapshot,
                        "/apex/com.android.art/lib64/libart.so",
                    )?;
                    publish_art_service(&root.join("essentials/android/store/sha256"), art_fs)?;
                }
                if probe_app {
                    let package = if home_app {
                        "dev.aether.home"
                    } else if let Some(app) = visual {
                        app.package()
                    } else {
                        "dev.aether.activityprobe"
                    };
                    for (parent, key) in [
                        ("user", "AETHER_TEST_PROBE_DATA"),
                        ("user_de", "AETHER_TEST_PROBE_DEVICE_DATA"),
                    ] {
                        if home_app && parent == "user" {
                            continue;
                        }
                        for name in ["cache", "code_cache"] {
                            let cache = if std::env::var_os("AETHER_TEST_OUTSIDE").is_some() {
                                let fd = std::env::var(format!("{key}_{name}"))?;
                                let cache = fs::File::from(inherited_binder_fd(&fd)?);
                                if !cache.metadata()?.is_dir() {
                                    return Err("invalid cache".into());
                                }
                                cache
                            } else {
                                let data = std::path::PathBuf::from(
                                    std::env::var_os(key).ok_or("missing probe directory")?,
                                );
                                open_private_device_root(data.join(name))?
                            };
                            aether::linux::publish_probe_cache(
                                cache,
                                format!("/data/{parent}/0/{package}/{name}").as_bytes(),
                            )
                            .map_err(|e| format!("probe {parent}/{name}: {e}"))?;
                        }
                    }
                    // The app's own private directories, under its credentials.
                    // The Core binds them by path. The outside profile has
                    // only inherited caches and keeps that narrower grant.
                    if !home_app && std::env::var_os("AETHER_TEST_OUTSIDE").is_none() {
                        let directory =
                            |key: &str| -> Result<fs::File, Box<dyn std::error::Error>> {
                                let path =
                                    std::env::var_os(key).ok_or("missing probe directory")?;
                                Ok(open_private_device_root(path)?)
                            };
                        let data_fs = data_filesystem()?;
                        aether::linux::grant_app_data(
                            directory("AETHER_TEST_PROBE_DATA")?,
                            directory("AETHER_TEST_PROBE_DEVICE_DATA")?,
                            data_fs,
                        )
                        .map_err(|e| format!("app data: {e}"))?;
                        if let Some(storage) = std::env::var_os("AETHER_APP_STORAGE") {
                            // FUSE_SUPER_MAGIC, over the space of the volume.
                            let mut fuse = data_fs;
                            fuse[..8].copy_from_slice(&0x6573_5546_u64.to_le_bytes());
                            let later = std::env::var("AETHER_APP_STORAGE_LATER_FD")
                                .ok()
                                .map(|fd| inherited_binder_fd(&fd))
                                .transpose()?;
                            aether::linux::grant_shared_storage(
                                std::path::Path::new(&storage),
                                std::env::var_os("AETHER_APP_ALL_FILES").is_some(),
                                later,
                                fuse,
                            )
                            .map_err(|e| format!("shared storage: {e}"))?;
                        }
                    }
                    let driver = root.join("essentials/graphics/libGLES.so");
                    let hash = "4d7825e6f138e48cadb958fd38034178c6dc476c9d44ade0d688a729c9002633";
                    let library = Artifact::Library.open(&driver, hash)?;
                    let path = b"/vendor/lib64/egl/libGLES.so";
                    aether::linux::publish_readonly_file(path, library)?;
                    aether::linux::publish_filesystem(path, system_fs)?;
                    aether::linux::publish_file_relro(
                        path,
                        process::art_file_relro(hash).ok_or("missing driver RELRO")?,
                    )?;
                    aether::linux::grant_probe_display(inherited_policy_stream(&std::env::var(
                        "AETHER_TEST_EGL_FD",
                    )?)?)?;
                    if let Ok(channel) = std::env::var("AETHER_APP_NETWORK_FD") {
                        aether::linux::grant_network(inherited_policy_stream(&channel)?);
                    }
                    if let Ok(channel) = std::env::var("AETHER_APP_PACKAGES_FD") {
                        aether::linux::grant_neighbor_code(inherited_policy_stream(&channel)?);
                    }
                    let guest = std::env::var("AETHER_TEST_INSTALLED_PATH")?;
                    let hash = probe_digest.ok_or("missing installed APK digest")?;
                    if !guest.starts_with("/data/app/~~")
                        || !guest.ends_with("/base.apk")
                        || guest.contains("..")
                        || !guest.contains(&format!("/{package}-"))
                    {
                        return Err("unexpected installed APK".into());
                    }
                    // `admit_package_code` checks the whole file before any use.
                    let apk = Artifact::open_unread(&snapshot.join("installed.apk"))?;
                    // The other APKs of the same app, each by its own digest.
                    let listed = std::env::var("AETHER_TEST_INSTALLED_SPLITS").unwrap_or_default();
                    let mut splits = Vec::new();
                    for row in listed.split(',').filter(|row| !row.is_empty()) {
                        let (name, digest) = row.split_once('=').ok_or("installed split")?;
                        let name = format!("split_{name}.apk");
                        if name.contains('/') {
                            return Err("unexpected installed split".into());
                        }
                        let copy = snapshot.join(aether::INSTALLED_SPLITS).join(&name);
                        splits.push((name, digest, Artifact::open_unread(&copy)?));
                    }
                    // Native code of the admitted APK, before the linker or any guest code.
                    let admission = std::time::Instant::now();
                    let images = aether::stages::timed("worker.native_code", || {
                        let mut apks = vec![(&apk, hash)];
                        apks.extend(splits.iter().map(|(_, digest, file)| (file, *digest)));
                        aether::linux::admit_package_code(&apks)
                    })?;
                    if !images.is_empty() {
                        eprintln!(
                            "native code: {} images admitted in {} us",
                            images.len(),
                            admission.elapsed().as_micros()
                        );
                    }
                    // The installer copies must still be the entries of that APK.
                    let copies = snapshot.join(aether::INSTALLED_LIBRARIES);
                    if !images.is_empty() {
                        let directory = guest
                            .strip_suffix("base.apk")
                            .ok_or("unexpected installed APK")?;
                        // The linker drops a search path it cannot open.
                        for name in ["lib", "lib/arm64"] {
                            let path = format!("{directory}{name}");
                            aether::linux::publish_system_image_node(
                                path.as_bytes(),
                                fs::File::open(&copies)?,
                                1000,
                                1000,
                                0o755,
                            )?;
                            aether::linux::publish_filesystem(path.as_bytes(), system_fs)?;
                        }
                        for entry in fs::read_dir(&copies)? {
                            let name = entry?.file_name();
                            let name = name.to_str().ok_or("installed library name")?;
                            let path = format!("lib/arm64-v8a/{name}");
                            let digest = images
                                .iter()
                                .find(|(entry, _)| entry.as_deref() == Some(&path))
                                .map(|(_, digest)| digest)
                                .ok_or("installed library outside the APK")?;
                            let file = Artifact::Library.open(&copies.join(name), digest)?;
                            let path = format!("{directory}lib/arm64/{name}");
                            aether::linux::publish_system_image_node(
                                path.as_bytes(),
                                file,
                                1000,
                                1000,
                                0o755,
                            )?;
                            aether::linux::publish_filesystem(path.as_bytes(), system_fs)?;
                            aether::linux::publish_library_code(path.as_bytes(), digest);
                        }
                    }
                    aether::linux::publish_system_image_node(
                        guest.as_bytes(),
                        apk,
                        1000,
                        1000,
                        0o644,
                    )?;
                    aether::linux::publish_filesystem(guest.as_bytes(), system_fs)?;
                    for (name, _, file) in splits {
                        let path = guest.replace("/base.apk", &format!("/{name}"));
                        let path = path.as_bytes();
                        aether::linux::publish_system_image_node(path, file, 1000, 1000, 0o644)?;
                        aether::linux::publish_filesystem(path, system_fs)?;
                    }
                }
                if framework_launcher {
                    let (guest, name, digest) = if system_server_launcher {
                        if std::env::var_os("AETHER_TEST_PROCESS_CPUSET").is_some() {
                            (
                                SYSTEM_SERVER_PROCESS,
                                "libaether_system_server_process_cpuset.so",
                                "ff1042491009bc9ef14f7b5fa1d36b7386baccf1de5f545ccc2e7dbcd68cafbf",
                            )
                        } else {
                            (
                                SYSTEM_SERVER_PROCESS,
                                "libaether_system_server_process.so",
                                "9a517e4cae846ba499c5ace1711d4bfd902fc995fd0c677369c380f2a1213aa1",
                            )
                        }
                    } else {
                        (
                            FRAMEWORK_PROCESS,
                            "libaether_framework_process.so",
                            "c11a786c1634bf3efb93e12f19c8f70ef634e7925aa949e98789543b1ed6e54e",
                        )
                    };
                    let process_jni = artifacts.join("framework").join(name);
                    let verified = Artifact::Library
                        .open(&process_jni, digest)
                        .map_err(|err| format!("JNI de nome do processo: {err}"))?;
                    let relro =
                        process::art_file_relro(digest).ok_or("RELRO de Process ausente")?;
                    let guest = guest.as_bytes();
                    aether::linux::publish_readonly_file(guest, verified)?;
                    aether::linux::publish_filesystem(guest, system_fs)?;
                    aether::linux::publish_file_relro(guest, relro)?;
                }
                if activity_thread_probe || server_bootstrap_probe {
                    let staged = std::path::Path::new(&args[1]);
                    let manifest = if system_server_launcher || ui_start.is_some() {
                        SYSTEM_SERVER_CLASSPATH
                    } else {
                        ACTIVITY_MAINLINE
                    };
                    aether::stages::timed("worker.mainline", || publish_mainline(staged, manifest))?;
                    if probe_app && visual.is_some() {
                        publish_mainline(&root.join("essentials/android/modules"), APP_SDKEXT)?;
                        publish_icu_zones(staged)?;
                    }
                }
                if installer || server_classes_probe || server_bootstrap_probe {
                    let staged = std::path::Path::new(&args[1]);
                    // Only install() loads PackageManagerShellCommand's receiver.
                    // Reopening an installed app uses the framework Binder APIs.
                    if !launch_activity {
                        let services = staged.join("services.jar");
                        let services = verified_classpath_file(
                            &services,
                            "3ba7e6040ba7db37e4c2be01c398326b053ce7dd3e99eca6ed535e422c611eda",
                        )?;
                        let guest = SERVER_JAR.as_bytes();
                        aether::linux::publish_readonly_file(guest, services)?;
                        aether::linux::publish_filesystem(guest, system_fs)?;
                    }
                    if server_art_service {
                        let service_art = staged.join("service-art.jar");
                        let service_art = verified_classpath_file(
                            &service_art,
                            "c22380b6666d6b1eaea44ab086b107fb827eaa91f578142221f5c8e607d768be",
                        )?;
                        aether::linux::publish_readonly_file(
                            SERVER_ART_JAR.as_bytes(),
                            service_art,
                        )?;
                    }
                    if server_device_config {
                        let path = staged.join("service-configinfrastructure.jar");
                        let file = verified_classpath_file(&path, SERVER_DEVICE_CONFIG_SHA256)?;
                        aether::linux::publish_readonly_file(
                            SERVER_DEVICE_CONFIG_JAR.as_bytes(),
                            file,
                        )?;
                    }
                    if standalone {
                        publish_connectivity_native(&artifacts, staged, &snapshot, false)?;
                    }
                    if direct_server && std::env::var_os("AETHER_TEST_VISUAL_SERVER").is_some() {
                        publish_system_assets(include_str!("keyboard-assets.lock"))
                            .map_err(|err| format!("keyboard: {err}"))?;
                    }
                    if companions {
                        publish_system_assets(include_str!("font-assets.lock"))
                            .map_err(|err| format!("fonts: {err}"))?;
                        publish_appsearch()?;
                        if server_bootstrap_probe
                            && std::env::var_os("AETHER_TEST_DATA_VOLUME").is_some()
                        {
                            aether::linux::grant_search_index()?;
                        }
                        for &(guest, digest, size) in COMPANIONS.iter().chain(SHARED_SERVICES) {
                            let name = guest.rsplit('/').next().unwrap();
                            let file = Artifact::Classpath
                                .open_with(&staged.join(name), &[digest], size..=size)
                                .map_err(|err| {
                                    format!("unverified system server jar: {guest}: {err}")
                                })?;
                            aether::linux::publish_readonly_file(guest.as_bytes(), file)?;
                        }
                    }
                    if standalone && !projected_role_path(SERVER_CONNECTIVITY_JAR) {
                        let jar = Artifact::Classpath.open_with(
                            &staged.join("service-connectivity.jar"),
                            &[SERVER_CONNECTIVITY_SHA256],
                            0..=1_761_269,
                        )?;
                        aether::linux::publish_readonly_file(
                            SERVER_CONNECTIVITY_JAR.as_bytes(),
                            jar,
                        )?;
                    }
                    if server_permission && !projected_role_path(SERVER_PERMISSION_JAR) {
                        let file = staged.join("service-permission.jar");
                        let file = Artifact::Classpath.open(
                            &file,
                            "08631e5881cb1e1c9794248af88d6acb002de82a4498553b3b1337fb2d6e8057",
                        )?;
                        aether::linux::publish_readonly_file(
                            SERVER_PERMISSION_JAR.as_bytes(),
                            file,
                        )?;
                    }
                    if let Some((name, digest, relro)) = &system_server_jni {
                        let visual_services = direct_server
                            && *name == "libandroid_servers-audio-policy.so"
                            && std::env::var_os("AETHER_TEST_VISUAL_SERVER").is_some();
                        // One JNI for both public SystemServers: startReg registers
                        // VelocityTracker, the only difference of the visual one.
                        let canonical_jni = canonical_server.then(|| {
                            include_str!("audio-policy-canonical-jni.lock")
                                .split_whitespace()
                                .collect::<Vec<_>>()
                        });
                        let path = if let Some(lock) = &canonical_jni {
                            window_manager_profile
                                .as_ref()
                                .ok_or("perfil WindowManager ausente")?
                                .join(lock[1])
                        } else if visual_services {
                            artifacts.join("framework/libandroid_servers-visual.so")
                        } else if let Some(profile) = &window_manager_profile {
                            profile.join(name)
                        } else {
                            staged.join(name)
                        };
                        let expected = if let Some(lock) = &canonical_jni {
                            lock[0]
                        } else if visual_services {
                            include_str!("visual-jni.lock")
                                .split_whitespace()
                                .next()
                                .unwrap()
                        } else {
                            *digest
                        };
                        let relro = match &canonical_jni {
                            Some(_) => process::art_file_relro(expected)
                                .ok_or("RELRO do JNI do SystemServer ausente")?,
                            None => relro.clone(),
                        };
                        let file = if *name == "libandroid_servers-package-clock.so" {
                            Artifact::Library.open_with(&path, &[expected, "78b18aba4c0130ddbd3206ccc653e6fe5445d1090260ea77c1fb0f0278d1d284"], 0..=u64::MAX)?
                        } else {
                            Artifact::Library.open(&path, expected)?
                        };
                        let guest = b"/system/lib64/libandroid_servers.so";
                        aether::linux::publish_readonly_file(guest, file)?;
                        aether::linux::publish_filesystem(guest, system_fs)?;
                        aether::linux::publish_file_relro(guest, relro)?;
                    }
                    if server_power_stats {
                        let name = "android.hardware.power.stats@1.0.so";
                        let file = staged.join(name);
                        let digest =
                            "293567567cb8bc443176958c6e63a42a203ea962f609b27c22f17b9840e9d926";
                        let verified = Artifact::Library
                            .open(&file, digest)
                            .map_err(|err| format!("biblioteca PowerStats: {err}"))?;
                        let guest = b"/system/lib64/android.hardware.power.stats@1.0.so";
                        let relro =
                            process::art_file_relro(digest).ok_or("RELRO de PowerStats ausente")?;
                        aether::linux::publish_readonly_file(guest, verified)?;
                        aether::linux::publish_filesystem(guest, system_fs)?;
                        aether::linux::publish_file_relro(guest, relro)?;
                    }
                    if server_pressure {
                        publish_icu_zones(staged)?;
                    }
                    let meminfo = include_str!("activity-runtime-native.lock")
                        .lines()
                        .find(|line| {
                            line.split_whitespace().nth(1) == Some("/system/lib64/libmeminfo.so")
                        })
                        .ok_or("libmeminfo ausente do manifesto do framework")?;
                    let service_manifests = [
                        (server_meminfo, meminfo),
                        (
                            server_power_init,
                            include_str!("activity-power-init-native.lock"),
                        ),
                        (
                            server_pressure,
                            include_str!("activity-memory-pressure-native.lock"),
                        ),
                        (server_istats, include_str!("activity-istats-native.lock")),
                        (
                            server_package_settings,
                            include_str!("activity-package-settings-native.lock"),
                        ),
                        (
                            server_hint,
                            include_str!("activity-hint-manager-native.lock"),
                        ),
                        (
                            server_vibrator,
                            include_str!("activity-vibrator-native.lock"),
                        ),
                        (
                            server_vibrator
                                && std::env::var_os("AETHER_TEST_ALARM_SERVICE").is_some(),
                            if std::env::var_os("AETHER_TEST_SESSION_ALARMS").is_some() {
                                include_str!("activity-alarm-session.lock")
                            } else {
                                include_str!("activity-alarm-native.lock")
                            },
                        ),
                        (
                            server_memtrack,
                            include_str!("activity-memtrack-native.lock"),
                        ),
                    ];
                    for (_, manifest) in service_manifests
                        .into_iter()
                        .filter(|(enabled, _)| *enabled)
                    {
                        for entry in manifest.lines() {
                            let columns: Vec<_> = entry.split_ascii_whitespace().collect();
                            let [digest, guest, start, end] = columns.as_slice() else {
                                return Err("manifesto de serviço nativo inválido".into());
                            };
                            let (name, mount) =
                                if let Some(name) = guest.strip_prefix("/system/lib64/") {
                                    (name, system_fs)
                                } else if let Some(name) =
                                    guest.strip_prefix("/apex/com.android.i18n/lib64/")
                                {
                                    let icu = "/apex/com.android.i18n/lib64/libicu.so";
                                    (name, bionic_resources::filesystem(&snapshot, icu)?)
                                } else {
                                    return Err("biblioteca de serviço fora dos namespaces".into());
                                };
                            let file = if name == "libalarm_jni.so"
                                && std::env::var_os("AETHER_TEST_SESSION_ALARMS").is_some()
                            {
                                artifacts.join("framework/libaether_alarm_session.so")
                            } else {
                                staged.join(name)
                            };
                            let verified =
                                Artifact::Library.open(&file, digest).map_err(|err| {
                                    format!("biblioteca de serviço fora da referência: {err}")
                                })?;
                            let relro =
                                u64::from_str_radix(start, 16)?..u64::from_str_radix(end, 16)?;
                            let guest = guest.as_bytes();
                            aether::linux::publish_readonly_file(guest, verified)?;
                            aether::linux::publish_filesystem(guest, mount)?;
                            aether::linux::publish_file_relro(guest, relro)?;
                        }
                    }
                }
                // AppSpecializationHooks reports compatibility changes via the same StatsLog JNI.
                if ui_start.is_some()
                    || (server_bootstrap_probe
                        && std::env::var_os("AETHER_TEST_SESSION_PROPERTY_CLIENT_FD").is_some())
                {
                    let staged = std::path::Path::new(&args[1]);
                    let stats_fs = bionic_resources::filesystem(
                        &snapshot,
                        "/apex/com.android.os.statsd/lib64/libstatssocket.so",
                    )?;
                    for row in include_str!("activity-system-server-native.lock").lines() {
                        let columns: Vec<_> = row.split_ascii_whitespace().collect();
                        let [digest, guest, start, end] = columns.as_slice() else {
                            return Err("manifesto nativo do SystemServer inválido".into());
                        };
                        let name = guest
                            .strip_prefix("/apex/com.android.os.statsd/lib64/")
                            .ok_or("biblioteca fora do namespace StatsD")?;
                        let host = staged.join(name);
                        let verified = Artifact::Library.open(&host, digest).map_err(|err| {
                            format!("biblioteca StatsD fora da referência: {err}")
                        })?;
                        let relro = u64::from_str_radix(start, 16)?..u64::from_str_radix(end, 16)?;
                        aether::linux::publish_readonly_file(guest.as_bytes(), verified)?;
                        aether::linux::publish_filesystem(guest.as_bytes(), stats_fs)?;
                        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
                    }
                }
                if queue_probe
                    || dispatch_probe
                    || (activity_thread_probe
                        && ui_start.is_none()
                        && !(launch_activity && shell_fixture.is_some()))
                    || (server_bootstrap_probe && !canonical_server)
                {
                    let (library, digest) = if canonical_runtime {
                        runtime_integration(aether::android::runtime::QUEUE)
                    } else {
                        (
                            artifacts.join("framework/libaether_framework_queue.so"),
                            "25a58c402572b5feb1c204b5603d5ee52fc08f4ea02da0201fd2eb86d320c153",
                        )
                    };
                    let verified = Artifact::Library
                        .open(&library, digest)
                        .map_err(|err| format!("componente JNI da fila: {err}"))?;
                    let queue = FRAMEWORK_QUEUE.as_bytes();
                    let relro = process::art_file_relro(digest).ok_or("RELRO da fila ausente")?;
                    aether::linux::publish_readonly_file(queue, verified)?;
                    aether::linux::publish_filesystem(queue, system_fs)?;
                    aether::linux::publish_file_relro(queue, relro)?;
                }
                let mut framework_resources = None;
                if binder_probe || dispatch_probe || asset_manager_probe || manifest_probe {
                    if !(activity_thread_probe || server_bootstrap_probe)
                        || std::env::var_os("AETHER_TEST_MANAGED_BINDER_CONTEXT_FD").is_none()
                    {
                        aether::linux::admit_binder_bootstrap_fixture();
                    }
                    let staged = std::path::Path::new(&args[1]);
                    let (binder_image, binder_digest) = if ui_start.is_some() {
                        publish_mapper(&artifacts, "/vendor/lib64/hw/mapper.aether.so")
                            .map_err(|err| format!("mapper: {err}"))?;
                        aether::stages::timed("worker.hwui", || publish_activity_hwui(staged, &snapshot))
                            .map_err(|err| format!("HWUI: {err}"))?;
                        if probe_app && visual.is_some() {
                            aether::stages::timed("worker.ndk", || publish_ndk_libraries(root, &snapshot))
                                .map_err(|err| format!("NDK: {err}"))?;
                        }
                        publish_connectivity_native(&artifacts, staged, &snapshot, true)
                            .map_err(|err| format!("connectivity: {err}"))?;
                        // Typeface preloads files by path before consuming the shared map.
                        let archive = (assets_probe && asset_manager_probe && !platform_scan)
                            .then(|| (staged.join("framework-res.apk"), FRAMEWORK_RESOURCES_PIN));
                        // These apps receive the system font map and open few of its files.
                        framework_resources = aether::stages::timed("worker.fonts_and_resources", || {
                            publish_system_assets_with(
                                include_str!("font-assets.lock"),
                                archive,
                                probe_app && visual.is_some(),
                            )
                        })
                        .map_err(|err| format!("fonts: {err}"))?;
                        runtime_integration(
                            if probe_app && visual.is_some() {
                                Role::VisualApp
                            } else {
                                Role::App
                            }
                            .binder(),
                        )
                    } else if canonical_server {
                        // SystemServer: the original startReg, then the Binder pool.
                        runtime_integration(Role::SystemServer.binder())
                    } else if installer || (server_art_service && aosp_profile.is_some()) {
                        // The installer receives its asynchronous result on this pool.
                        // SystemServer with the Binder thread pool Zygote starts (until I2b).
                        (
                            artifacts.join("framework/libaether_system_server_binder_pool.so"),
                            "08dc07e0856b19678d5decd813b6dd136c6b06ce9e1da692394835204bf56f15",
                        )
                    } else if server_art_service {
                        // Laboratory SystemServer without the pool, built from the canonical
                        // source; it shares the I2b risk of the pinned servers JNI.
                        (
                            artifacts.join("framework/libaether_runtime_server_direct.so"),
                            "cbc39a81c76c00be8235d098424164ba85ec53865caf4dcfb0f8254a5aa55372",
                        )
                    } else {
                        // M03 probes without libandroid_runtime: the copied control.
                        (
                            artifacts.join("framework/libaether_framework_binder.so"),
                            "2979bdd6be2e83eb875f89d5fa632d7019e6c093b2d6a06f3b441ea50ab1259a",
                        )
                    };
                    for (guest, host, digest) in [
                        (FRAMEWORK_BINDER, binder_image, binder_digest),
                        (
                            "/system/lib64/libhidlbase.so",
                            staged.join("libhidlbase.so"),
                            "3749b3a70dd373017203027a7b84fd61001dc9a19cc3e14682d139720ee29802",
                        ),
                    ] {
                        let verified = Artifact::Library
                            .open(&host, digest)
                            .map_err(|err| format!("componente Binder fora da prova: {err}"))?;
                        let relro =
                            process::art_file_relro(digest).ok_or("RELRO de Binder ausente")?;
                        aether::linux::publish_readonly_file(guest.as_bytes(), verified)?;
                        aether::linux::publish_filesystem(guest.as_bytes(), system_fs)?;
                        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
                    }
                }
                if asset_manager_probe || crypto_probe {
                    let staged = std::path::Path::new(&args[1]);
                    // The directory and libart.so share the same APEX mount in the reference.
                    let art_fs = bionic_resources::filesystem(
                        &snapshot,
                        "/apex/com.android.art/lib64/libart.so",
                    )?;
                    aether::linux::publish_filesystem(b"/apex/com.android.art", art_fs)?;
                    publish_conscrypt_jar(staged, system_fs)?;
                    let (crypto, digest) = if crypto_probe
                        || hosted_resources_probe
                        || activity_thread_probe
                        || server_bootstrap_probe
                    {
                        (
                            "hosted-libcrypto.so",
                            "ae1759307daad92c033b8301842c882485f984e2dcbc0db86f9036d1b24cd3d8",
                        )
                    } else {
                        (
                            "conscrypt-libcrypto.so",
                            "654113409f07ae7001fa7ded248282e424b11d6068ba08cd4255d141717405f3",
                        )
                    };
                    for (guest, host, digest) in [
                        (
                            "/apex/com.android.conscrypt/lib64/libc++.so",
                            snapshot.join("system/lib64/libc++.so"),
                            "794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195",
                        ),
                        (
                            "/apex/com.android.conscrypt/lib64/libjavacrypto.so",
                            staged.join("libjavacrypto.so"),
                            "1413f4f88202dd7d5492d4ed570e8d21ea271624393e4087ef2068de9a57b503",
                        ),
                        (
                            "/apex/com.android.conscrypt/lib64/libcrypto.so",
                            staged.join(crypto),
                            digest,
                        ),
                        (
                            "/apex/com.android.conscrypt/lib64/libssl.so",
                            staged.join("libssl.so"),
                            "d8a2b5e2a39235ed5fc2c72268d2f9cc065ad14ccbe7dabe5b0ffa9087cf28e9",
                        ),
                    ] {
                        let verified = Artifact::Library
                            .open(&host, digest)
                            .map_err(|err| format!("biblioteca Conscrypt fora da prova: {err}"))?;
                        let relro =
                            process::art_file_relro(digest).ok_or("RELRO do Conscrypt ausente")?;
                        let guest = guest.as_bytes();
                        aether::linux::publish_readonly_file(guest, verified)?;
                        aether::linux::publish_filesystem(guest, system_fs)?;
                        aether::linux::publish_file_relro(guest, relro)?;
                    }
                }
                if assets_probe {
                    let native = artifacts.join("framework");
                    let staged = std::path::Path::new(&args[1]);
                    if asset_manager_probe {
                        let profile = aosp_profile.as_deref().filter(|_| platform_scan);
                        let archive = match profile {
                            Some(profile) => profile.join("system/framework/framework-res.apk"),
                            None => staged.join("framework-res.apk"),
                        };
                        let expected = if profile.is_some_and(|dir| {
                            dir.ends_with(
                                "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17",
                            )
                        }) {
                            "3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d"
                        } else if profile.is_some() {
                            "1facfaf91ee8d4653309139c0f8751b1076232f17123a11faebc842e8f2a16cb"
                        } else {
                            FRAMEWORK_RESOURCES_PIN
                        };
                        let guest = FRAMEWORK_RESOURCES.as_bytes();
                        if platform_scan {
                            aether::linux::publish_readonly_file_with_owner(
                                b"/system",
                                fs::File::open(snapshot.join("system"))?,
                                0,
                                0,
                            )?;
                            aether::linux::publish_filesystem(b"/system", system_fs)?;
                            aether::linux::grant_platform_framework(
                                fs::File::open(snapshot.join("system/framework"))?,
                                fs::File::open(&archive)?,
                                expected,
                                std::env::var_os("AETHER_VERIFIED_FRAMEWORK_CACHE").as_deref()
                                    == Some("1".as_ref()),
                                system_fs,
                            )?;
                            if profile.is_some() {
                                aether::linux::grant_system_image_listing()?;
                            }
                            // nativeloader opens this reference profile with O_NOFOLLOW.
                            let list = snapshot.join(
                                "data/local/tmp/aether-diff/art-root/etc/public.libraries.txt",
                            );
                            let file = Artifact::Asset.open_with(&list,&["9d4143aac2a190539fa9b064e0d421e5da3b8fb18f49275f1c108481fb0dc575"],0..=4097)?;
                            aether::linux::publish_readonly_file_with_owner(
                                b"/system/etc/public.libraries.txt",
                                file,
                                0,
                                0,
                            )?;
                            aether::linux::publish_filesystem(
                                b"/system/etc/public.libraries.txt",
                                system_fs,
                            )?;
                        } else {
                            aether::linux::publish_readonly_file(
                                guest,
                                match framework_resources.take() {
                                    Some(file) => file,
                                    None => verified_classpath_file(&archive, expected)?,
                                },
                            )?;
                            aether::linux::publish_filesystem(guest, system_fs)?;
                        }
                    }
                    let mut components = Vec::new();
                    if !canonical_server {
                        let asset_component = if (asset_manager_probe || manifest_probe)
                            && canonical_runtime
                        {
                            let (host, digest) =
                                runtime_integration(aether::android::runtime::ASSETS);
                            (FRAMEWORK_ASSET_MANAGER, host, digest)
                        } else if asset_manager_probe || manifest_probe {
                            (
                                FRAMEWORK_ASSET_MANAGER,
                                native.join("libaether_framework_asset_manager.so"),
                                "b2a3d39c8c7bfc88a63c71ac4e57766e6f27376b3a6ba3ce8ea62caad22ee078",
                            )
                        } else {
                            (
                                FRAMEWORK_ASSETS,
                                native.join("libaether_framework_assets.so"),
                                "34d73519d7dbdd6dd5542b50a3eefd102000e23649ac9b1afe759f47b34821c0",
                            )
                        };
                        components.push(asset_component);
                    }
                    components.push((
                        "/system/lib64/libandroidfw.so",
                        staged.join("libandroidfw.so"),
                        "531aeb9ca7669816dff2d93cb31e3fe1051d3d844b3bc7a389358549ff49bced",
                    ));
                    if asset_manager_probe || manifest_probe {
                        components.extend([
                            (
                                "/system/lib64/libtracing_perfetto.so",
                                staged.join("libtracing_perfetto.so"),
                                "b24d5fe54078538018c4e455b6fd37f458b6805090173bc4b16bfa7900e3d7f1",
                            ),
                            (
                                "/system/lib64/libperfetto_c.so",
                                staged.join("libperfetto_c.so"),
                                "4dd18bcac478466c816e09f14fa5ecf7fe9d66d61d5b9552bc29300a8890cfe2",
                            ),
                            (
                                "/system/lib64/android.os.flags-aconfig-cc-host.so",
                                staged.join("android.os.flags-aconfig-cc-host.so"),
                                "22366a227e035d8334eb6de725441d01f6849c632c10ab8d9d973b693d749c1c",
                            ),
                            (
                                "/system/lib64/server_configurable_flags.so",
                                staged.join("server_configurable_flags.so"),
                                "134d84b23c968a242240e78a2a53d767b757c882bde42ecce24d260d96004cdb",
                            ),
                            (
                                "/system/lib64/libaconfig_storage_read_api_cc.so",
                                staged.join("libaconfig_storage_read_api_cc.so"),
                                "701f167d92e0dc39e6db91ee613f5279b8d3331946797df8a8ab990596a93d8d",
                            ),
                        ]);
                    }
                    if server_incremental {
                        components.extend([
                            (
                                "/system/lib64/service.incremental.so",
                                staged.join("service.incremental.so"),
                                "f685dd87a27078b3c4e6a6e6e96e274fa77647697ae880ad38dbc7cd80958fee",
                            ),
                            (
                                "/system/lib64/libpermission.so",
                                staged.join("libpermission.so"),
                                "cc13b14ae2df31f4faab8f766e7a048e9b83f5b9f7eda90930c233c6e3f95215",
                            ),
                        ]);
                    }
                    if original_incfs || server_incremental || ui_start.is_some() {
                        components.push((
                            "/system/lib64/libincfs.so",
                            staged.join("libincfs.so"),
                            "4d38aad1fc3a99015467b639a3eabf8e2d9c705f6fd59583b4b6ab38c0163d19",
                        ));
                    } else {
                        components.push((
                            "/system/lib64/libincfs.so",
                            native.join("libaether_incfs_file_profile.so"),
                            "5a166c1eea5ad6b1d0b5d1a9a8f8132b15dcaae5c5df09ee77eacb3d4e076be4",
                        ));
                    }
                    if server_incremental || ui_start.is_some() {
                        // Same checked FIPS module as Conscrypt and the SystemServer.
                        components.push((
                            "/system/lib64/libcrypto.so",
                            staged.join("hosted-libcrypto.so"),
                            "ae1759307daad92c033b8301842c882485f984e2dcbc0db86f9036d1b24cd3d8",
                        ));
                    } else if original_incfs {
                        components.push((
                            "/system/lib64/libcrypto.so",
                            staged.join("libcrypto.so"),
                            "de86aed1ec8808fc67e250b73d9f4d2e0a8c1ac574a105d6da741f40137c5a36",
                        ));
                    }
                    // Only this closed server composition excludes media.player.
                    // Preserve the original JNI for all other profiles and apps.
                    let local = direct_server
                        && std::env::var_os("AETHER_TEST_LOCAL_CODECS").as_deref()
                            == Some(std::ffi::OsStr::new("1"));
                    let app = probe_app && visual.is_some();
                    components.extend(reference_media_components(
                        canonical_server || app,
                        app || std::env::var_os("AETHER_TEST_MEDIA_JNI").is_some(),
                        local,
                    )?);
                    if canonical_server {
                        const VINTF_JNI: &str =
                            "4b6e0c52043a922b82e45f99fdc4307cec61061b66a85aa6b600df5a080bd6aa";
                        components.extend([
                            (
                                "/system/lib64/libvintf.so",
                                artifacts.join("android/uapi/service-manager/libvintf.so"),
                                "d212fa25df59ac0bdae57d720f52d7195765bcb343a27d19fbe42cf2b9151abd",
                            ),
                            (
                                "/system/lib64/libvintf_jni.so",
                                root.join("essentials/android/store/sha256")
                                    .join(&VINTF_JNI[..2])
                                    .join(VINTF_JNI),
                                VINTF_JNI,
                            ),
                        ]);
                    }
                    for (guest, host, digest) in components {
                        let verified = Artifact::Library.open(&host, digest).map_err(|err| {
                            format!("componente de recursos fora da prova: {err}")
                        })?;
                        let relro =
                            process::art_file_relro(digest).ok_or("RELRO de recursos ausente")?;
                        aether::linux::publish_readonly_file(guest.as_bytes(), verified)?;
                        aether::linux::publish_filesystem(guest.as_bytes(), system_fs)?;
                        aether::linux::publish_file_relro(guest.as_bytes(), relro)?;
                    }
                    if let Some(input) = &window_manager_profile {
                        if fs::read_to_string(input.join("manifest.txt"))?
                            != include_str!("window-manager-files.lock")
                        {
                            return Err("dependências do InputManager divergentes".into());
                        }
                        bionic_resources::publish_snapshot(input)?;
                    }
                    let data_fs = data_filesystem()?;
                    if installer {
                        use std::io::{Read, Seek};
                        let dir = std::path::PathBuf::from(
                            std::env::var_os("AETHER_TEST_ACTIVITY_INPUT")
                                .ok_or("missing installer input")?,
                        );
                        let input = |name:&str,expected:&str| ->Result<fs::File,Box<dyn std::error::Error>> {
                            use std::os::unix::fs::OpenOptionsExt;
                            let mut file = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(dir.join(name))?;
                            // The Core's limit for an admitted APK. The digest pins the content.
                            if !file.metadata()?.is_file() || file.metadata()?.len() > 16 * 1024 * 1024 {
                                return Err("invalid installer input".into());
                            }
                            let mut bytes = Vec::new();
                            file.read_to_end(&mut bytes)?;
                            if sha256(&bytes) != expected {
                                return Err("installer digest mismatch".into());
                            }
                            file.rewind()?;
                            Ok(file)
                        };
                        let mode = match std::env::var("AETHER_TEST_LAUNCH_MODE").as_deref() {
                            Ok("install-home") if !launch_activity => "install-home",
                            Ok("transient") if launch_activity => "transient",
                            Ok("direct") if launch_activity => "direct",
                            Ok("window") if launch_activity => "window",
                            Ok("event") if launch_activity => "event",
                            Ok("no-home") if launch_activity => "no-home",
                            Ok("hosted") | Err(std::env::VarError::NotPresent) => "hosted",
                            _ => return Err("invalid shell launch mode".into()),
                        };
                        // Only an admitted app may select the visual installer. The shell
                        // receives a verified read-only FD, never a path.
                        let visual = shell_fixture;
                        let mode = match (visual, mode, launch_activity) {
                            (None, _, _) => mode,
                            (Some(file), "hosted", false) | (Some(file), "direct", true) => {
                                let app = AdmittedApp::all()
                                    .find(|app| file.strip_suffix(".apk") == Some(app.stem()))
                                    .ok_or("unsupported visual fixture")?;
                                visual_mode = format!("visual-{}", app.package());
                                visual_mode.as_str()
                            }
                            _ => return Err("unsupported visual fixture operation".into()),
                        };
                        let guest = INSTALL_CLIENT.as_bytes();
                        aether::linux::publish_readonly_file(
                            guest,
                            if visual.is_some() {
                                verified_classpath_file(
                                    &artifacts.join("framework/visual-v2/client/classes.dex"),
                                    VISUAL_CLIENT_SHA,
                                )
                                .map_err(Into::into)
                            } else if mode == "direct" {
                                input("classes.dex", DIRECT_CLIENT_SHA)
                                    .or_else(|_| input("classes.dex", SERIAL_CLIENT_SHA))
                                    .or_else(|_| input("classes.dex", VISUAL_CLIENT_SHA))
                            } else {
                                match input("classes.dex", HOME_INSTALL_CLIENT_SHA)
                                    .or_else(|_| input("classes.dex", DIRECT_CLIENT_SHA))
                                    .or_else(|_| input("classes.dex", SERIAL_CLIENT_SHA))
                                    .or_else(|_| input("classes.dex", VISUAL_CLIENT_SHA))
                                {
                                    Err(_) if mode == "event" || mode == "no-home" => {
                                        input("classes.dex", INSTALL_CLIENT_SHA)
                                    }
                                    Err(_) if mode == "hosted" => {
                                        input("classes.dex", INSTALL_CLIENT_SHA).or_else(|_| {
                                            input("classes.dex", LEGACY_INSTALL_CLIENT_SHA)
                                        })
                                    }
                                    result => result,
                                }
                            }?,
                        )?;
                        aether::linux::publish_filesystem(guest, data_fs)?;
                        install_fd = if launch_activity {
                            "launch".to_string()
                        } else {
                            aether::linux::grant_binder_fixture_file(input(
                                if mode == "install-home" {
                                    "home.apk"
                                } else {
                                    visual.unwrap_or("activity-probe.apk")
                                },
                                &signed_digest,
                            )?)?
                            .to_string()
                        };
                        art_argv.extend([install_fd.as_str(), signed_digest.as_str(), mode]);
                    } else if r8_divergence_probe {
                        for (guest, name, digest) in R8_PROBE {
                            let host = outputs.join("r8-divergence-probe").join(name);
                            if sha256(&fs::read(&host)?) != digest {
                                return Err(
                                    format!("variante R8 fora da prova fixada: {guest}").into()
                                );
                            }
                            aether::linux::publish_readonly_file(
                                guest.as_bytes(),
                                fs::File::open(host)?,
                            )?;
                            aether::linux::publish_filesystem(guest.as_bytes(), data_fs)?;
                        }
                    } else if !probe_app {
                        // The installed process has only its signed /data/app
                        // projection. The unsigned parser input is unrelated.
                        let app = root.join(
                            "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk",
                        );
                        if sha256(&fs::read(&app)?)
                            != "cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3"
                        {
                            return Err("APK da Activity fora da prova fixada".into());
                        }
                        aether::linux::publish_readonly_file(
                            ACTIVITY_APK.as_bytes(),
                            fs::File::open(app)?,
                        )?;
                        aether::linux::publish_filesystem(ACTIVITY_APK.as_bytes(), data_fs)?;
                    }
                }
            }
            if high_heap && args.first().is_some_and(|arg| arg == "throughput") {
                aether::linux::publish_readonly_file(
                    dex.as_bytes(),
                    fs::File::open(artifacts.join("art/throughput/classes.dex"))?,
                )?;
            }
            aether::stages::mark("worker.published");
            let executable = if framework_launcher {
                let (name, digest) = if canonical_server {
                    (
                        "aether-system-server-launch-canonical",
                        "ca1fec2860c1bfbd84d19ebfc5d7a4c573b2824fbf7efe76162c86a3573a06eb",
                    )
                } else if system_server_launcher {
                    (
                        "aether-system-server-launch",
                        "e709300bd0af3d93074689ae9fea698c6551c25ba259fc9f1a73a6ba7e48ffd2",
                    )
                } else {
                    (
                        "aether-framework-launch",
                        "2a0d11e2a546f457c66d673c0236bf2c09b93c6a0286506d8ea9b3c3f38f07ec",
                    )
                };
                let file = artifacts.join("framework").join(name);
                if sha256(&fs::read(&file)?) != digest {
                    return Err("launcher de Activity fora da prova fixada".into());
                }
                file
            } else {
                artifacts.join("art/upstream/dalvikvm64")
            };
            (art_entry, executable, art_argv.as_slice(), art_env)
        }
        "art-reference" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ART_REFERENCE_ENTRY,
                artifacts.join("art/high-heap/variant/art-reference-probe"),
                &[ART_REFERENCE_ENTRY][..],
                &[][..],
            )
        }
        "art-bitmap" if args.is_empty() => {
            // O ELF usa o liblog da referência, presente no snapshot da APEX.
            bionic_resources::publish_snapshot(&artifacts.join("art/high-heap-apex/files"))?;
            (
                ART_BITMAP_ENTRY,
                artifacts.join("art/high-heap/variant/art-bitmap-probe"),
                &[ART_BITMAP_ENTRY][..],
                &[][..],
            )
        }
        "procfs" | "procfs-memory" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            let (argv, file) = if profile == "procfs-memory" {
                (&[PROCFS_MEMORY_ENTRY][..], "procfs-memory-probe")
            } else {
                (&[PROCFS_ENTRY][..], "procfs-probe")
            };
            (
                argv[0],
                root.join("tests/fixtures/procfs/build").join(file),
                argv,
                &[][..],
            )
        }
        "socketpair" if args.len() == 1 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/socketpair-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            transport_fd =
                aether::linux::grant_binder_fixture_file(fs::File::open(&args[0])?)?.to_string();
            transport_argv = [ENTRY, transport_fd.as_str()];
            (
                ENTRY,
                artifacts.join("probes/socketpair/probe"),
                &transport_argv[..],
                &[][..],
            )
        }
        "unix-stream" if args.len() == 2 => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            let stream = std::os::unix::net::UnixStream::connect(&args[0])?;
            let grant = fs::File::open(&args[1])?;
            transport_fd =
                aether::linux::publish_connected_unix_stream_with_files(stream, vec![grant])?
                    .to_string();
            transport_argv = [UNIX_STREAM_ENTRY, transport_fd.as_str()];
            (
                UNIX_STREAM_ENTRY,
                artifacts.join("android/unix-stream-probe"),
                &transport_argv[..],
                &[][..],
            )
        }
        "binder-service-manager" if args.len() <= 5 => {
            let session_snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES");
            let system_snapshot = if let Some(path) = session_snapshot {
                let path = std::path::PathBuf::from(path);
                publish_session_with(&path, super::publish_native_snapshot)?;
                path
            } else {
                let path = artifacts.join("art/high-heap-apex/files");
                bionic_resources::publish_snapshot(&path)?;
                path
            };
            let system_fs =
                bionic_resources::filesystem(&system_snapshot, "/system/lib64/libbase.so")?;
            let manager = artifacts.join("android/uapi/service-manager");
            for (name, digest, relro) in [
                (
                    "libvintf.so",
                    "d212fa25df59ac0bdae57d720f52d7195765bcb343a27d19fbe42cf2b9151abd",
                    0x8c000..0x90000,
                ),
                (
                    "libtinyxml2.so",
                    "758318a0fda5252a92a705897214a3864fdd60089a4f6bbdfa83e209fa777da3",
                    0x20000..0x24000,
                ),
            ] {
                let file = Artifact::Library.open(&manager.join(name), digest)?;
                let guest_path = format!("/system/lib64/{name}");
                aether::linux::publish_readonly_file(guest_path.as_bytes(), file)?;
                aether::linux::publish_filesystem(guest_path.as_bytes(), system_fs)?;
                aether::linux::publish_file_relro(guest_path.as_bytes(), relro)?;
            }
            match args {
                [fd] => {
                    aether::linux::admit_binder_service_manager_fixture(
                        inherited_policy_stream(fd)?,
                        None,
                    )?;
                    publish_selinux_projection(&artifacts.join("android/uapi/selinux-projection"))?;
                }
                [flag, fd, notify] if flag == "remote" => {
                    aether::linux::admit_binder_service_manager_fixture(
                        inherited_policy_stream(fd)?,
                        Some(inherited_binder_fd(notify)?),
                    )?;
                    publish_selinux_projection(&artifacts.join("android/uapi/selinux-projection"))?;
                }
                [flag, fd, notify, property, control @ ..] if flag == "remote" => {
                    if let [fd] = control {
                        aether::linux::attach_session_property_client_fixture(
                            inherited_policy_stream(fd)?,
                        )?;
                    }
                    aether::linux::admit_binder_service_manager_fixture(
                        inherited_policy_stream(fd)?,
                        Some(inherited_binder_fd(notify)?),
                    )?;
                    aether::linux::attach_property_service_fixture(inherited_policy_stream(
                        property,
                    )?)?;
                    publish_selinux_projection(&artifacts.join("android/uapi/selinux-projection"))?;
                }
                [] => aether::linux::admit_binder_bootstrap_fixture(),
                _ => return Err("modo de contexto Binder inválido".into()),
            }
            (
                BINDER_MANAGER_ENTRY,
                manager.join("servicemanager"),
                &[BINDER_MANAGER_ENTRY][..],
                &[][..],
            )
        }
        "activity-bootstrap" if args.len() == 1 => {
            let framework = std::path::Path::new(&args[0]);
            let snapshot = artifacts.join("art/high-heap-apex/files");
            bionic_resources::publish_snapshot(&snapshot)?;
            let config = framework.join("ld.config.txt");
            if sha256(&fs::read(&config)?)
                != "63d9b69c7df907bb248a0a3e3406da1fb7c8b954130ccfd968981cc4571f949f"
            {
                return Err("configuração do linker fora da referência fixada".into());
            }
            aether::linux::publish_readonly_file(
                b"/linkerconfig/ld.config.txt",
                fs::File::open(config)?,
            )?;
            for path in ["system", "system/bin"] {
                aether::linux::publish_readonly_file_with_owner(
                    format!("/{path}").as_bytes(),
                    fs::File::open(framework.join("directories").join(path))?,
                    0,
                    0,
                )?;
            }
            let system_fs = bionic_resources::filesystem(&snapshot, "/system/lib64/libbase.so")?;
            for row in include_str!("activity-runtime-native.lock").lines() {
                if row.starts_with('#') || row.is_empty() {
                    continue;
                }
                let mut columns = row.split_ascii_whitespace();
                let (Some(digest), Some(path), Some(start), Some(end), None) = (
                    columns.next(),
                    columns.next(),
                    columns.next(),
                    columns.next(),
                    columns.next(),
                ) else {
                    return Err("manifesto de dependências do framework inválido".into());
                };
                let relro = u64::from_str_radix(start, 16)?..u64::from_str_radix(end, 16)?;
                let name = path
                    .strip_prefix("/system/lib64/")
                    .ok_or("caminho de biblioteca do framework fora do perfil")?;
                let host_path = framework.join(name);
                if sha256(&fs::read(&host_path)?) != digest {
                    return Err(format!("biblioteca fora da referência fixada: {name}").into());
                }
                aether::linux::publish_readonly_file(path.as_bytes(), fs::File::open(host_path)?)?;
                aether::linux::publish_filesystem(path.as_bytes(), system_fs)?;
                aether::linux::publish_file_relro(path.as_bytes(), relro)?;
            }
            activity_env_storage = fs::read_to_string(framework.join("classpaths.txt"))?
                .lines()
                .next()
                .map(|line| format!("BOOTCLASSPATH={line}"))
                .ok_or("BOOTCLASSPATH da referência ausente")?;
            activity_env = [
                "ANDROID_ROOT=/system",
                "ANDROID_ART_ROOT=/apex/com.android.art",
                "ANDROID_I18N_ROOT=/apex/com.android.i18n",
                "ANDROID_TZDATA_ROOT=/apex/com.android.tzdata",
                "ANDROID_DATA=/data",
                activity_env_storage.as_str(),
            ];
            (
                APP_PROCESS_ENTRY,
                framework.join("app_process64"),
                &[
                    APP_PROCESS_ENTRY,
                    "-Xint",
                    "/system/bin",
                    "android.app.ActivityThread",
                ][..],
                &activity_env[..],
            )
        }
        "scheduler-probe" if args.len() == 2 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/scheduler-probe";
            bionic_resources::publish_snapshot(&artifacts.join("android/property-snapshot"))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[0])?,
                binder_fixture_principal(&args[1])?,
            )?;
            property_argv = [ENTRY, args[1].as_str()];
            (
                ENTRY,
                artifacts.join("session-tools/scheduler-probe"),
                &property_argv[..],
                &[][..],
            )
        }
        "lmkd-probe" if args.len() == 4 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/lmkd-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[0])?,
                binder_fixture_principal(&args[1])?,
            )?;
            binder_rpc_argv = vec![ENTRY, args[2].as_str(), args[3].as_str()];
            (
                ENTRY,
                outputs.join("aet-122/lmkd-probe"),
                binder_rpc_argv.as_slice(),
                &[][..],
            )
        }
        "wake-alarm-probe" if args.is_empty() => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/wake-alarm-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ENTRY,
                artifacts.join("session-tools/wake-alarm-probe"),
                &[ENTRY][..],
                &[][..],
            )
        }
        "graphics-mapper" if args.len() == 1 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/graphics-mapper";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::grant_shared_memory(fs::File::open(&args[0])?)?;
            publish_mapper(&artifacts, MAPPER)?;
            (
                ENTRY,
                artifacts.join("graphics/mapper-probe"),
                &[ENTRY, MAPPER][..],
                &[][..],
            )
        }
        "ashmem-probe" if args.len() == 1 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/ashmem-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::grant_shared_memory(fs::File::open(&args[0])?)?;
            (
                ENTRY,
                artifacts.join("session-tools/ashmem-probe"),
                &[ENTRY][..],
                &[][..],
            )
        }
        "device-root-probe" if args.len() == 3 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/device-root-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::admit_binder_context_fixture(
                inherited_policy_stream(&args[1])?,
                binder_fixture_principal(&args[0])?,
            )?;
            aether::linux::grant_private_device_root(open_private_device_root(&args[2])?)?;
            (
                ENTRY,
                artifacts.join("session-tools/device-root-probe"),
                &[ENTRY, "headless"][..],
                &[][..],
            )
        }
        "eventhub-native-probe" if args.len() == 3 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/eventhub-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[1])?,
                binder_fixture_principal(&args[0])?,
            )?;
            aether::linux::grant_private_device_root(open_private_device_root(&args[2])?)?;
            aether::linux::grant_eventhub_power()?;
            let directory = outputs.join("aet-030-input-upstream");
            let projection = directory.join("reader-projection");
            if fs::read_to_string(projection.join("manifest.txt"))?
                != include_str!("eventhub-native.lock")
            {
                return Err("bibliotecas EventHub fora da referência fixada".into());
            }
            bionic_resources::publish_snapshot(&projection)?;
            (
                ENTRY,
                directory.join("eventhub-probe"),
                &[ENTRY, "gated"][..],
                &[
                    "LD_LIBRARY_PATH=/system/lib64:/apex/com.android.os.statsd/lib64:/apex/com.android.runtime/lib64/bionic",
                ][..],
            )
        }
        "eventhub-power-probe" if args.len() == 3 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/device-root-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[1])?,
                binder_fixture_principal(&args[0])?,
            )?;
            aether::linux::grant_private_device_root(open_private_device_root(&args[2])?)?;
            aether::linux::grant_eventhub_power()?;
            (
                ENTRY,
                artifacts.join("session-tools/device-root-probe"),
                &[ENTRY, "power"][..],
                &[][..],
            )
        }
        "hwui-memory-policy" if args.is_empty() => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/hwui-policy-probe";
            bionic_resources::publish_snapshot(&artifacts.join("android/property-snapshot"))?;
            (
                ENTRY,
                artifacts.join("session-tools/hwui-policy-probe"),
                &[ENTRY][..],
                &[][..],
            )
        }
        "directory-observer" if args.len() == 3 || (args.len() == 4 && args[3] == "gated") => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/directory-observer";
            const DIR: &str = "/data/system/probe-private";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            let principal = binder_fixture_principal(&args[0])?;
            aether::linux::admit_binder_context_fixture(
                inherited_policy_stream(&args[1])?,
                principal,
            )?;
            aether::linux::publish_private_system_directory(
                DIR.as_bytes(),
                fs::File::open(&args[2])?,
                Vec::new(),
            )?;
            (
                ENTRY,
                artifacts.join("session-tools/directory-observer"),
                if args.len() == 4 {
                    &[ENTRY, DIR, "gated"][..]
                } else {
                    &[ENTRY, DIR][..]
                },
                &[][..],
            )
        }
        "file-observer" if args.len() == 1 => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/file-observer-probe";
            const FILE: &str = "/data/local/tmp/aether-diff/observed-file";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            aether::linux::publish_private_observed_file(
                FILE.as_bytes(),
                fs::File::open(&args[0])?,
            )?;
            (
                ENTRY,
                artifacts.join("session-tools/file-observer-probe"),
                &[ENTRY, FILE][..],
                &[][..],
            )
        }
        "nanosleep" if args.is_empty() => {
            const ENTRY: &str = "/data/local/tmp/aether-diff/nanosleep-probe";
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ENTRY,
                artifacts.join("session-tools/nanosleep-probe"),
                &[ENTRY][..],
                &[][..],
            )
        }
        "session-power-denial" if cfg!(feature = "runner-diagnostics") && args.len() == 1 => {
            let snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                .ok_or("snapshot de propriedades ausente")?;
            publish_binder_session_snapshot(&std::path::PathBuf::from(snapshot))?;
            aether::linux::attach_session_property_client_fixture(inherited_policy_stream(
                &args[0],
            )?)?;
            const ENTRY: &str = "/data/local/tmp/aether-diff/session-power-denial-probe";
            (
                ENTRY,
                artifacts.join("session-tools/session-power-denial-probe"),
                &[ENTRY, "power-denied"][..],
                &[][..],
            )
        }
        "session-properties" if args.len() == 2 => {
            let snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                .ok_or("snapshot de propriedades ausente")?;
            publish_binder_session_snapshot(&std::path::PathBuf::from(snapshot))?;
            if args[0] != "-" {
                aether::linux::attach_session_property_client_fixture(inherited_policy_stream(
                    &args[0],
                )?)?;
            }
            let entry = "/data/local/tmp/aether-diff/session-properties-probe";
            property_argv = [entry, args[1].as_str()];
            (
                entry,
                artifacts.join("session-tools/session-properties-probe"),
                &property_argv[..],
                &[][..],
            )
        }
        "binder-provider" if args.len() == 1 => {
            let snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                .ok_or("snapshot da sessão Binder ausente")?;
            publish_binder_session_snapshot(&std::path::PathBuf::from(snapshot))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[0])?,
                aether::linux::BinderFixturePrincipal::SystemServer,
            )?;
            (
                BINDER_PROVIDER_ENTRY,
                artifacts.join("android/uapi/service-provider"),
                &[BINDER_PROVIDER_ENTRY][..],
                ART_ENV,
            )
        }
        "power-query" if args.len() == 2 => {
            let snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                .ok_or("snapshot do observador ausente")?;
            publish_binder_session_snapshot(&std::path::PathBuf::from(snapshot))?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[0])?,
                aether::linux::BinderFixturePrincipal::Shell,
            )?;
            let entry = "/data/local/tmp/aether-diff/power-query";
            property_argv = [entry, args[1].as_str()];
            (
                entry,
                artifacts.join("session-tools/power-query"),
                &property_argv[..],
                ART_ENV,
            )
        }
        "artd" if args.len() == 3 => {
            let snapshot = std::path::PathBuf::from(
                std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                    .ok_or("snapshot do artd ausente")?,
            );
            publish_binder_session_snapshot(&snapshot)
                .map_err(|err| format!("Binder snapshot: {err}"))?;
            let objects = std::path::Path::new(&args[1]);
            let object = |digest: &str| objects.join(&digest[..2]).join(digest);
            let staged = std::path::Path::new(&args[2]);
            if std::env::var_os("AETHER_TEST_ARTD_VERIFY").is_some() {
                use std::io::{Read, Seek};
                for (suffix, digest) in [
                    (
                        "dex",
                        "aff3c76db8bf5511ab17237d48e6228576bc0b37f06e081f8bbcab3771d5abd2",
                    ),
                    (
                        "vdex",
                        "132153382aa716c1c31657e2cf345b85abd85108145dccc97344142776365313",
                    ),
                ] {
                    let mut file = fs::File::open(object(digest))?;
                    let mut bytes = Vec::new();
                    file.read_to_end(&mut bytes)?;
                    if sha256(&bytes) != digest {
                        return Err("artefato verify divergente".into());
                    }
                    file.rewind()?;
                    let path = format!(
                        "/data/dalvik-cache/arm64/system@app@ExtShared@ExtShared.apk@classes.{suffix}"
                    );
                    aether::linux::publish_readonly_file(path.as_bytes(), file)?;
                }
            }
            let system_fs = bionic_resources::filesystem(&snapshot, "/system/lib64/libbase.so")?;
            aether::linux::publish_readonly_file_with_owner(
                b"/system",
                fs::File::open(snapshot.join("system"))?,
                0,
                0,
            )?;
            aether::linux::publish_filesystem(b"/system", system_fs)?;
            publish_framework_jar(staged, system_fs)?;
            publish_framework_probe(&artifacts)?;
            publish_conscrypt_jar(staged, system_fs)?;
            publish_mainline(staged, SYSTEM_SERVER_CLASSPATH)?;
            let bcp = server_bcp();
            // Android 15 ends the non-mainline prefix after ICU. Keep only
            // entries actually present in the hosted SystemServer.
            let (core, _) = bcp
                .split_once(":/apex/com.android.adservices/javalib/framework-adservices.jar:")
                .ok_or("limite Mainline ausente")?;
            dex2oat_bcp = format!("DEX2OATBOOTCLASSPATH={core}");
            artd_bcp = format!("BOOTCLASSPATH={bcp}");
            artd_env = ART_ENV
                .iter()
                .copied()
                .map(|v| {
                    if v.starts_with("ANDROID_ROOT=") {
                        "ANDROID_ROOT=/system"
                    } else {
                        v
                    }
                })
                .chain([artd_bcp.as_str(), dex2oat_bcp.as_str()])
                .collect::<Vec<_>>();
            let volume =
                bionic_resources::filesystem(&snapshot, "/apex/com.android.art/lib64/libart.so")?;
            publish_art_service(objects, volume)?;
            aether::linux::admit_binder_remote_fixture(
                inherited_policy_stream(&args[0])?,
                aether::linux::BinderFixturePrincipal::Artd,
            )?;
            if let Some(root) = std::env::var_os("AETHER_TEST_ARTD_DATA") {
                use std::os::unix::fs::OpenOptionsExt;
                // Search only: the confined artd may not list the volume root.
                let directory = fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_SEARCH | libc::O_NOFOLLOW)
                    .open(root)?;
                aether::linux::grant_data_volume(directory)?;
            }
            const ENTRY: &str = "/apex/com.android.art/bin/artd";
            (
                ENTRY,
                object(ARTD_DIGEST),
                &[ENTRY][..],
                artd_env.as_slice(),
            )
        }
        "apex-service" | "apex-query" if args.len() == 3 => {
            use std::io::{Read, Seek};

            let snapshot = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES")
                .ok_or("snapshot da projeção APEX ausente")?;
            let snapshot = std::path::PathBuf::from(snapshot);
            if profile == "apex-service" {
                publish_session_with(&snapshot, super::publish_native_snapshot)?;
            } else {
                publish_binder_session_snapshot(&snapshot)?;
            }
            let role = binder_fixture_principal(&args[1])?;
            let archive = std::env::var_os("AETHER_TEST_PROJECTED_APEX")
                .ok_or("pacote da projeção APEX ausente")?;
            publish_projected_art_apex(std::path::Path::new(&archive))?;
            let roles = publish_role_apexes(None)?;
            if profile == "apex-service" {
                if !matches!(role, aether::linux::BinderFixturePrincipal::Apexd) {
                    return Err("o fornecedor APEX requer a identidade apexd".into());
                }
                let inventory = std::env::var_os("AETHER_TEST_APEX_INVENTORY")
                    .ok_or("inventário APEX da sessão ausente")?;
                let mut file = fs::File::open(inventory)?;
                let mut data = Vec::new();
                file.read_to_end(&mut data)?;
                if data != format!("{PROJECTED_ART_APEX_INVENTORY}{roles}").as_bytes() {
                    return Err("inventário APEX divergente das projeções verificadas".into());
                }
                file.rewind()?;
                aether::linux::publish_readonly_file(b"/metadata/aether/apex-active.tsv", file)?;
            }
            aether::linux::admit_binder_remote_fixture(inherited_policy_stream(&args[0])?, role)?;
            let entry = if profile == "apex-service" {
                APEX_PROVIDER_ENTRY
            } else {
                APEX_QUERY_ENTRY
            };
            property_argv = [entry, args[2].as_str()];
            (
                entry,
                artifacts.join("session-tools/apex-service").join(profile),
                &property_argv[..],
                ART_ENV,
            )
        }
        "binder-process-state" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("art/high-heap-apex/files"))?;
            aether::linux::admit_binder_bootstrap_fixture();
            (
                BINDER_PROCESS_STATE_ENTRY,
                artifacts.join("android/uapi/process-state"),
                &[BINDER_PROCESS_STATE_ENTRY][..],
                &[][..],
            )
        }
        "binder-context" | "binder-remote-context"
            if args.len() == 3 || (profile == "binder-remote-context" && args.len() == 4) =>
        {
            if let Some(path) = std::env::var_os("AETHER_TEST_SESSION_PROPERTIES") {
                publish_binder_session_snapshot(&std::path::PathBuf::from(path))?;
            } else {
                bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            }
            let principal = binder_fixture_principal(&args[0])?;
            let stream = inherited_policy_stream(&args[1])?;
            if profile == "binder-context" {
                aether::linux::admit_binder_context_fixture(stream, principal)?;
            } else {
                aether::linux::admit_binder_remote_fixture(stream, principal)?;
            }
            let mut argv = vec![BINDER_UAPI_ENTRY, args[2].as_str()];
            if let Some(fd) = args.get(3) {
                if fd == &args[1] {
                    return Err("canal Binder não pode ser concedido como arquivo".into());
                }
                binder_granted_fd = aether::linux::grant_binder_fixture_file(fs::File::from(
                    inherited_binder_fd(fd)?,
                ))?
                .to_string();
                argv.push(binder_granted_fd.as_str());
            }
            binder_rpc_argv = argv;
            (
                BINDER_UAPI_ENTRY,
                if args[2].starts_with("surface-") {
                    artifacts.join("android/uapi/surface-probe")
                } else if args[2] == "readiness"
                    && std::env::var_os("AETHER_TEST_VISUAL_READER").is_some()
                {
                    artifacts.join("android/uapi/visual-reader")
                } else if args[2] == "readiness"
                    && std::env::var_os("AETHER_TEST_PACKAGE_BOOT_READER").is_some()
                {
                    artifacts.join("android/uapi/package-reader")
                } else {
                    artifacts.join("android/uapi/probe")
                },
                binder_rpc_argv.as_slice(),
                &[][..],
            )
        }
        "binder-events" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                BINDER_UAPI_ENTRY,
                artifacts.join("android/uapi/probe"),
                &[BINDER_UAPI_ENTRY, "events"][..],
                &[][..],
            )
        }
        "binder-uapi" if args.is_empty() || args == ["unadmitted"] => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            if args.is_empty() {
                aether::linux::admit_binder_bootstrap_fixture();
            }
            (
                BINDER_UAPI_ENTRY,
                artifacts.join("android/uapi/probe"),
                &[BINDER_UAPI_ENTRY][..],
                &[][..],
            )
        }
        "binder-rpc" if args.len() == 1 || (args.len() == 3 && args[0] == "listener") => {
            bionic_resources::publish_snapshot(&artifacts.join("art/high-heap-apex/files"))?;
            let native_args = if let [endpoint] = args {
                let mut native_args = vec![BINDER_RPC_ENTRY.to_string(), "connected".to_string()];
                for _ in 0..3 {
                    let stream = std::os::unix::net::UnixStream::connect(endpoint)?;
                    native_args
                        .push(aether::linux::publish_connected_unix_stream(stream)?.to_string());
                }
                native_args
            } else {
                use std::os::{fd::FromRawFd, unix::net::UnixListener};
                let fd: i32 = args[1].parse()?;
                let peer = args[2].parse()?;
                // SAFETY: F_GETFD only checks whether the supplied descriptor is open.
                if fd < 3 || unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 {
                    return Err("descritor nativo inválido".into());
                }
                // SAFETY: only the differential supervisor passes this inherited socket.
                let listener = unsafe { UnixListener::from_raw_fd(fd) };
                let fd = aether::linux::publish_unix_listener(listener, peer)?;
                vec![
                    BINDER_RPC_ENTRY.to_string(),
                    "listener".to_string(),
                    fd.to_string(),
                ]
            };
            binder_rpc_args = native_args;
            binder_rpc_argv = binder_rpc_args
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            (
                BINDER_RPC_ENTRY,
                artifacts.join("android/upstream/binder-rpc"),
                binder_rpc_argv.as_slice(),
                &[][..],
            )
        }
        "clock-bench" if args.is_empty() || args == ["invalid"] || args == ["pending"] => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            let argv: &[&str] = if args.is_empty() {
                &[CLOCK_BENCH_ENTRY]
            } else if args == ["invalid"] {
                &[CLOCK_BENCH_ENTRY, "invalid"]
            } else {
                &[CLOCK_BENCH_ENTRY, "pending", "syscall"]
            };
            (
                CLOCK_BENCH_ENTRY,
                outputs.join("aet-096/clock-bench"),
                argv,
                &[][..],
            )
        }
        "art-clock" | "art-clock-diagnostic" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ART_CLOCK_ENTRY,
                if profile == "art-clock" {
                    artifacts.join("probes/clock/clock-contract")
                } else {
                    outputs.join("clock-options/clock-contract")
                },
                &[ART_CLOCK_ENTRY][..],
                &[][..],
            )
        }
        _ => return Err("perfil de prova desconhecido".into()),
    };
    aether::stages::mark("worker.runner");
    let bytes = fs::read(&path)?;
    if profile == "artd" && sha256(&bytes) != ARTD_DIGEST {
        return Err("artd fora do APEX 0004".into());
    }
    println!("sha256: {}", sha256(&bytes));
    bionic_resources::publish_executable(&path, entry)?;
    if std::env::var_os("AETHER_TEST_ARTIFACT_IO").as_deref() == Some("1".as_ref())
        && std::env::var_os("AETHER_TEST_PROBE_SEQUENCE").is_some()
    {
        aether::linux::observe_visual_files(hwui_catalog::CLOSURE);
    }
    let resolve = |name: &str| {
        if profile == "binder-service-manager" && name == process::BIONIC_BOOTSTRAP_INTERP {
            return fs::read(artifacts.join("android/uapi/service-manager/linker64")).map(Some);
        }
        if name == process::BIONIC_INTERP {
            let file = if matches!(
                profile,
                "dex"
                    | "dex-high-heap"
                    | "art-bitmap"
                    | "binder-rpc"
                    | "binder-process-state"
                    | "binder-service-manager"
                    | "binder-provider"
                    | "artd"
                    | "apex-service"
                    | "apex-query"
                    | "power-query"
                    | "hwui-memory-policy"
                    | "scheduler-probe"
                    | "activity-bootstrap"
            ) {
                "art/upstream/linker64"
            } else {
                "bionic/linker64"
            };
            return fs::read(artifacts.join(file)).map(Some);
        }
        Ok(None)
    };
    // SAFETY: a sessão usa o filho exclusivo da suíte e os hashes do PIE e
    // do linker são verificados no Gate In do runner.
    unsafe {
        process::launch_worker_with_trace(
            &bytes,
            resolve,
            argv,
            env,
            // Android init starts system_server's ancestor at the guest root.
            if system_server_launcher {
                "/"
            } else {
                super::DEVICE_DIR
            },
            trace,
            &mut std::io::stdout().lock(),
        )
    }
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let Some((profile, rest)) = args.split_first() else {
        return ExitCode::from(2);
    };
    let (rest, trace) = match rest {
        [flag, rest @ ..] if flag == "--no-trace" => (rest, false),
        _ => (rest, true),
    };
    // Before the snapshot, the linker or any guest code (ADR 079).
    #[cfg(feature = "keystore")]
    match aether::stages::timed("worker.confine_and_wait", aether::activity::confine_worker) {
        Ok(Some(spent)) => eprintln!(
            "confinement: applied in {:.3} ms",
            spent.as_secs_f64() * 1e3
        ),
        Ok(None) => {}
        Err(error) => {
            eprintln!("erro: confinamento do host: {error}");
            return ExitCode::from(4);
        }
    }
    match launch(profile, rest, trace) {
        Ok(result) => {
            println!("retorno: {result}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("erro: entrada M03: {error}");
            ExitCode::from(4)
        }
    }
}

pub(super) fn publish_property(args: &[String]) -> ExitCode {
    let [directory] = args else {
        return ExitCode::from(2);
    };
    let result = (|| -> std::io::Result<(bool, bool)> {
        let areas = std::path::Path::new(directory).join("dev/__properties__");
        let open = |name| {
            fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(areas.join(name))
        };
        let context = open("u:object_r:debug_prop:s0")?;
        let serial = open("properties_serial")?;
        // SAFETY: the harness created a fresh copy for this session under its
        // own output directory. The guest only has the read-only exports.
        let mut property = unsafe {
            aether::android::properties::SessionProperty::open(
                context,
                serial,
                "debug.aether.publication",
            )?
        };
        property.update("after")
    })();
    match result {
        Ok((property, global)) => {
            println!("property-waiter-woken={property} global-waiter-woken={global}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("property publication: {error}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn classpath_keeps_verified_descriptor_and_rewinds_across_chunks() {
    use std::io::{ErrorKind, Read};
    let root = std::env::temp_dir().join(format!("aether-classpath-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let path = root.join("fixture");
    let bytes = vec![42; 256 * 1024 + 1];
    let digest = sha256(&bytes);
    fs::write(&path, &bytes).unwrap();
    let mut verified = verified_classpath_file(&path, &digest).unwrap();
    fs::rename(&path, root.join("original")).unwrap();
    fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
    assert_eq!(
        verified_classpath_file(&path, &digest).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
    let mut actual = Vec::new();
    verified.read_to_end(&mut actual).unwrap();
    assert_eq!(actual, bytes);
    fs::remove_dir_all(root).unwrap();
}
