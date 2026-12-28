//! Packages made here, with nothing of Google in them.

use super::*;
use crate::shared::codecs::json::Json;
use crate::shared::codecs::lzip::tests::compress;
use crate::shared::codecs::{tar, zip};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const PROPERTIES: &[u8] = b"# begin addon properties\nro.addon.type=gapps\nro.addon.arch=arm64\nro.addon.sdk=30\nro.addon.platform=11.0\nro.addon.open_type=nano\nro.addon.open_version=20220215\n# end addon properties\n";

struct Package(PathBuf);

impl Package {
    fn new(bytes: &[u8]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("aether-gapps-{}-{next}.bin", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes).unwrap();
        Self(path)
    }

    fn open(&self) -> Result<Distribution, GappsError> {
        Distribution::open(File::open(&self.0).unwrap())
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn component(files: &[(&str, &[u8])]) -> Vec<u8> {
    let records: Vec<_> = files
        .iter()
        .map(|&(name, data)| (name, b'0', data))
        .collect();
    compress(&tar::tests::build(&records))
}

/// A ZIP with what makes it Open GApps, and these entries.
fn package(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut all: Vec<(&str, &[u8], bool)> = vec![
        ("g.prop", PROPERTIES, true),
        ("installer.sh", b"exit 1", true),
    ];
    all.extend(entries.iter().map(|&(name, data)| (name, data, false)));
    zip::tests::build(&all)
}

fn apk(signed: bool) -> Vec<u8> {
    let mut zip = zip::tests::build(&[("AndroidManifest.xml", b"<x/>", true)]);
    let at = zip.len() - 6;
    let offset = u32::from_le_bytes(zip[at..at + 4].try_into().unwrap());
    if signed {
        zip[at..at + 4].copy_from_slice(&(offset + 16).to_le_bytes());
        let offset = offset as usize;
        zip.splice(offset..offset, *b"APK Sig Block 42");
    }
    zip
}

fn failure(bytes: &[u8]) -> GappsError {
    let package = Package::new(bytes);
    match package.open() {
        Err(error) => error,
        Ok(found) => found.inventory(|_, _| {}).unwrap_err(),
    }
}

/// The kind of failure of a package whose only component is `bytes`.
fn failure_of(bytes: &[u8]) -> ErrorKind {
    failure(&package(&[("Core/a-all.tar.lz", bytes)])).kind
}

#[test]
fn a_package_is_listed_and_opened_on_demand() {
    let (whole, rebuilt) = (apk(true), apk(false));
    let core = component(&[
        ("a-all/nodpi/priv-app/A/A.apk", &whole),
        ("a-all/480/priv-app/A/A.apk", &rebuilt),
        ("a-all/common/etc/sysconfig/a.xml", b"<config/>"),
    ]);
    let more = component(&[
        ("b-all/common/framework/b.jar", b"jar"),
        ("b-all/common/lib64/libb.so", b"elf"),
        ("b-all/common/product/overlay/O.apk", &rebuilt),
        ("b-all/common/usr/srec/en-US/x", b"voice"),
    ]);
    let bytes = package(&[("Core/a-all.tar.lz", &core), ("GApps/b-all.tar.lz", &more)]);
    let package = Package::new(&bytes);
    let found = package.open().unwrap();
    assert_eq!(found.properties().variant, "nano");
    assert_eq!(found.properties().sdk, 30);
    assert_eq!(found.outside(), ["g.prop", "installer.sh"]);
    let names: Vec<_> = found.components().iter().map(|c| &*c.name).collect();
    assert_eq!(names, ["a-all", "b-all"]);

    let first = &found.components()[0];
    let items = found.inspect(first).unwrap();
    assert_eq!(items[0].kind, Kind::App { signed: true });
    assert_eq!(items[1].kind, Kind::App { signed: false });
    assert_eq!(items[2].kind, Kind::Configuration);
    let mut copied = Vec::new();
    assert_eq!(
        found
            .copy(first, "nodpi/priv-app/A/A.apk", &mut copied)
            .unwrap(),
        whole.len() as u64
    );
    assert_eq!(copied, whole);
    let missing = found.copy(first, "nodpi/B.apk", &mut copied).unwrap_err();
    assert_eq!(missing.kind, ErrorKind::Unknown);

    let mut steps = Vec::new();
    let all = found
        .inventory(|done, c| steps.push((done, c.name.clone())))
        .unwrap();
    assert_eq!(steps, [(0, "a-all".into()), (1, "b-all".into())]);
    assert_eq!(all.items.len(), 7);
    assert_eq!(all.count(Group::Candidate), 1);
    assert_eq!(all.count(Group::NeedsOriginal), 1);
    assert_eq!(all.count(Group::SystemConfiguration), 2);
    assert_eq!(all.count(Group::Unsupported), 3);
    let alternatives = all.alternatives();
    assert_eq!(alternatives.len(), 1);
    assert_eq!(alternatives["priv-app/A/A.apk"].len(), 2);

    let text = all.to_text();
    assert!(text.contains("Open GApps nano") && text.contains("Sem suporte: 3"));
    let Some(Json::Object(fields)) = Json::parse(all.to_json().as_bytes()) else {
        panic!("{}", all.to_json());
    };
    let items = fields.iter().find(|(name, _)| name == "items").unwrap();
    assert!(matches!(&items.1, Json::Array(items) if items.len() == 7));
    assert!(
        std::fs::read(&package.0).unwrap() == bytes,
        "the ZIP changed"
    );
}

#[test]
fn other_archives_are_refused_with_the_reason() {
    let build = |names: &[&str]| {
        let entries: Vec<_> = names.iter().map(|&name| (name, &b"x"[..], false)).collect();
        failure(&zip::tests::build(&entries)).kind
    };
    assert_eq!(failure(&apk(true)).kind, ErrorKind::Apk);
    // An APK stays an APK whatever else it carries.
    let core = component(&[("a-all/common/x", b"x")]);
    let both = package(&[
        ("AndroidManifest.xml", b"<x/>"),
        ("Core/a-all.tar.lz", &core),
    ]);
    assert_eq!(failure(&both).kind, ErrorKind::Apk);
    assert_eq!(build(&["photo.jpg"]), ErrorKind::Unknown);
    assert_eq!(build(&["installer.sh", "g.prop"]), ErrorKind::Unknown);
    assert_eq!(
        failure(b"not a zip, whatever its name says").kind,
        ErrorKind::Corrupt
    );

    const UPDATER: &str = "META-INF/com/google/android/update-binary";
    let mind = zip::tests::build(&[
        ("build.prop", b"arch=arm64\n", false),
        ("system/product/app/A/A.apk", b"x", false),
        (UPDATER, b"ui_print \"MindTheGapps installer\"", true),
    ]);
    let mind = failure(&mind);
    assert_eq!(mind.kind, ErrorKind::Unsupported);
    assert!(mind.message.contains("MindTheGapps"));
    assert_eq!(
        build(&[UPDATER, "AppSet/Core/x.zip"]),
        ErrorKind::Unsupported
    );

    // Another compression that its build script knows.
    let xz = failure(&package(&[("Core/a-all.tar.xz", b"x")]));
    assert_eq!(xz.kind, ErrorKind::Unsupported);
    assert_eq!(failure(&package(&[])).kind, ErrorKind::Corrupt);
}

#[test]
fn unsafe_content_is_refused() {
    let one =
        |name: &str, kind: u8| failure_of(&compress(&tar::tests::build(&[(name, kind, b"")])));
    for name in ["/a-all/x/y", "a-all/../../x", "../x"] {
        assert_eq!(one(name, b'0'), ErrorKind::Unsafe, "{name}");
    }
    assert_eq!(one("a-all/x/link", b'1'), ErrorKind::Unsafe);
    assert_eq!(one("a-all/x/link", b'2'), ErrorKind::Unsafe);
    assert_eq!(one("a-all/x/\x1b[2J", b'0'), ErrorKind::Unsafe);
    assert_eq!(one("b-all/x/y", b'0'), ErrorKind::Unsupported);
    assert_eq!(one("a-all", b'0'), ErrorKind::Unsupported);
    assert_eq!(failure(&package(&[("../x", b"")])).kind, ErrorKind::Unsafe);
    assert_eq!(failure(&package(&[("/x", b"")])).kind, ErrorKind::Unsafe);
    assert_eq!(failure(&package(&[("x\n", b"")])).kind, ErrorKind::Unsafe);
}

#[test]
fn damage_is_noticed_in_every_layer() {
    let good = component(&[("a-all/common/x", b"content")]);
    assert_eq!(failure_of(&good[..good.len() - 1]), ErrorKind::Corrupt);
    let mut sum = good.clone();
    let at = sum.len() - 20;
    sum[at] ^= 1;
    assert_eq!(failure_of(&sum), ErrorKind::Corrupt);
    assert_eq!(failure_of(b"not lzip"), ErrorKind::Corrupt);
    assert_eq!(failure_of(&component(&[])), ErrorKind::Corrupt);

    let zip = package(&[("Core/a-all.tar.lz", &good)]);
    for len in [zip.len() - 1, zip.len() / 2, 0] {
        assert_eq!(failure(&zip[..len]).kind, ErrorKind::Corrupt, "{len}");
    }
    let mut outer = zip.clone();
    let start = (zip.windows(4)).position(|w| w == b"LZIP").unwrap();
    // Unnoticed by lzip, whose dictionary may be larger than needed.
    outer[start + 5] = 0x18;
    assert_eq!(failure(&outer).kind, ErrorKind::Corrupt);
}

#[test]
fn the_same_file_twice_must_be_the_same() {
    let same = component(&[("a-all/common/x", b"one"), ("a-all/common/x", b"one")]);
    let package_ = Package::new(&package(&[("Core/a-all.tar.lz", &same)]));
    let all = package_.open().unwrap().inventory(|_, _| {}).unwrap();
    assert_eq!(all.items.len(), 1);

    let other = component(&[("a-all/common/x", b"one"), ("a-all/common/x", b"two")]);
    assert_eq!(failure_of(&other), ErrorKind::Conflict);

    let (one, two) = (
        component(&[("a-all/common/x", b"one")]),
        component(&[("a-all/common/x", b"two")]),
    );
    let across = package(&[("Core/a-all.tar.lz", &one), ("GApps/a-all.tar.lz", &two)]);
    assert_eq!(failure(&across).kind, ErrorKind::Conflict);
}

#[test]
fn a_file_that_changes_while_open_is_noticed() {
    let good = component(&[("a-all/common/x", b"content")]);
    let package = Package::new(&package(&[("Core/a-all.tar.lz", &good)]));
    let found = package.open().unwrap();
    let file = File::options().write(true).open(&package.0).unwrap();
    file.set_modified(std::time::UNIX_EPOCH).unwrap();
    let error = found.inspect(&found.components()[0]).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Changed);
}

#[test]
fn an_abusive_size_is_refused() {
    let bomb = crate::shared::codecs::lzip::tests::compress_run(&[0], 70 << 20);
    assert_eq!(failure_of(&bomb), ErrorKind::Limit);
    // As a file: the header is honest and the content is only zeros.
    let mut head = tar::tests::build(&[("a-all/common/x", b'0', &[1; 512])]);
    head.truncate(512);
    head[124..135].copy_from_slice(format!("{:011o}", 200u64 << 20).as_bytes());
    head[148..156].fill(b' ');
    let sum: u32 = head.iter().map(|&b| u32::from(b)).sum();
    head[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let bomb = crate::shared::codecs::lzip::tests::compress_run(&head, (200 << 20) + 1024);
    assert_eq!(failure_of(&bomb), ErrorKind::Limit);
}
