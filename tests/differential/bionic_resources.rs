//! Snapshot dos arquivos consumidos pelo bootstrap na referência confirmada.
use super::{DEVICE_DIR, Device, root, sha256};
use std::{collections::BTreeSet, fs, path::Path};

const RESOURCES: &str = include_str!("bionic-resources.txt");

// Intervalos PT_GNU_RELRO em offsets do arquivo, arredondados às páginas
// do convidado. Conferidos com llvm-readelf no binário identificado pelo SHA.
fn relro(hash: &str) -> Option<std::ops::Range<u64>> {
    Some(match hash {
        "1c793885eb53259c0777f235161ca21667cbf57f786ec0a2edd65a3cc535b3c5" => 0xd0000..0xd4000,
        "4841d2c7d1959019ccbdb252a9b844bd874f7c9c53003189353b18cd69bef747" => 0x8000..0xc000,
        "9cc799be57e74ba89f62cc264389d88db99f14f2444ff600fb2ea3804f1747c0" => 0x38000..0x3c000,
        "1207b665253e04fb609064eb273f54d779138900a63cb7f6660c66b06a51b322" => 0x8000..0xc000,
        "794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195" => 0xfc000..0x108000,
        "b49b489d32cebfb10038af34dc83fbcfba86319aa75c0532c56362ecc63d6ef6"
        | "e39eaa11ffae72d9c49d8a450719a819238a1824a1b0e645e982010fabed19a0" => 0..0x4000,
        _ => return aether::execution::process::art_file_relro(hash),
    })
}

fn resources() -> impl Iterator<Item = (&'static str, &'static str)> {
    RESOURCES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_once(' ').expect("recurso e caminho"))
}

fn directory() -> std::path::PathBuf {
    root().join("target/differential/bionic/files")
}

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

pub(super) fn publish(pie: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let exe = format!("{DEVICE_DIR}/entry_bionic.so");
    publish_snapshot(&directory())?;
    publish_executable(pie, &exe)
}

pub(super) fn decode_filesystem(bytes: &str) -> Result<[u8; 120], Box<dyn std::error::Error>> {
    if bytes.len() != 240 || !bytes.is_ascii() {
        return Err("metadados de filesystem inválidos no snapshot Bionic".into());
    }
    let mut stat = [0; 120];
    for (index, value) in stat.iter_mut().enumerate() {
        *value = u8::from_str_radix(&bytes[2 * index..2 * index + 2], 16)?;
    }
    Ok(stat)
}

pub(super) fn filesystem(
    directory: &Path,
    name: &str,
) -> Result<[u8; 120], Box<dyn std::error::Error>> {
    let manifest = fs::read_to_string(directory.join("manifest.txt"))?;
    let bytes = manifest
        .lines()
        .find_map(|line| {
            let (prefix, bytes) = line.rsplit_once(' ')?;
            (prefix.strip_prefix("fs ") == Some(name)).then_some(bytes)
        })
        .ok_or("filesystem ausente no snapshot Bionic")?;
    decode_filesystem(bytes)
}

pub(super) fn publish_snapshot(directory: &Path) -> Result<(), Box<dyn std::error::Error>> {
    publish_snapshot_except(directory, &[])
}

pub(super) fn publish_snapshot_except(
    directory: &Path,
    mutable_areas: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    use aether::linux::{
        publish_file_alias, publish_readonly_file, publish_readonly_file_with_owner,
    };
    use std::io::{Read, Seek};
    for line in fs::read_to_string(directory.join("manifest.txt"))?.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            ["dir", name] => publish_readonly_file(
                name.as_bytes(),
                fs::File::open(directory.join(name.trim_start_matches('/')))?,
            )?,
            ["dir", name, uid, gid] => {
                let file = fs::File::open(directory.join(name.trim_start_matches('/')))?;
                if !file.metadata()?.is_dir() {
                    return Err(format!("diretório de sessão esperado: {name}").into());
                }
                publish_readonly_file_with_owner(
                    name.as_bytes(),
                    file,
                    uid.parse()?,
                    gid.parse()?,
                )?;
            }
            ["dir", name, uid, gid, mode] => {
                let file = fs::File::open(directory.join(name.trim_start_matches('/')))?;
                if !file.metadata()?.is_dir() {
                    return Err(format!("diretório de sessão esperado: {name}").into());
                }
                aether::linux::publish_system_image_node(
                    name.as_bytes(),
                    file,
                    uid.parse()?,
                    gid.parse()?,
                    u32::from_str_radix(mode, 8)?,
                )?;
            }
            ["file", name, ..] if mutable_areas.contains(name) => {}
            ["file", name, digest, ownership @ ..] => {
                let mut file = fs::File::open(directory.join(name.trim_start_matches('/')))?;
                let mut data = Vec::new();
                file.read_to_end(&mut data)?;
                if sha256(&data) != *digest {
                    return Err(format!("snapshot local divergente: {name}").into());
                }
                file.rewind()?;
                match ownership {
                    [] => publish_readonly_file(name.as_bytes(), file)?,
                    [uid, gid] => publish_readonly_file_with_owner(
                        name.as_bytes(),
                        file,
                        uid.parse()?,
                        gid.parse()?,
                    )?,
                    // A verified system image node keeps its Android permission bits.
                    [uid, gid, mode] => aether::linux::publish_system_image_node(
                        name.as_bytes(),
                        file,
                        uid.parse()?,
                        gid.parse()?,
                        u32::from_str_radix(mode, 8)?,
                    )?,
                    _ => return Err("posse inválida no snapshot Bionic".into()),
                }
                if let Some(relro) = relro(digest) {
                    aether::linux::publish_file_relro(name.as_bytes(), relro)?;
                }
            }
            ["alias", name, target] => publish_file_alias(name.as_bytes(), target.as_bytes())?,
            ["fs", name, bytes] => {
                aether::linux::publish_filesystem(name.as_bytes(), decode_filesystem(bytes)?)?;
            }
            _ => return Err("linha inválida no snapshot Bionic".into()),
        }
    }
    Ok(())
}

pub(super) fn publish_executable(pie: &Path, exe: &str) -> Result<(), Box<dyn std::error::Error>> {
    use aether::linux::{publish_file_alias, publish_readonly_file};
    publish_readonly_file(exe.as_bytes(), fs::File::open(pie)?)?;
    publish_file_alias(b"/proc/self/exe", exe.as_bytes())?;
    Ok(())
}
