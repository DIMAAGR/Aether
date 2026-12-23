//! Changes an app asks for in paths that no grant covers.
//!
//! Android has its system image mounted read-only and keeps every other
//! directory for its owner. Such a change ends with an errno and the app goes
//! on. Nothing here looks at the Mac: the answer comes from the path and from
//! the files published to the process. Compared with Android 15 by the steps
//! `foreign` of the Storage Probe.
use super::{CharacterDevice, Descriptors};

const EPERM: i64 = -1;
const ENOENT: i64 = -2;
const EACCES: i64 = -13;
const EBUSY: i64 = -16;
const EEXIST: i64 = -17;
const EXDEV: i64 = -18;
const EISDIR: i64 = -21;
const EROFS: i64 = -30;

const O_CREAT: u32 = 0x40;
const O_EXCL: u32 = 0x80;
const O_TRUNC: u32 = 0x200;

const FIRST_APP_UID: u32 = 10000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::subsystems::linux) enum Change {
    /// mkdirat.
    Directory,
    /// openat, with its flags.
    Open(u32),
    /// The mode, owner, times or extended attributes.
    Attributes,
    /// unlinkat, of a file or of a directory.
    Remove,
    SymbolicLink,
    HardLink,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Directory,
    File,
}

/// Mounts of the reference that are not its read-only image.
const WRITABLE: [&[u8]; 14] = [
    b"acct",
    b"apex",
    b"cache",
    b"config",
    b"data",
    b"debug_ramdisk",
    b"dev",
    b"linkerconfig",
    b"metadata",
    b"mnt",
    b"proc",
    b"sdcard",
    b"storage",
    b"sys",
];

/// Directories of every Android 15, published to the process or not.
const DIRECTORIES: [&[u8]; 26] = [
    b"/",
    b"/apex",
    b"/cache",
    b"/data",
    b"/data/app",
    b"/data/data",
    b"/data/local",
    b"/data/local/tmp",
    b"/data/misc",
    b"/data/system",
    b"/data/user",
    b"/data/user/0",
    b"/data/user_de",
    b"/data/user_de/0",
    b"/dev",
    b"/metadata",
    b"/mnt",
    b"/odm",
    b"/proc",
    b"/product",
    b"/storage",
    b"/sys",
    b"/system",
    b"/system/bin",
    b"/system_ext",
    b"/vendor",
];

/// The first component: enough to tell one mount from another here.
fn mount(path: &[u8]) -> &[u8] {
    let first = path[1..].split(|byte| *byte == b'/').next();
    first
        .filter(|first| WRITABLE.contains(first))
        .unwrap_or_default()
}

/// What refuses a change on the mount of `path`.
fn refusal(path: &[u8]) -> i64 {
    if mount(path).is_empty() {
        EROFS
    } else {
        EACCES
    }
}

fn parent(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|byte| *byte == b'/') {
        Some(0) | None => b"/",
        Some(at) => &path[..at],
    }
}

/// An absolute path without `.`, `..` or repeated slashes. None for a path
/// that is empty or whose working directory is unknown.
fn plain(path: &[u8]) -> Option<Vec<u8>> {
    let mut whole = Vec::new();
    if !path.starts_with(b"/") {
        let first = path.split(|byte| *byte == b'/').next()?;
        if first.is_empty() {
            return None;
        }
        whole = super::super::runtime::child_of_cwd(first)?;
        whole.extend_from_slice(&path[first.len()..]);
    }
    let path = if whole.is_empty() { path } else { &whole };
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in path.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            b".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    let mut plain = b"/".to_vec();
    plain.extend_from_slice(&parts.join(&b'/'));
    Some(plain)
}

impl Descriptors {
    /// Whether the process is an app that has nothing granted at `path`.
    fn unowned(&self, path: &[u8]) -> bool {
        self.guest_uid() >= FIRST_APP_UID && self.private_child(path).is_none()
    }

    /// Nodes that `open` admits with their own rules.
    fn opens_for_writing(&self, path: &[u8]) -> bool {
        CharacterDevice::at(path).is_some()
            || self.admits_binder_path(path)
            || self.shared_memory.as_deref() == Some(path)
            || path == super::super::binder_policy::ACCESS
            || path == super::super::creation_label::PATH
    }

    fn unowned_entry(&self, path: &[u8]) -> Option<Entry> {
        if DIRECTORIES.contains(&path) {
            return Some(Entry::Directory);
        }
        if let Some(resource) = self.by_path(path) {
            let directory = (resource.file.metadata()).is_ok_and(|metadata| metadata.is_dir());
            return Some(if directory {
                Entry::Directory
            } else {
                Entry::File
            });
        }
        if CharacterDevice::at(path).is_some() {
            return Some(Entry::File);
        }
        let below = |name: &Vec<u8>| {
            name.strip_prefix(path)
                .is_some_and(|rest| rest.starts_with(b"/"))
        };
        (self.exports.keys().any(below) || self.aliases.keys().any(below))
            .then_some(Entry::Directory)
    }

    /// The errno of a change in a path that no volume answered for, or None
    /// when this module has nothing to say about it.
    pub(in crate::subsystems::linux) fn unowned_change(
        &self,
        path: &[u8],
        change: Change,
    ) -> Option<i64> {
        if !self.unowned(path) {
            return None;
        }
        if let Change::Open(flags) = change
            && (flags & (3 | O_CREAT | O_TRUNC) == 0 || self.opens_for_writing(path))
        {
            return None;
        }
        let Some(path) = plain(path) else {
            return Some(ENOENT);
        };
        Some(self.refuse(&path, change))
    }

    fn refuse(&self, path: &[u8], change: Change) -> i64 {
        let above = parent(path);
        let Some(entry) = self.unowned_entry(path) else {
            if self.unowned_entry(above) != Some(Entry::Directory) {
                return ENOENT;
            }
            if mount(above) == b"proc" {
                return ENOENT;
            }
            let refused = refusal(above);
            return match change {
                Change::Directory | Change::SymbolicLink => refused,
                Change::Open(flags) if flags & O_CREAT != 0 => refused,
                // The kernel compares the mounts before the permission.
                Change::HardLink if refused == EACCES => EXDEV,
                Change::HardLink => refused,
                Change::Remove if refused == EROFS => refused,
                Change::Open(_) | Change::Attributes | Change::Remove => ENOENT,
            };
        };
        match change {
            Change::Directory | Change::SymbolicLink | Change::HardLink => EEXIST,
            Change::Open(flags) if flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL => EEXIST,
            Change::Open(_) if entry == Entry::Directory => EISDIR,
            Change::Open(_) | Change::Attributes => refusal(path),
            Change::Remove if path == b"/" => EBUSY,
            Change::Remove => refusal(above),
        }
    }

    /// The errno of a rename with an end that no volume answers for.
    pub(in crate::subsystems::linux) fn unowned_rename(
        &self,
        old: &[u8],
        new: &[u8],
    ) -> Result<Option<i64>, super::super::Pending> {
        let mut ends = [None, None];
        for (end, path) in ends.iter_mut().zip([old, new]) {
            if self.volume_status(path)?.is_some() {
                continue;
            }
            if !self.unowned(path) {
                return Ok(None);
            }
            let Some(path) = plain(path) else {
                return Ok(Some(ENOENT));
            };
            if self.unowned_entry(parent(&path)) != Some(Entry::Directory) {
                return Ok(Some(ENOENT));
            }
            *end = Some(path);
        }
        Ok(match ends {
            [None, None] => None,
            [Some(old), Some(new)] if mount(&old) == mount(&new) => {
                let refused = refusal(parent(&old));
                Some(if refused == EACCES && self.unowned_entry(&old).is_none() {
                    ENOENT
                } else {
                    refused
                })
            }
            _ => Some(EXDEV),
        })
    }

    /// chown by path of an app. It may only name what the file already has,
    /// or a group of its own.
    pub(in crate::subsystems::linux) fn app_owner(
        &self,
        path: &[u8],
        uid: u32,
        gid: u32,
    ) -> Result<Option<i64>, super::super::Pending> {
        const UNCHANGED: u32 = u32::MAX;
        if self.guest_uid() < FIRST_APP_UID {
            return Ok(None);
        }
        Ok(match self.volume_status(path)? {
            None => self.unowned_change(path, Change::Attributes),
            Some(Err(errno)) => Some(errno),
            Some(Ok(status)) => Some(
                if [UNCHANGED, status.owner.0].contains(&uid)
                    && [UNCHANGED, status.owner.1].contains(&gid)
                {
                    0
                } else {
                    EPERM
                },
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of the Storage Probe on Android 15.
    const REFERENCE: &str =
        include_str!("../../../../tasks/evidencias/188/storage-probe-android-without.txt");

    fn number(name: &str) -> i64 {
        match name {
            "EPERM" => EPERM,
            "ENOENT" => ENOENT,
            "EACCES" => EACCES,
            "EBUSY" => EBUSY,
            "EEXIST" => EEXIST,
            "EXDEV" => EXDEV,
            "EISDIR" => EISDIR,
            "EROFS" => EROFS,
            name => panic!("errno {name}"),
        }
    }

    #[test]
    fn a_change_without_an_owner_ends_as_on_android() {
        let mut files = Descriptors::new();
        files
            .publish(
                b"/system/build.prop",
                std::fs::File::open(file!()).unwrap(),
                None,
            )
            .unwrap();
        let mut compared = 0;
        for line in REFERENCE.lines() {
            let Some((path, outcomes)) = line
                .strip_prefix("foreign ")
                .and_then(|line| line.split_once('='))
            else {
                continue;
            };
            // /cache is closed before the lookup, and the volumes of /storage
            // are another module's.
            let skipped = ["/cache", "/storage/emulated"];
            if !path.starts_with('/') || skipped.iter().any(|mount| path.starts_with(mount)) {
                continue;
            }
            let words = outcomes.split(' ').collect::<Vec<_>>();
            let expected = |name: &str| {
                let at = words.iter().position(|word| *word == name).unwrap();
                number(words[at + 1])
            };
            for (name, change) in [
                ("mkdir", Change::Directory),
                ("create", Change::Open(O_CREAT | 2)),
                ("exclusive", Change::Open(O_CREAT | O_EXCL | 1)),
                ("truncate", Change::Open(O_TRUNC | 1)),
                ("chmod", Change::Attributes),
                ("chown", Change::Attributes),
                ("remove", Change::Remove),
                ("symlink", Change::SymbolicLink),
                ("link", Change::HardLink),
                ("setxattr", Change::Attributes),
            ] {
                let answer = files.refuse(&plain(path.as_bytes()).unwrap(), change);
                assert_eq!(answer, expected(name), "{name} {path}");
                compared += 1;
            }
        }
        assert!(compared >= 200, "{compared} outcomes compared");
    }

    #[test]
    fn a_system_process_keeps_its_own_rules() {
        let files = Descriptors::new();
        assert!(files.guest_uid() < FIRST_APP_UID);
        assert_eq!(files.unowned_change(b"/new", Change::Directory), None);
    }

    #[test]
    fn paths_are_walked_before_they_are_judged() {
        assert_eq!(
            plain(b"//system/./bin/../new/").as_deref(),
            Some(&b"/system/new"[..])
        );
        assert_eq!(plain(b"/../..").as_deref(), Some(&b"/"[..]));
        assert_eq!(plain(b""), None);
    }
}
