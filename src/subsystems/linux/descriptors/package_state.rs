//! The files PackageManager keeps under `/data/system`. Its settings are verity
//! records; the package list is a plain file other Android components read.
use super::{
    Content, Descriptors, O_PATH,
    private_directory::{CHANGE_FILE, FILE_CLASS, READ_OPEN_GETATTR, SYSTEM_UID, WRITE},
    protected::Restored,
};
use crate::linux::Pending;
use std::{collections::BTreeSet, fs::File, io};

// AID_PACKAGE_INFO, one of the supplementary groups ZygoteInit gives system_server.
const PACKAGE_INFO_GID: u32 = 1032;
const UNCHANGED: u32 = u32::MAX;
const LIST: &[u8] = b"/data/system/packages.list";
const LIST_STAGING: &[u8] = b"/data/system/packages.list.tmp";
const LIST_MODE: u32 = 0o640;
const LIST_LABEL: &str = "u:object_r:packages_list_file:s0";

fn is_list(path: &[u8]) -> bool {
    path == LIST || path == LIST_STAGING
}

/// The mode Settings gives the package list before it commits it.
pub(super) fn settled_mode(path: &[u8]) -> Option<u32> {
    is_list(path).then_some(LIST_MODE)
}

/// The label each file of the grant is created with. `None` stands for the
/// label the policy derives from the directory.
pub(super) fn creation_label(path: &[u8]) -> Option<&'static str> {
    is_list(path).then_some(LIST_LABEL)
}

impl Descriptors {
    /// Names PackageManager may use in `/data/system`, and the records that
    /// the integrity store already holds for them.
    pub(super) fn grant_package_files(
        &mut self,
        system: &File,
    ) -> io::Result<(BTreeSet<Vec<u8>>, Restored)> {
        self.binder_domain()
            .ok_or(io::ErrorKind::PermissionDenied)?
            .require_initial_access(
                LIST_LABEL,
                FILE_CLASS,
                READ_OPEN_GETATTR | WRITE | CHANGE_FILE,
            )?;
        let (mut names, restored) = self.restore_package_records(system)?;
        for path in [LIST, LIST_STAGING] {
            let name = path.rsplit(|&b| b == b'/').next().expect("file name");
            match crate::platforms::private_files::open(system, name, true, false, false) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
                Ok(_) => return Err(io::ErrorKind::PermissionDenied.into()),
            }
            names.insert(name.to_vec());
        }
        Ok((names, restored))
    }

    /// fchown of the package list to the group its readers belong to. The owner
    /// may hand a file to one of its own groups without CAP_CHOWN.
    pub(in crate::subsystems::linux) fn chown_private(
        &mut self,
        fd: i32,
        uid: u32,
        gid: u32,
    ) -> Result<i64, Pending> {
        let Some(d) = self.opened.get(&fd) else {
            return Ok(-9);
        };
        if d.status_flags & O_PATH != 0 {
            return Ok(-9);
        }
        if let Some(outcome) = self.volume_set_open_owner(fd, uid, gid) {
            return Ok(outcome);
        }
        let Content::File(f) = &d.content else {
            return Err(Pending("fchown fora da lista de pacotes"));
        };
        if !f.private_regular() || !is_list(&d.name) {
            return Err(Pending("fchown fora da lista de pacotes"));
        }
        // A path may have been replaced since open. Mutate only the entry
        // whose inode we verify, then propagate to its open aliases.
        let Some(current) = self.exports.get_mut(&d.name) else {
            return Ok(-1);
        };
        if ![SYSTEM_UID, UNCHANGED].contains(&uid)
            || ![SYSTEM_UID, PACKAGE_INFO_GID, UNCHANGED].contains(&gid)
            || current.observed_inode != f.observed_inode
        {
            return Ok(-1);
        }
        if gid == UNCHANGED {
            return Ok(0);
        }
        let key = f.observed_inode;
        let owner = Some((SYSTEM_UID, gid));
        current.owner = owner;
        for desc in self.opened.values_mut() {
            if let Content::File(file) = &mut desc.content
                && file.observed_inode == key
            {
                file.owner = owner;
            }
        }
        Ok(0)
    }
}
