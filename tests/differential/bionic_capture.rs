use super::{
    DEVICE_DIR, Device,
    bionic_resources::{directory, resources},
    sha256,
};
use std::{collections::BTreeSet, fs};
pub(super) fn capture(device: &Device) -> Result<(), String> {
    let directory = directory();
    let mut objects = BTreeSet::new();
    let mut entries = String::new();
    for (kind, path) in resources() {
        if kind == "dir" {
            device.shell(&format!("test -d '{path}'"))?;
            fs::create_dir_all(directory.join(path.trim_start_matches('/')))
                .map_err(|e| e.to_string())?;
            entries.push_str(&format!("dir {path}\n"));
            continue;
        }
        assert_eq!(kind, "file");
        let resolved = device.shell(&format!("readlink -f '{path}'"))?;
        let canonical = String::from_utf8(resolved.stdout).map_err(|e| e.to_string())?;
        let canonical = canonical.trim();
        if !canonical.starts_with('/')
            || !canonical
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-_.:+".contains(&b))
            || canonical[1..]
                .split('/')
                .any(|c| matches!(c, "" | "." | ".."))
        {
            return Err(format!("caminho canônico inesperado para {path}"));
        }
        if objects.insert(canonical.to_owned()) {
            let mut verified = None;
            for _ in 0..3 {
                let payload = device
                    .adb(&["exec-out", "cat", canonical])
                    .map_err(|e| e.to_string())?;
                let digest = sha256(&payload.stdout);
                let check = device.shell(&format!("sha256sum '{canonical}'"))?;
                let check = String::from_utf8_lossy(&check.stdout);
                if payload.status.success()
                    && check.split_whitespace().next() == Some(digest.as_str())
                {
                    verified = Some((digest, payload.stdout));
                    break;
                }
            }
            let (digest, payload) =
                verified.ok_or_else(|| format!("snapshot não confirmado: {canonical}"))?;
            if include_str!("bionic.lock")
                .lines()
                .filter_map(|row| row.split_once("  "))
                .find(|(_, p)| *p == canonical)
                .is_some_and(|(expected, _)| digest != expected)
            {
                return Err(format!("revisão divergente: {canonical}"));
            }
            let destination = directory.join(canonical.trim_start_matches('/'));
            fs::create_dir_all(destination.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::write(destination, payload).map_err(|e| e.to_string())?;
            entries.push_str(&format!("file {canonical} {digest}\n"));
            if canonical.ends_with(".so") {
                let output =
                    device.shell(&format!("{DEVICE_DIR}/aether-ref fs-info '{canonical}'"))?;
                let stats = std::str::from_utf8(&output.stdout)
                    .map_err(|e| e.to_string())?
                    .trim();
                if stats.len() != 240 || !stats.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(format!("statfs inválido: {canonical}"));
                }
                entries.push_str(&format!("fs {canonical} {stats}\n"));
            }
        }
        if canonical != path {
            entries.push_str(&format!("alias {path} {canonical}\n"));
        }
    }
    fs::write(directory.join("manifest.txt"), entries).map_err(|e| e.to_string())
}
