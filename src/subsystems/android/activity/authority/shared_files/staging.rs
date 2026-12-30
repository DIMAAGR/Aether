use crate::core::constants::android::apk as apk_entries;
use super::*;

impl Folder {
    pub(super) fn create(parent: &Path) -> io::Result<Self> {
        for old in std::fs::read_dir(parent)?.flatten() {
            let expired = || old.metadata().ok()?.modified().ok()?.elapsed().ok();
            if old.file_name().to_string_lossy().starts_with(FOLDER)
                && old.file_type().is_ok_and(|kind| kind.is_dir())
                && expired().is_some_and(|age| age > KEEP)
            {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id)?;
        let path = parent.join(format!("{FOLDER}{:032x}", u128::from_ne_bytes(id)));
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self { path, taken: false })
    }

    /// Copy `file` under a visible `name`. Returns its size.
    pub(super) fn add(&self, name: &str, file: &File, limit: u64) -> io::Result<u64> {
        self.add_buffered(name, file, limit, &mut Vec::new())
    }

    pub(super) fn add_buffered(
        &self,
        name: &str,
        file: &File,
        limit: u64,
        buffer: &mut Vec<u8>,
    ) -> io::Result<u64> {
        let name = visible(name);
        let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
        let mut target = (1..=MAX_FILES)
            .find_map(|copy| {
                let path = match (copy, extension) {
                    (1, _) => self.path.join(&name),
                    (_, "") => self.path.join(format!("{stem} {copy}")),
                    _ => self.path.join(format!("{stem} {copy}.{extension}")),
                };
                let open = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(path);
                match open {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                    done => Some(done),
                }
            })
            .ok_or(io::ErrorKind::AlreadyExists)??;
        // The app shares the position of this open file. Never rely on it.
        // Allocate only after both files are open. The same scratch space
        // serves this batch, but only freshly read bytes may be written.
        buffer.resize(1 << 18, 0);
        let mut at = 0;
        loop {
            let size = file.read_at(buffer, at)?;
            if size == 0 {
                return Ok(at);
            }
            at += size as u64;
            if at > limit {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            target.write_all(&buffer[..size])?;
        }
    }

    /// Copy one APK candidate as `package.apk` after verifying ZIP magic.
    pub(super) fn add_apk(&self, file: &File, limit: u64) -> io::Result<u64> {
        let mut magic = [0u8; 4];
        if file.read_at(&mut magic, 0)? != 4 || &magic != b"PK\x03\x04" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "staged content is not a valid APK archive",
            ));
        }
        self.add(apk_entries::STAGED_APK, file, limit)
    }

    pub(in super::super) fn path(&self) -> &Path {
        &self.path
    }

    /// What a program of the Mac changes in a copy never reaches the app.
    pub(in super::super) fn read_only(&self) -> io::Result<()> {
        for copy in std::fs::read_dir(&self.path)? {
            std::fs::set_permissions(copy?.path(), Permissions::from_mode(0o400))?;
        }
        Ok(())
    }

    pub(in super::super) fn keep(mut self) {
        self.taken = true;
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if !self.taken {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
