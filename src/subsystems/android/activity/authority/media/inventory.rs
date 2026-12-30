use crate::core::constants::android::content as content_types;
use super::*;

impl Access {
    fn sees(self, item: &Item) -> bool {
        self.all
            || match item.media {
                Some(TYPE_IMAGE) => self.images,
                Some(TYPE_VIDEO) => self.video,
                Some(TYPE_AUDIO) => self.audio,
                _ => false,
            }
    }
}

impl Item {
    pub(super) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or_default()
    }

    pub(super) fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    pub(super) fn kind(&self) -> Option<&'static str> {
        self.media.map(|_| mime(std::path::Path::new(&self.path)))
    }

    pub(super) fn uri(&self) -> String {
        let collection = match self.media {
            Some(TYPE_IMAGE) => "images/media",
            Some(TYPE_VIDEO) => "video/media",
            Some(TYPE_AUDIO) => "audio/media",
            _ => "file",
        };
        format!("content://media/{VOLUME}/{collection}/{}", self.id)
    }
}

fn media_type(kind: &str) -> i64 {
    match kind.split('/').next() {
        Some("image") => TYPE_IMAGE,
        Some("video") => TYPE_VIDEO,
        Some("audio") => TYPE_AUDIO,
        Some("text") => TYPE_DOCUMENT,
        _ if kind == content_types::PDF => TYPE_DOCUMENT,
        _ => TYPE_NONE,
    }
}

/// `ModernMediaScanner` leaves out what belongs to one app, and gives no type
/// to what is hidden.
pub(super) fn scan(root: &File) -> io::Result<Vec<Item>> {
    let mut found = Vec::new();
    let status = root.metadata()?;
    let id = std::os::unix::fs::MetadataExt::ino(&status) as i64;
    visit(root, "", id, false, 0, &mut found)?;
    Ok(found)
}

fn visit(
    directory: &File,
    path: &str,
    parent: i64,
    hidden: bool,
    depth: usize,
    found: &mut Vec<Item>,
) -> io::Result<()> {
    let mut entries = private_files::entries(directory)?;
    entries.sort();
    let hidden = hidden || entries.iter().any(|(name, _)| name == b".nomedia");
    for (name, _) in entries {
        // Whatever leaves during the walk is no longer a row.
        let (Ok(status), Ok(name)) = (
            private_files::status_of(directory, &name),
            String::from_utf8(name),
        ) else {
            continue;
        };
        let below = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}/{name}")
        };
        let is_directory = match status.st_mode & libc::S_IFMT {
            libc::S_IFDIR => true,
            libc::S_IFREG => false,
            _ => continue,
        };
        if matches!(below.as_str(), "Android/data" | "Android/obb") {
            continue;
        }
        if found.len() == MAX_ROWS {
            return Err(io::Error::other("more files than the index holds"));
        }
        let hidden = hidden || name.starts_with('.');
        let id = status.st_ino as i64;
        found.push(Item {
            id,
            parent,
            size: status.st_size,
            modified: status.st_mtime,
            added: status.st_birthtime,
            media: (!is_directory).then(|| {
                if hidden {
                    TYPE_NONE
                } else {
                    media_type(mime(std::path::Path::new(&name)))
                }
            }),
            path: below.clone(),
        });
        if is_directory && depth < MAX_DEPTH {
            match private_files::open_directory(directory, name.as_bytes()) {
                Ok(child) => visit(&child, &below, id, hidden, depth + 1, found)?,
                Err(error) => eprintln!("media: a directory was not read: {error}"),
            }
        }
    }
    Ok(())
}

pub(super) fn downloaded(item: &Item) -> bool {
    let folder = item.path.split('/').next().unwrap_or_default();
    folder.eq_ignore_ascii_case("Download") && item.path.len() > folder.len()
}

impl Media {
    pub(super) fn items(&self, target: &Target) -> Result<Vec<Item>, Refusal> {
        let Some(root) = self.root.as_ref().filter(|_| !target.empty) else {
            return Ok(Vec::new());
        };
        if self.access == Access::default() {
            return Ok(Vec::new());
        }
        let mut items = scan(root).map_err(failed)?;
        items.retain(|item| {
            self.access.sees(item)
                && target.collection.holds(item)
                && target.id.is_none_or(|id| id == item.id)
        });
        Ok(items)
    }

    pub(super) fn item(&self, uri: &str) -> Result<Item, Refusal> {
        let target = target(uri)?;
        if target.id.is_none() {
            return Err(missing());
        }
        self.items(&target)?.pop().ok_or_else(missing)
    }

    fn parent(&self, item: &Item) -> io::Result<File> {
        let root = self.root.as_ref().ok_or(io::ErrorKind::NotFound)?;
        let mut directory = root.try_clone()?;
        for part in item.folder().split('/').filter(|part| !part.is_empty()) {
            directory = private_files::open_directory(&directory, part.as_bytes())?;
        }
        Ok(directory)
    }

    pub(in super::super) fn open(&self, uri: &str, mode: &str) -> Result<File, Refusal> {
        let (needs, flags) = open_mode(mode)
            .ok_or_else(|| Refusal::Exception(DB_ILLEGAL_ARGUMENT, format!("Bad mode: {mode}")))?;
        self.open_item(&self.item(uri)?, needs, flags)
    }

    /// The file of `uri` for reading, with the name of that same item.
    pub(in super::super) fn open_named(&self, uri: &str) -> Result<(File, String), Refusal> {
        let item = self.item(uri)?;
        let file = self.open_item(&item, READ, libc::O_RDONLY)?;
        Ok((file, item.name().to_owned()))
    }

    /// Each lookup of an item reads the whole shared storage, so whoever has
    /// it opens it. The file number still tells whether the name moved.
    pub(super) fn open_item(&self, item: &Item, needs: i32, flags: i32) -> Result<File, Refusal> {
        if item.media.is_none() {
            return Err(missing());
        }
        if needs & WRITE != 0 && !self.access.all {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "the app has no access to modify this item".into(),
            ));
        }
        let open = || {
            let directory = self.parent(item)?;
            let name = item.name().as_bytes();
            // Even when the guest writes alone. See `Parcel::write_only`.
            let file = if flags & libc::O_APPEND != 0 {
                private_files::open_for_append(&directory, name, true)?
            } else {
                private_files::open(&directory, name, true, needs & WRITE != 0, false)?
            };
            let status = file.metadata()?;
            if !status.is_file() || std::os::unix::fs::MetadataExt::ino(&status) as i64 != item.id {
                return Err(io::ErrorKind::NotFound.into());
            }
            if flags & libc::O_TRUNC != 0 {
                file.set_len(0)?;
            }
            Ok(file)
        };
        open().map_err(|_: io::Error| missing())
    }

    /// `MediaProvider.delete` also removes the file.
    pub(super) fn delete(&self, uri: &str, selection: &Selection) -> Result<i32, Refusal> {
        let target = target(uri)?;
        if !self.access.all {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "the app has no access to delete these items".into(),
            ));
        }
        let (_, chosen) = self.select(&target, &["_id".into()], selection)?;
        let mut items = self.items(&target)?;
        // A second scan preserves changes during the query. Use its order,
        // with membership by id only, including repeated file numbers.
        let mut ids = std::collections::HashSet::with_capacity(chosen.len());
        for row in chosen {
            if let Some(Value::Integer(id)) = row.first() {
                ids.insert(*id);
            }
        }
        items.retain(|item| ids.contains(&item.id));
        let mut count = 0;
        // What is inside a directory comes after it, and leaves before it.
        for item in items.iter().rev() {
            let removed = self.parent(item).and_then(|directory| {
                let name = item.name().as_bytes();
                if item.media.is_some() {
                    private_files::remove(&directory, name)
                } else {
                    private_files::remove_directory(&directory, name)
                }
            });
            match removed {
                Ok(()) => count += 1,
                Err(error) => eprintln!("media: an item was not deleted: {error}"),
            }
        }
        Ok(count)
    }

    /// The path of a row is where its file is, so writing `_data` changes
    /// nothing here. r1 ignores the columns that the scanner owns.
    pub(super) fn update(
        &self,
        uri: &str,
        columns: &[String],
        selection: &Selection,
    ) -> Result<i32, Refusal> {
        let target = target(uri)?;
        let changed: Vec<_> = (columns.iter())
            .filter(|name| MUTABLE.contains(&name.as_str()))
            .collect();
        if changed.is_empty() {
            return Ok(0);
        }
        if !changed.iter().any(|name| *name == "_data") {
            return Err(Refusal::Exception(
                DB_UNSUPPORTED,
                format!("update of {changed:?}"),
            ));
        }
        let (_, rows) = self.select(&target, &["_id".into()], selection)?;
        Ok(rows.len() as i32)
    }

    #[cfg(test)]
    pub(in super::super) fn name(&self, uri: &str) -> Option<String> {
        self.item(uri).ok().map(|item| item.name().to_owned())
    }

    pub(in super::super) fn kind(&self, uri: &str) -> Option<&'static str> {
        let target = target(uri).ok()?;
        if target.id.is_none() {
            return target.collection.kind();
        }
        self.items(&target).ok()?.pop()?.kind()
    }

    /// `MediaStore.scanFile`: nothing to index, only the row to name.
    pub(super) fn scanned(&self, path: &str) -> Result<Option<String>, Refusal> {
        let below = ["/storage/emulated/0/", "/sdcard/", "/storage/self/primary/"]
            .iter()
            .find_map(|root| path.strip_prefix(root));
        let everything = Target {
            empty: false,
            collection: Collection::Files,
            id: None,
        };
        let items = self.items(&everything)?;
        Ok(below.and_then(|below| {
            let below = below.trim_end_matches('/');
            (items.iter().find(|item| item.path == below)).map(Item::uri)
        }))
    }
}
