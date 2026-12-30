//! Per-boot files for the signed hosted profile. Installation never exposes
//! the graphics HAL and provisioning has no preview surface.
use super::*;
use crate::core::constants::android::storage as storage_paths;
use crate::core::constants::profile as profile_paths;
use crate::core::constants::session as session_files;
use crate::core::constants::units::KIB;
use app_snapshot::{relative, source};
use private_files as files;
use std::collections::BTreeSet;
const BAD: io::ErrorKind = io::ErrorKind::InvalidData;

fn create(root: &File, path: &str, bytes: &[u8]) -> io::Result<()> {
    let (dir, name) = relative(root, path, true)?;
    files::open(&dir, name.as_bytes(), false, true, true)?.write_all(bytes)
}

fn empty_area() -> Vec<u8> {
    let mut area = vec![0; 128 * KIB as usize];
    // Bionic prop_area header, root node and dirty backup.
    for (slot, value) in area
        .chunks_exact_mut(4)
        .zip([112u32, 0, 0x504f5250, 0xfc6ed0ab])
    {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    area
}

const PROPERTY_PREFIX: &str = "/dev/__properties__/u:object_r:";
const PROPERTY_SUFFIX: &str = ":s0";

fn append_property_path<'a>(paths: &'a mut String, name: &str) -> &'a str {
    let start = paths.len();
    paths.push_str(PROPERTY_PREFIX);
    paths.push_str(name);
    paths.push_str(PROPERTY_SUFFIX);
    &paths[start..]
}

fn build_properties(root: &File, manifest: &mut File) -> io::Result<()> {
    let framework = package_cache::directory(
        &crate::platforms::runtime::root().join("essentials/assets/assets-clock"),
    )?;
    let mut path = String::with_capacity(
        PROPERTY_PREFIX.len() + "build_vendor_prop".len() + PROPERTY_SUFFIX.len(),
    );
    for (name, digest) in [
        (
            "fingerprint_prop",
            "544a37b93aea215d563c785f289ee23ba3f56b577fb652bb7335f4f4cbbbc2a6",
        ),
        (
            "build_vendor_prop",
            "ad2230d3173964bfca84b7006984b4021bfdeed77cdabbd3bb31b9ee2673989a",
        ),
    ] {
        let bytes = snapshot::read_area(&framework, name.as_bytes())?;
        if sha256_hex(&bytes) != digest {
            return Err(BAD.into());
        }
        path.clear();
        let guest = append_property_path(&mut path, name);
        create(root, guest, &bytes)?;
        writeln!(manifest, "file {guest} {digest} 0 0")?;
    }
    Ok(())
}

fn properties(root: &File, manifest: &mut File, launch: bool) -> io::Result<()> {
    build_properties(root, manifest)?;
    let area = empty_area();
    let common = [
        "system_prop",
        "debug_prop",
        "dalvik_runtime_prop",
        "timezone_prop",
        "binder_cache_system_server_prop",
        "default_prop",
    ];
    let launch_only = [
        "config_prop",
        "bootanim_system_prop",
        "boot_status_prop",
        "exported3_system_prop",
        "camera_config_prop",
    ];
    // powerctl_prop receives init's power command, the session's Gate OUT.
    let tail = [
        "retaildemo_prop",
        "crashrecovery_prop",
        "system_lmk_prop",
        "powerctl_prop",
    ];
    let names = common
        .into_iter()
        .chain(launch.then_some(launch_only).into_iter().flatten())
        .chain(tail);
    let capacity = names
        .clone()
        .map(|name| PROPERTY_PREFIX.len() + name.len() + PROPERTY_SUFFIX.len() + 1)
        .sum();
    let mut list = String::with_capacity(capacity);
    if launch {
        let status = append_property_path(&mut list, "init_service_status_private_prop");
        create(root, status, &area)?;
        writeln!(manifest, "file {status} {} 0 0", sha256_hex(&area))?;
        list.clear();
    }
    for name in names {
        let guest = append_property_path(&mut list, name);
        if matches!(name, "debug_prop" | "dalvik_runtime_prop" | "timezone_prop") {
            if source(root, guest)?.metadata()?.len() != area.len() as u64 {
                return Err(BAD.into());
            }
        } else {
            create(root, guest, &area)?;
        }
        list.push('\n');
    }
    create(root, "/mutable-properties.txt", list.as_bytes())
}

// Inputs are compiled, fixed VINTF fragments. Preserve the exact
// whitespace of the original HALs, excluding the outer fragment envelope.
fn compose(base: &str, fragments: &[&str]) -> io::Result<String> {
    let offset = base.find("<manifest ").ok_or(BAD)?;
    let manifest = base[offset..]
        .trim_end()
        .strip_suffix("</manifest>")
        .ok_or(BAD)?;
    let mut xml = format!("<?xml version='1.0' encoding='utf-8'?>\n{manifest}");
    for fragment in fragments {
        let offset = fragment.find("<hal ").ok_or(BAD)?;
        xml.push_str(
            fragment[offset..]
                .trim_end()
                .strip_suffix("</manifest>")
                .ok_or(BAD)?,
        );
    }
    xml.push_str("</manifest>");
    Ok(xml)
}

fn mounts(text: &str) -> io::Result<String> {
    // The inventory names files, but /proc/mounts names filesystems.
    // Validate every geometry before merging paths into a single mount.
    let mut modules = BTreeSet::new();
    let (mut has_data, mut has_system) = (false, false);
    for row in text.lines().filter(|s| s.starts_with("fs ")) {
        let mut fields = row.split_ascii_whitespace();
        let (Some("fs"), Some(path), Some(geometry), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(BAD.into());
        };
        let data = path == storage_paths::SYSTEM_DATA_DIR;
        let apex = path.strip_prefix(profile_paths::APEX_PREFIX);
        if !data && !path.starts_with(profile_paths::SYSTEM_PREFIX) && apex.is_none() {
            continue;
        }
        if geometry.len() != 240
            || !geometry.bytes().all(|b| b.is_ascii_hexdigit())
            || !geometry.starts_with("53ef000000000000")
            || (!data && u8::from_str_radix(&geometry[160..162], 16).map_err(|_| BAD)? & 1 == 0)
        {
            return Err(BAD.into());
        }
        if let Some(path) = apex {
            let module = path
                .split('/')
                .next()
                .filter(|s| !s.is_empty() && !matches!(*s, "." | ".."))
                .ok_or(BAD)?;
            modules.insert(module);
        } else if data {
            has_data = true;
        } else {
            has_system = true;
        }
    }
    if !has_data || !has_system {
        return Err(BAD.into());
    }
    // The manifest pins the exact bytes, including order when a module is
    // named "data" or "system". Sort complete rows before hashing.
    let mut rows = Vec::with_capacity(modules.len() + 2);
    rows.push(String::from("data /data ext4 rw 0 0\n"));
    rows.push(String::from("system /system ext4 ro 0 0\n"));
    for module in modules {
        rows.push(format!("{module} /apex/{module} ext4 ro 0 0\n"));
    }
    rows.sort_unstable();
    Ok(rows.concat())
}

const GRAPHICS: &str = include_str!("../../../../tests/fixtures/graphics-buffer/manifest.xml");
// statfs attaches to an already exported node. In the direct profile
// the node is just an empty directory in the private snapshot.
fn data_system(root: &File, manifest: &mut File) -> io::Result<()> {
    let data = files::open_directory(root, b"data")?;
    files::make_directory(&data, b"system")?;
    writeln!(manifest, "dir /data/system 1000 1000")
}

fn data_geometry(manifest: &mut File) -> io::Result<()> {
    let capture =
        include_str!("../../../../tests/fixtures/system-server/data-system-statfs.android15");
    if sha256_hex(capture.as_bytes())
        != "8dd55617b758b245571d849c99754c0174e8cae3c26c72db279df436ffbe55dc"
    {
        return Err(BAD.into());
    }
    let mut geometry = capture.trim().to_owned();
    let flags = u8::from_str_radix(&geometry[160..162], 16).map_err(|_| BAD)?;
    geometry.replace_range(160..162, &format!("{:02x}", flags | 1));
    writeln!(manifest, "fs /data/system {geometry}")?;
    Ok(())
}

fn publish_inventory(
    root: &File,
    manifest: &mut File,
    system: &str,
    vendor: &str,
) -> io::Result<()> {
    for (path, xml) in [
        ("/system/etc/vintf/manifest.xml", system),
        ("/vendor/etc/vintf/manifest.xml", vendor),
    ] {
        create(root, path, xml.as_bytes())?;
        writeln!(manifest, "file {path} {}", sha256_hex(xml.as_bytes()))?;
    }
    let mut text = String::new();
    source(root, session_files::MANIFEST_PATH)?.read_to_string(&mut text)?;
    let payload = mounts(&text)?;
    create(root, "/proc/mounts", payload.as_bytes())?;
    writeln!(
        manifest,
        "file /proc/mounts {} 0 0",
        sha256_hex(payload.as_bytes())
    )?;
    Ok(())
}

/// Installed producer. No package scan, firewall boot or managed service HALs.
/// Package versions need the build areas only. No graphics, boot ID or
/// service publication is part of this transaction.
pub(super) fn install_properties(
    logs: &Path,
) -> io::Result<crate::android::properties::PropertyReader> {
    let root = package_cache::session(logs)?;
    let mut manifest =
        files::open_for_append(&root, session_files::MANIFEST_NAME.as_bytes(), true)?;
    build_properties(&root, &mut manifest)?;
    crate::android::properties::PropertyReader::open(logs.join(session_files::PROPERTIES_DIR))
}

pub(super) fn direct(logs: &Path) -> io::Result<()> {
    let root = package_cache::session(logs)?;
    let mut manifest =
        files::open_for_append(&root, session_files::MANIFEST_NAME.as_bytes(), true)?;
    build_properties(&root, &mut manifest)?;
    data_system(&root, &mut manifest)?;
    data_geometry(&mut manifest)?;
    publish_inventory(
        &root,
        &mut manifest,
        r#"<manifest version="8.0" type="framework"></manifest>"#,
        GRAPHICS,
    )?;
    boot_id(logs)
}

pub(super) fn boot_id(logs: &Path) -> io::Result<()> {
    let mut bytes = [0; 16];
    process::entropy(&mut bytes)?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let id = format!("{:032x}", u128::from_be_bytes(bytes));
    writeln!(
        binder_domain::log(logs, "boot-id")?,
        "{}-{}-{}-{}-{}",
        &id[..8],
        &id[8..12],
        &id[12..16],
        &id[16..20],
        &id[20..]
    )
}

fn managed_framework() -> io::Result<String> {
    let keystore = include_str!(
        "../../../../tests/fixtures/system-server/android.system.keystore2-service.xml"
    );
    if sha256_hex(keystore.as_bytes())
        != "d6b3ec8fd3bff9f57fb0c845843b0bab6221368b9e9819f1cabdb45c56064be9"
    {
        return Err(BAD.into());
    }
    compose(
        include_str!("../../../../tests/fixtures/system-server/istats-framework-manifest.xml"),
        &[
            keystore,
            include_str!(
                "../../../../tests/fixtures/system-server/altitude-framework-manifest.xml"
            ),
        ],
    )
}

pub(super) fn stage(logs: &Path, phase: &Phase) -> io::Result<File> {
    let root = package_cache::session(logs)?;
    let mut manifest =
        files::open_for_append(&root, session_files::MANIFEST_NAME.as_bytes(), true)?;
    properties(&root, &mut manifest, !matches!(phase, Phase::Install))?;
    data_system(&root, &mut manifest)?;
    create(
        &root,
        "/data/system/ifw/aether.xml",
        include_bytes!("../../../../tests/fixtures/system-server/intent-firewall.xml"),
    )?;
    source(&root, profile_paths::ICU_DATA)?;
    writeln!(manifest, "dir /apex/com.android.i18n/etc/icu 0 2000")?;
    data_geometry(&mut manifest)?;
    let system = managed_framework()?;
    let health = include_str!("../../../../tests/fixtures/health/device-manifest.xml");
    let vendor = if matches!(phase, Phase::Preview(..)) {
        compose(health, &[GRAPHICS])?
    } else {
        health.to_owned()
    };
    publish_inventory(&root, &mut manifest, &system, &vendor)?;
    Ok(manifest)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn managed_framework_only_declares_the_selected_services() {
        let xml = managed_framework().unwrap();
        for instance in [
            "IStats/default",
            "IKeystoreService",
            "IAltitudeService/default",
        ] {
            assert_eq!(xml.matches(instance).count(), 1);
        }
        assert_eq!(xml.matches("<hal ").count(), 3);
        assert_eq!(xml.matches("</manifest>").count(), 1);
        assert!(!xml.contains("IVibratorControlService") && !xml.contains("IAllocator"));
        assert!(compose(&xml, &["<manifest></manifest>"]).is_err());
        assert!(compose(&xml, &["<hal format='aidl'>"]).is_err());
    }

    #[test]
    fn boot_identity_is_created_only_once() -> io::Result<()> {
        visual_request::with_installed_code(|root, _, _| {
            boot_id(root)?;
            let bytes = fs::read(root.join("boot-id"))?;
            assert_eq!(bytes.len(), 37);
            assert_eq!(bytes[14], b'4');
            assert!(matches!(bytes[19], b'8' | b'9' | b'a' | b'b'));
            assert_eq!(
                boot_id(root).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
            assert_eq!(fs::read(root.join("boot-id"))?, bytes);
            Ok(())
        })
    }
    #[test]
    fn mount_grants() {
        let mut stat =
            include_str!("../../../../tests/fixtures/system-server/data-system-statfs.android15")
                .trim()
                .to_owned();
        stat.replace_range(160..162, "07");
        let text = format!("fs /data/system {stat}\nfs /system/a {stat}\nfs /system/b {stat}");
        assert_eq!(
            mounts(&text).unwrap(),
            "data /data ext4 rw 0 0\nsystem /system ext4 ro 0 0\n"
        );
        for bad in [
            text.replace("53ef", "0000"),
            text.replace(&stat, &stat[..80]),
            text.replace("/data/system", "/other"),
            text.replace(&stat, &format!("{}06{}", &stat[..160], &stat[162..])),
        ] {
            assert!(mounts(&bad).is_err());
        }
    }
    #[test]
    fn zero_area() {
        let bytes = empty_area();
        assert_eq!(bytes.len(), 131072);
        assert_eq!(
            sha256_hex(&bytes),
            "6a6058a32e3198e19809b9929e8a378d1a4cc029fde0d223793574175d4297c2"
        );
        assert_eq!(bytes[0], 112);
        assert!(bytes[16..].iter().all(|b| *b == 0));
    }
}
