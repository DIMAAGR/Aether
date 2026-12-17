//! Diagnostic snapshot of immutable names before entering the app worker.
//! No guest-controlled insertion or locking on the file access path.
use super::{Counts, Relaxed};
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    sync::{OnceLock, atomic::AtomicU64},
};

const GROUPS: [&str; 4] = ["hwui", "dso", "jar", "dex"];
struct Entry {
    group: usize,
    opens: AtomicU64,
    io: Counts,
}
type Index = HashMap<Vec<u8>, Entry>;
static INDEX: OnceLock<Index> = OnceLock::new();

fn index<'a>(names: impl Iterator<Item = &'a [u8]>, closure: &str) -> Index {
    let hwui: HashSet<_> = closure.lines().map(str::as_bytes).collect();
    names
        .filter_map(|name| {
            let group = if hwui.contains(name) {
                0
            } else if name.ends_with(b".so") {
                1
            } else if name.ends_with(b".jar") {
                2
            } else if name.ends_with(b".dex") {
                3
            } else {
                return None;
            };
            Some((
                name.to_vec(),
                Entry {
                    group,
                    opens: AtomicU64::new(0),
                    io: Counts::default(),
                },
            ))
        })
        .collect()
}

pub(in crate::subsystems::linux) fn enable<'a>(
    names: impl Iterator<Item = &'a [u8]>,
    closure: &str,
) {
    INDEX.get_or_init(|| index(names, closure));
}

pub(in crate::subsystems::linux) fn opened(name: &[u8]) {
    if let Some(entry) = INDEX.get().and_then(|i| i.get(name)) {
        entry.opens.fetch_add(1, Relaxed);
    }
}

pub(super) fn record(name: &[u8], length: usize, mapped: bool) {
    if let Some(entry) = INDEX.get().and_then(|i| i.get(name)) {
        entry.io.record(length, mapped);
    }
}

fn totals(index: &Index) -> [[u64; 9]; 4] {
    let mut sums = [[0; 9]; 4];
    for entry in index.values() {
        let opens = entry.opens.load(Relaxed);
        let reads = entry.io.reads.load(Relaxed);
        let maps = entry.io.maps.load(Relaxed);
        let values = [
            1,
            u64::from(opens > 0),
            u64::from(reads > 0),
            u64::from(maps > 0),
            opens,
            reads,
            entry.io.bytes.load(Relaxed),
            maps,
            entry.io.mapped.load(Relaxed),
        ];
        for (sum, value) in sums[entry.group].iter_mut().zip(values) {
            *sum += value;
        }
    }
    sums
}

pub(super) fn sample(fd: i32, bytes: &[u8]) {
    let Some(index) = INDEX.get() else { return };
    if fd != 1 {
        return;
    }
    let stage = if bytes.starts_with(b"visual: observing ") {
        "observing"
    } else if bytes.starts_with(b"visual: destroyed finishing ") {
        "destroyed"
    } else {
        return;
    };
    for (group, [files, opened, read, mapped, opens, reads, bytes, maps, span]) in
        GROUPS.into_iter().zip(totals(index))
    {
        let row = format!(
            "visual-io {stage} {group} {files} {opened} {read} {mapped} {opens} {reads} {bytes} {maps} {span}\n"
        );
        let _ = std::io::stderr().lock().write_all(row.as_bytes());
    }
}

#[test]
fn distinct_counts_only_include_exported_names() {
    let names = ["a.so", "b.so", "c.jar", "d.dex", "x", "c.jar"];
    let index = index(names.iter().map(|s| s.as_bytes()), "a.so\nmissing.so");
    assert_eq!(index.len(), 4);
    let a = &index[b"a.so".as_slice()];
    a.opens.fetch_add(2, Relaxed);
    a.io.record(7, false);
    a.io.record(0, false);
    a.io.record(16384, true);
    let rows = totals(&index);
    assert_eq!(rows[0], [1, 1, 1, 1, 2, 2, 7, 1, 16384]);
    for row in &rows[1..] {
        assert_eq!(*row, [1, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
}
