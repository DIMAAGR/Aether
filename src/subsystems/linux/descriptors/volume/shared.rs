//! `/storage/emulated/0`, the storage that the apps of one user share.
//!
//! On r1 it is a FUSE mount: the daemon decides by path and reports the same
//! owner, group and mode for everything. The Mac user may put files here with
//! the Finder, so nothing is recorded with an inode.
use super::*;
use crate::platforms::confinement;
use std::{cell::Cell, ffi::CStr, os::unix::net::UnixDatagram};

const MOUNT: &[u8] = b"/storage/emulated";
const USER: &[u8] = b"0";
const MEDIA_RW: u32 = 1023;
const LABEL: &str = "u:object_r:fuse:s0";

/// What one app may do here. The sandbox of its process says the same.
pub(super) struct Access {
    pub(super) package: Vec<u8>,
    /// `MANAGE_EXTERNAL_STORAGE`.
    pub(super) everything: Cell<bool>,
    /// Where the Core says that the user allowed it with the app open.
    pub(super) later: Option<UnixDatagram>,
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
    let rest = path
        .strip_prefix(b"/sdcard")
        .or_else(|| path.strip_prefix(b"/storage/self/primary"))
        .or_else(|| {
            path.strip_prefix(MOUNT)?
                .strip_prefix(b"/")?
                .strip_prefix(USER)
        })
        .filter(|rest| rest.is_empty() || rest.starts_with(b"/"))?;
    // volume_at also tries private paths. Only allocate after recognizing
    // the mount, and use the descriptor name itself as a component stack.
    let root = MOUNT.len() + 1 + USER.len();
    let mut whole = Vec::with_capacity(root + rest.len());
    whole.extend_from_slice(MOUNT);
    whole.push(b'/');
    whole.extend_from_slice(USER);
    for part in rest.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            // Above the user there is nothing for an app.
            b".." => {
                let slash = whole[root..].iter().rposition(|&byte| byte == b'/')?;
                whole.truncate(root + slash);
            }
            part => {
                whole.push(b'/');
                whole.extend_from_slice(part);
            }
        }
    }
    Some(whole)
}

/// The directories above the storage of the user, which exist with it.
pub(super) fn above_user(path: &[u8]) -> bool {
    [MOUNT, b"/storage/self"].contains(&path)
}

impl Access {
    /// The Core writes before it tells the app, so whoever knows of the
    /// access already has it.
    fn everything(&self) -> bool {
        if let (false, Some(later)) = (self.everything.get(), &self.later) {
            let mut token = [0; 2048];
            let opened = match later.recv(&mut token) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return false,
                received => received.and_then(|size| {
                    let token = CStr::from_bytes_with_nul(&token[..size])
                        .map_err(|_| io::ErrorKind::InvalidData)?;
                    confinement::accept(token)
                }),
            };
            match opened {
                Ok(()) => self.everything.set(true),
                Err(error) => eprintln!("linux: shared storage stays closed: {error}"),
            }
        }
        self.everything.get()
    }

    /// `path` as `resolve` returns it. `private_files` refuses a name whose
    /// case differs from the stored one, so comparing bytes is enough.
    pub(super) fn reach(&self, path: &[u8]) -> Reach {
        let mut parts = path
            .split(|byte| *byte == b'/')
            .skip(MOUNT.split(|byte| *byte == b'/').count() + 1);
        // A grant can arrive between parent and beyond_passage. Poll even
        // for our own files, then inspect only up to the package component.
        let everything = self.everything();
        let rest = if everything {
            Reach::Everything
        } else {
            Reach::Nothing
        };
        match (parts.next(), parts.next(), parts.next()) {
            (None, _, _) | (Some(b"Android"), None | Some(b"media"), None) => {
                if everything {
                    Reach::Everything
                } else {
                    Reach::Passage
                }
            }
            // Not even the access to all files lists these two on r1.
            (Some(b"Android"), Some(b"data" | b"obb"), None) => Reach::Passage,
            (Some(b"Android"), Some(b"data" | b"obb" | b"media"), Some(package))
                if package == self.package =>
            {
                Reach::Everything
            }
            (Some(b"Android"), Some(b"data" | b"obb"), _) => Reach::Nothing,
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
        later: Option<UnixDatagram>,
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
        if let Some(later) = &later {
            later.set_nonblocking(true)?;
        }
        let access = Access {
            package: package.into_bytes(),
            everything: Cell::new(everything),
            later,
        };
        self.attach_shared_storage(root, access, filesystem, policy)
    }

    pub(super) fn attach_shared_storage(
        &mut self,
        root: File,
        access: Access,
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
        // The shared mount owns its root. Resizing still takes writer locks
        // in private storage, so keep that separate pin for the mount's life.
        let locks = Some(private.root.try_clone()?);
        let credentials = Credentials::app(private.credentials.uid, &private.credentials.level);
        self.shared = Some(Volume {
            scope: Some(vec![(MOUNT.to_vec(), ScopeRoot::Volume)]),
            root,
            credentials,
            shared: Some(access),
            locks,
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
