//! Read-only projection of private system data from session-owned handles.
//! Android access vectors come from the pinned enforcing policy of the caller.
use super::{Descriptors, FileResource};
use std::{collections::BTreeSet, fs::File, io, os::unix::fs::MetadataExt, sync::Arc};

const SYSTEM_UID: u32 = 1000;
const DIRECTORY_CLASS: u16 = 8;
const FILE_CLASS: u16 = 6;
// Bit positions are the reference selinuxfs permission numbers minus one.
const READ_OPEN_GETATTR: u32 = (1 << 1) | (1 << 18) | (1 << 4);
const SEARCH: u32 = 1 << 28;

impl Descriptors {
    pub(in crate::subsystems::linux) fn publish_system_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self.binder_domain().ok_or_else(denied)?;
        if !crate::platforms::process::is_initial_thread()
            || !domain.is_system_server()
            || domain.uid() != SYSTEM_UID
        {
            return Err(denied());
        }
        for (class, required) in [
            (DIRECTORY_CLASS, READ_OPEN_GETATTR | SEARCH),
            (FILE_CLASS, READ_OPEN_GETATTR),
        ] {
            let query = format!(
                "{} u:object_r:system_data_file:s0 {class} {required:x}",
                domain.security_context()
            );
            // The session builder runs on the initial thread, whose Linux TID is its PID.
            let response = domain.compute_access(
                i64::from(crate::platforms::process::pid()),
                query.as_bytes(),
            )?;
            let allowed = std::str::from_utf8(&response)
                .ok()
                .and_then(|text| text.split_whitespace().next())
                .and_then(|word| u32::from_str_radix(word, 16).ok())
                .ok_or_else(denied)?;
            if allowed & required != required {
                return Err(denied());
            }
        }
        if !path.starts_with(b"/data/system/")
            || !super::exports::absolute(path)
            || self.has_path(path)
            || children.len() > 1024
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let stat = directory.metadata()?;
        if !stat.is_dir() || stat.mode() & 0o7777 != 0o700 {
            return Err(denied());
        }
        let mut names = BTreeSet::new();
        let mut entries = Vec::new();
        for (name, file) in children {
            if name.is_empty()
                || name.len() > 255
                || name.contains(&0)
                || name.contains(&b'/')
                || matches!(name.as_slice(), b"." | b"..")
                || !names.insert(name.clone())
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let child_path = [path, b"/", &name].concat();
            let meta = file.metadata()?;
            if self.has_path(&child_path)
                || !crate::platforms::unix_rights::read_only_regular(&file)?
                || meta.nlink() != 1
                || meta.mode() & 0o7777 != 0o600
            {
                return Err(denied());
            }
            entries.push((child_path, file, 0o100600));
        }
        entries.push((path.to_vec(), directory, 0o40700));
        let make_entry = |file, mode| FileResource {
            file: Arc::new(file),
            owner: Some((SYSTEM_UID, SYSTEM_UID)),
            private_mode: Some(mode),
            transferable: false,
            observed_inode: None,
        };
        for (name, file, mode) in entries {
            self.exports.insert(name, make_entry(file, mode));
        }
        self.private_directories
            .insert(path.to_vec(), names.into_iter().collect());
        Ok(())
    }
}
