//! `/storage/emulated/0`, the storage that the apps of one user share.
//!
//! On r1 it is a FUSE mount: the daemon decides by path and reports the same
//! owner, group and mode for everything. The Mac user may put files here with
//! the Finder, so nothing is recorded with an inode.
use super::*;

const MOUNT: &[u8] = b"/storage/emulated";
const USER: &[u8] = b"0";
const MEDIA_RW: u32 = 1023;
const LABEL: &str = "u:object_r:fuse:s0";

/// What one app may do here. The sandbox of its process says the same.
pub(super) struct Access {
    pub(super) package: Vec<u8>,
    /// `MANAGE_EXTERNAL_STORAGE`, as it was when the process started.
    pub(super) everything: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    Nothing,
    /// Go through and ask about it, but neither list nor change it.
    Passage,
    Everything,
}

pub(super) fn identity(directory: bool) -> Identity {
    Identity {
        uid: MEDIA_RW,
        gid: MEDIA_RW,
        mode: if directory { 0o2770 } else { 0o660 },
        label: LABEL.into(),
    }
}

pub(super) fn created_label(level: &str) -> String {
    format!("u:object_r:fuse:{level}")
}

/// The path below the mount, without its aliases, `.` and `..`. Nothing here
/// is a symbolic link, so the names alone decide.
pub(super) fn resolve(path: &[u8]) -> Option<Vec<u8>> {
    let below = |prefix: &[u8]| {
        path.strip_prefix(prefix)
            .filter(|rest| rest.is_empty() || rest.starts_with(b"/"))
    };
    let rest = [b"/sdcard".as_slice(), b"/storage/self/primary"]
        .into_iter()
        .find_map(below)
        .or_else(|| below(&[MOUNT, b"/", USER].concat()))?;
    let mut parts: Vec<&[u8]> = Vec::new();
    for part in rest.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            // Above the user there is nothing for an app.
            b".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let mut whole = [MOUNT, b"/", USER].concat();
    for part in parts {
        whole.push(b'/');
        whole.extend_from_slice(part);
    }
    Some(whole)
}

impl Access {
    /// `path` as `resolve` returns it. `private_files` refuses a name whose
    /// case differs from the stored one, so comparing bytes is enough.
    pub(super) fn reach(&self, path: &[u8]) -> Reach {
        let parts: Vec<&[u8]> = path
            .split(|byte| *byte == b'/')
            .skip(MOUNT.split(|byte| *byte == b'/').count() + 1)
            .collect();
        let rest = if self.everything {
            Reach::Everything
        } else {
            Reach::Nothing
        };
        match parts.as_slice() {
            [] | [b"Android"] | [b"Android", b"media"] => {
                if self.everything {
                    Reach::Everything
                } else {
                    Reach::Passage
                }
            }
            // Not even the access to all files lists these two on r1.
            [b"Android", b"data" | b"obb"] => Reach::Passage,
            [b"Android", b"data" | b"obb" | b"media", package, ..] if *package == self.package => {
                Reach::Everything
            }
            [b"Android", b"data" | b"obb", ..] => Reach::Nothing,
            _ => rest,
        }
    }
}

impl Descriptors {
    /// `root` holds the directory of user 0. An app volume comes first: it
    /// brings the credentials and the policy of the process.
    pub(in crate::subsystems::linux) fn grant_shared_storage(
        &mut self,
        root: File,
        everything: bool,
        filesystem: [u8; 120],
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self
            .binder_domain()
            .filter(|domain| domain.is_activity_probe())
            .ok_or_else(denied)?;
        let package = domain.probe_package().ok_or_else(denied)?.to_owned();
        let policy: Policy = Box::new(move |label, class| {
            let tid = crate::subsystems::linux::threads::tid()
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            domain.access_vector(tid, label, class)
        });
        self.attach_shared_storage(root, &package, everything, filesystem, policy)
    }

    pub(super) fn attach_shared_storage(
        &mut self,
        root: File,
        package: &str,
        everything: bool,
        filesystem: [u8; 120],
        policy: Policy,
    ) -> io::Result<()> {
        let metadata = root.metadata()?;
        let private = self.volume.as_ref().filter(|v| v.scope.is_some());
        let Some(private) = private.filter(|_| {
            self.shared.is_none() && metadata.is_dir() && metadata.mode() & 0o7777 == 0o700
        }) else {
            return Err(io::ErrorKind::PermissionDenied.into());
        };
        let credentials = Credentials::app(private.credentials.uid, &private.credentials.level);
        self.shared = Some(Volume {
            scope: Some(vec![(MOUNT.to_vec(), root.try_clone()?)]),
            root,
            credentials,
            shared: Some(Access {
                package: package.as_bytes().to_vec(),
                everything,
            }),
            recovery: RefCell::default(),
            apk_reader: false,
            filesystem,
            policy,
            vectors: RefCell::default(),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
