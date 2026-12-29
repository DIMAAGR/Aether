//! What the observers of `MediaStore` hear when the folder changes.
//!
//! r1 compares nothing: its index is told of each change. Here the folder is
//! read again after a change, and the difference is what `MediaProvider`
//! announces, with the same URIs and flags.
use super::{Item, TYPE_AUDIO, TYPE_IMAGE, TYPE_VIDEO, VOLUME, downloaded, scan};
use crate::platforms::tree_changes::TreeChanges;
use std::{
    collections::HashMap,
    fs::File,
    io,
    os::fd::{AsFd, BorrowedFd},
};

const SYNC_TO_NETWORK: i32 = 1;
const INSERT: i32 = 4 | SYNC_TO_NETWORK;
const UPDATE: i32 = 8 | SYNC_TO_NETWORK;
const DELETE: i32 = 16 | SYNC_TO_NETWORK;

pub(in super::super) struct Observed {
    root: File,
    changes: TreeChanges,
    known: Vec<Item>,
}

/// `MediaProvider.acceptWithExpansion`.
fn expand(item: &Item, media: Option<i64>, download: bool, uris: &mut Vec<String>) {
    for volume in [VOLUME, "external"] {
        let base = format!("content://media/{volume}");
        match media {
            Some(TYPE_AUDIO) => {
                uris.push(format!("{base}/audio/media/{}", item.id));
                uris.extend(
                    ["genres", "playlists", "artists", "albums"]
                        .map(|view| format!("{base}/audio/{view}")),
                );
            }
            Some(TYPE_VIDEO) => uris.push(format!("{base}/video/media/{}", item.id)),
            Some(TYPE_IMAGE) => uris.push(format!("{base}/images/media/{}", item.id)),
            _ => {}
        }
        uris.push(format!("{base}/file/{}", item.id));
        if download {
            uris.push(format!("{base}/downloads/{}", item.id));
        }
    }
}

fn difference(old: &[Item], new: &[Item]) -> Vec<(i32, Vec<String>)> {
    let mut gone: HashMap<i64, &Item> = old.iter().map(|item| (item.id, item)).collect();
    let (mut added, mut changed, mut removed) = (Vec::new(), Vec::new(), Vec::new());
    for item in new {
        let Some(before) = gone.remove(&item.id) else {
            expand(item, item.media, downloaded(item), &mut added);
            continue;
        };
        // The time of a folder follows its files, which speak for themselves.
        if before.path == item.path
            && (item.media.is_none()
                || (before.size, before.modified) == (item.size, item.modified))
        {
            continue;
        }
        let download = downloaded(before) || downloaded(item);
        expand(before, before.media, download, &mut changed);
        if before.media != item.media {
            expand(item, item.media, download, &mut changed);
        }
    }
    if !gone.is_empty() {
        for item in old.iter().filter(|item| gone.contains_key(&item.id)) {
            expand(item, item.media, downloaded(item), &mut removed);
        }
    }
    [(INSERT, added), (UPDATE, changed), (DELETE, removed)]
        .into_iter()
        .filter(|(_, uris)| !uris.is_empty())
        .collect()
}

impl Observed {
    pub(in super::super) fn new(root: File) -> io::Result<Self> {
        // Followed before it is read, so nothing falls in between.
        let changes = TreeChanges::new(&root)?;
        let known = scan(&root)?;
        Ok(Self {
            root,
            changes,
            known,
        })
    }

    pub(in super::super) fn signal(&self) -> BorrowedFd<'_> {
        self.changes.as_fd()
    }

    /// The URIs to announce, by the flags of the announcement.
    pub(in super::super) fn news(&mut self) -> io::Result<Vec<(i32, Vec<String>)>> {
        if !self.changes.take() {
            return Ok(Vec::new());
        }
        let now = scan(&self.root)?;
        let news = difference(&self.known, &now);
        self.known = now;
        Ok(news)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: i64, path: &str, media: Option<i64>, size: i64) -> Item {
        Item {
            id,
            parent: 1,
            path: path.into(),
            size,
            modified: 7,
            added: 7,
            media,
        }
    }

    fn uris(volumes: &[&str]) -> Vec<String> {
        ["external_primary", "external"]
            .iter()
            .flat_map(|volume| {
                (volumes.iter()).map(move |rest| format!("content://media/{volume}/{rest}"))
            })
            .collect()
    }

    #[test]
    fn each_change_is_announced_with_the_uris_of_r1() {
        let before = [
            item(1, "DCIM", None, 64),
            item(2, "DCIM/a.jpg", Some(TYPE_IMAGE), 10),
            item(3, "DCIM/b.mp4", Some(TYPE_VIDEO), 10),
            item(4, "DCIM/same.jpg", Some(TYPE_IMAGE), 10),
        ];
        let after = [
            item(1, "DCIM", None, 96),
            item(2, "DCIM/a.jpg", Some(TYPE_IMAGE), 11),
            item(4, "DCIM/same.jpg", Some(TYPE_IMAGE), 10),
            item(5, "Download/c.jpg", Some(TYPE_IMAGE), 10),
        ];
        assert_eq!(
            difference(&before, &after),
            [
                (INSERT, uris(&["images/media/5", "file/5", "downloads/5"])),
                (UPDATE, uris(&["images/media/2", "file/2"])),
                (DELETE, uris(&["video/media/3", "file/3"])),
            ]
        );
        assert!(difference(&after, &after).is_empty());
    }

    #[test]
    fn a_new_type_is_announced_in_both_collections() {
        let old = [item(2, "a.jpg", Some(TYPE_IMAGE), 10)];
        let new = [item(2, "a.mp4", Some(TYPE_VIDEO), 10)];
        let [(UPDATE, told)] = &difference(&old, &new)[..] else {
            panic!("one update");
        };
        for uri in uris(&["images/media/2", "video/media/2"]) {
            assert!(told.contains(&uri), "{uri}");
        }
    }
}
