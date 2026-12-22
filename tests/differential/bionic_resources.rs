//! Snapshot dos arquivos consumidos pelo bootstrap na referência confirmada.
use super::{DEVICE_DIR, root};
use std::{fs, path::Path};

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

pub(super) fn resources() -> impl Iterator<Item = (&'static str, &'static str)> {
    RESOURCES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_once(' ').expect("recurso e caminho"))
}

pub(super) fn directory() -> std::path::PathBuf {
    root().join("essentials/bionic/files")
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
    publish_selected(directory, mutable_areas, |_| true).map(|_| ())
}

#[derive(Default)]
pub(super) struct SnapshotCounts {
    pub files: usize,
    pub bytes: usize,
    pub jars: usize,
    pub dso: usize,
    pub dso_bytes: usize,
    pub omitted: usize,
}

pub(super) fn publish_selected(
    directory: &Path,
    mutable_areas: &[&str],
    include: fn(&str) -> bool,
) -> Result<SnapshotCounts, Box<dyn std::error::Error>> {
    let mut counts = SnapshotCounts::default();
    use aether::linux::{
        publish_file_alias, publish_readonly_file, publish_readonly_file_with_owner,
    };
    let host = |name: &str| directory.join(name.trim_start_matches('/'));
    let manifest = fs::read_to_string(directory.join("manifest.txt"))?;
    let rows: Vec<Vec<_>> = manifest
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    let wanted: Vec<_> = rows
        .iter()
        .filter_map(|words| match words.as_slice() {
            ["file", name, digest, ..] if !mutable_areas.contains(name) && include(name) => {
                Some((host(name), *digest))
            }
            _ => None,
        })
        .collect();
    // Same selection as the row that takes each result below.
    let mut verified = aether::execution::process::Artifact::Snapshot
        .open_all(&wanted)
        .into_iter();
    for words in &rows {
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
            ["file", name, _, ..] if !include(name) => counts.omitted += 1,
            ["fs", name, _] if !include(name) => {}
            ["alias", name, target] if !include(name) || !include(target) => {
                return Err("alias fora da projeção nativa".into());
            }
            ["file", name, digest, ownership @ ..] => {
                let file = verified
                    .next()
                    .ok_or("arquivo sem verificação no snapshot Bionic")?
                    .map_err(|err| format!("snapshot local divergente: {name}: {err}"))?;
                let size = usize::try_from(file.metadata()?.len())?;
                counts.files += 1;
                counts.bytes += size;
                counts.jars += usize::from(name.ends_with(".jar"));
                if name.ends_with(".so") {
                    counts.dso += 1;
                    counts.dso_bytes += size;
                }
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
                aether::linux::publish_filesystem(name.as_bytes(), decode_filesystem(bytes)?)
                    .map_err(|error| {
                        std::io::Error::new(error.kind(), format!("{name}: {error}"))
                    })?;
            }
            _ => return Err("linha inválida no snapshot Bionic".into()),
        }
    }
    Ok(counts)
}

pub(super) fn publish_executable(pie: &Path, exe: &str) -> Result<(), Box<dyn std::error::Error>> {
    use aether::linux::{publish_file_alias, publish_readonly_file};
    publish_readonly_file(exe.as_bytes(), fs::File::open(pie)?)?;
    publish_file_alias(b"/proc/self/exe", exe.as_bytes())?;
    Ok(())
}
