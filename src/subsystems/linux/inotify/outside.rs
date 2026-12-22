//! Changes that somebody else makes in a watched directory of the shared
//! storage: the Finder, another Mac app or another Android app.
//!
//! The operations of this process report themselves. For the others macOS only
//! says that a directory changed, so the names are compared with the last ones
//! seen. What happens inside a file is not noticed.
use super::{CREATE, DELETE, ISDIR, MOVED_FROM, MOVED_TO};
use crate::platforms::{directory_changes::DirectoryChanges, private_files};
use std::{collections::BTreeMap, fs::File, io, os::fd::AsRawFd, os::unix::fs::MetadataExt};

/// Each one keeps a descriptor open. Later ones only see this process.
const MAX_DIRECTORIES: usize = 256;

type Names = BTreeMap<Vec<u8>, (u64, u32)>;

struct Followed {
    directory: File,
    names: Names,
}

#[derive(Default)]
pub(super) struct Outside {
    followed: BTreeMap<(u64, u64), Followed>,
}

pub(super) struct Change {
    pub(super) inode: (u64, u64),
    pub(super) mask: u32,
    pub(super) name: Vec<u8>,
    /// A rename shows as two changes with the same inode.
    pub(super) moved: Option<u64>,
}

fn seen(directory: &File, name: &[u8]) -> Option<(u64, u32)> {
    let metadata = private_files::entry(directory, name).ok()?.metadata;
    let kind = if metadata.is_dir() { ISDIR } else { 0 };
    Some((metadata.ino(), kind))
}

fn names(directory: &File) -> io::Result<Names> {
    Ok(private_files::entries(directory)?
        .into_iter()
        .filter_map(|(name, _)| seen(directory, &name).map(|found| (name, found)))
        .collect())
}

impl Outside {
    pub(super) fn follow(
        &mut self,
        changes: &DirectoryChanges,
        inode: (u64, u64),
        directory: File,
    ) -> io::Result<()> {
        if self.followed.len() >= MAX_DIRECTORIES || self.followed.contains_key(&inode) {
            return Ok(());
        }
        changes.follow(&directory)?;
        let names = names(&directory)?;
        self.followed.insert(inode, Followed { directory, names });
        Ok(())
    }

    pub(super) fn forget(&mut self, inode: (u64, u64)) {
        self.followed.remove(&inode);
    }

    /// This process changed `name` and says so itself.
    pub(super) fn own_change(&mut self, inode: (u64, u64), name: &[u8]) {
        if let Some(followed) = self.followed.get_mut(&inode) {
            match seen(&followed.directory, name) {
                Some(found) => followed.names.insert(name.to_vec(), found),
                None => followed.names.remove(name),
            };
        }
    }

    /// What the others changed since the last call.
    pub(super) fn collect(&mut self, changes: &DirectoryChanges) -> Vec<Change> {
        let mut found = Vec::new();
        while let Some(fd) = changes.next() {
            let Some((&inode, followed)) = (self.followed.iter_mut())
                .find(|(_, followed)| followed.directory.as_raw_fd() == fd)
            else {
                continue;
            };
            let Ok(now) = names(&followed.directory) else {
                continue;
            };
            let before = std::mem::replace(&mut followed.names, now);
            let now = &followed.names;
            let gone = before.iter().filter(|(name, _)| !now.contains_key(*name));
            let new = now
                .iter()
                .filter(|(name, found)| before.get(*name).map(|old| old.0) != Some(found.0));
            let change = |name: &Vec<u8>, mask, moved| Change {
                inode,
                mask,
                name: name.clone(),
                moved,
            };
            for (name, &(file, kind)) in gone {
                let moved = now.values().any(|&(now, _)| now == file);
                let mask = if moved { MOVED_FROM } else { DELETE };
                found.push(change(name, mask | kind, moved.then_some(file)));
            }
            for (name, &(file, kind)) in new {
                // Another file under a known name is one moved over it.
                let moved =
                    before.contains_key(name) || before.values().any(|&(old, _)| old == file);
                let mask = if moved { MOVED_TO } else { CREATE };
                found.push(change(name, mask | kind, moved.then_some(file)));
            }
        }
        found
    }
}
