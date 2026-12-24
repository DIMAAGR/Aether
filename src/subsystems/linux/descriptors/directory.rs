use super::{Content, Descriptors, O_PATH};
use crate::platforms::memory::copy;
use crate::subsystems::linux::{
    FILES, Pending, SPACE, binder_policy,
    errno::{EBADF, EFAULT, EINVAL},
};

pub(super) const SYSTEM_FRAMEWORK: &[u8] = b"/system/framework";
const ICU_ZONES: &[u8] = b"/apex/com.android.tzdata/etc/tz/versioned/8/icu";
/// Trust stores read every name in it.
const TRUSTED_ROOTS: &[u8] = b"/apex/com.android.conscrypt/cacerts";
const PERMISSION_NAMES: &[&[u8]] = &[b"add", b"find", b"list"];
const ZONE_NAMES: &[&[u8]] = &[
    b"metaZones.res",
    b"timezoneTypes.res",
    b"windowsZones.res",
    b"zoneinfo64.res",
];

impl Descriptors {
    fn directory_records(
        &mut self,
        fd: i32,
        limit: usize,
    ) -> Result<(Vec<u8>, &mut u64, u64), i64> {
        let entry = self.opened.get_mut(&fd).ok_or(-EBADF)?;
        if entry.status_flags & O_PATH != 0 {
            return Err(-EBADF);
        }
        let Content::File(directory) = &entry.content else {
            return Err(-20); // ENOTDIR
        };
        if !directory.file.metadata().map_err(|_| -5)?.is_dir() {
            return Err(-20);
        }
        let listed = match directory.volume_listing() {
            Some(listing) => Some(super::volume::listed(&directory.file, listing)?),
            None => None,
        };
        let private_names;
        let image_names;
        let names: &[&[u8]] = match entry.name.as_slice() {
            _ if listed.is_some() => &[],
            binder_policy::PERMISSIONS if self.binder_domain.is_some() => PERMISSION_NAMES,
            SYSTEM_FRAMEWORK if self.framework_scan => {
                &[b"framework-res.apk", b"framework.jar", b"services.jar"]
            }
            ICU_ZONES => ZONE_NAMES,
            path if path == TRUSTED_ROOTS
                || self.image_listing
                    && self
                        .exports
                        .get(path)
                        .is_some_and(|f| f.system_mode.is_some()) =>
            {
                let prefix = [path, b"/"].concat();
                image_names = self
                    .exports
                    .range(prefix.clone()..)
                    .map(|(name, _)| name.as_slice())
                    .take_while(|name| name.starts_with(&prefix))
                    .map(|name| &name[prefix.len()..])
                    .filter(|name| !name.contains(&b'/'))
                    .collect::<Vec<_>>();
                &image_names
            }
            b"/apex/com.android.i18n/etc/icu" => &[b"icudt75l.dat"],
            path if self
                .private_directories
                .get(path)
                .is_some_and(|d| d.enumerated(path)) =>
            {
                private_names = self.private_directories[path]
                    .entries
                    .iter()
                    .map(Vec::as_slice)
                    .collect::<Vec<_>>();
                &private_names
            }
            _ => return Err(-13), // No directory listing was granted.
        };
        // Only consider names exported by this session. Never enumerate a host directory.
        let children = names.iter().copied().filter_map(|name| {
            let path = [entry.name.as_slice(), b"/", name].concat();
            let metadata = self.exports.get(&path)?.file.metadata().ok()?;
            Some((name, if metadata.is_dir() { 4u8 } else { 8 }))
        });
        let entries = [(&b"."[..], 4u8), (&b".."[..], 4)]
            .into_iter()
            .chain(children)
            .chain(
                listed
                    .iter()
                    .flatten()
                    .map(|(name, directory)| (name.as_slice(), if *directory { 4 } else { 8 })),
            );
        let mut bytes = Vec::new();
        let mut next = entry.offset;
        for (index, (name, kind)) in entries.enumerate().skip(entry.offset as usize) {
            // linux_dirent64 has a 19-byte header and an aligned, terminated name.
            let length = (19 + name.len() + 1).next_multiple_of(8);
            if bytes.len() + length > limit {
                if bytes.is_empty() {
                    return Err(-EINVAL);
                }
                break;
            }
            next = index as u64 + 1;
            let start = bytes.len();
            bytes.resize(start + length, 0);
            let record = &mut bytes[start..];
            let image = (self.framework_scan && entry.name == SYSTEM_FRAMEWORK)
                || (self.image_listing
                    && self
                        .exports
                        .get(&entry.name)
                        .is_some_and(|f| f.system_mode.is_some()));
            let inode = if image && name != b"." && name != b".." {
                use std::os::unix::fs::MetadataExt;
                let path = [entry.name.as_slice(), b"/", name].concat();
                self.exports[&path].file.metadata().map_err(|_| -5)?.ino()
            } else {
                next
            };
            record[..8].copy_from_slice(&inode.to_le_bytes());
            record[8..16].copy_from_slice(&next.to_le_bytes());
            record[16..18].copy_from_slice(&(length as u16).to_le_bytes());
            record[18] = kind;
            record[19..19 + name.len()].copy_from_slice(name);
        }
        Ok((bytes, &mut entry.offset, next))
    }
}

pub(in crate::subsystems::linux) fn getdents(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, address, count, ..] = args;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let (bytes, offset, next) = match files.directory_records(fd as i32, count as u32 as usize) {
        Ok(result) => result,
        Err(errno) => return Ok(errno),
    };
    if bytes.is_empty() {
        return Ok(0);
    }
    if !space.accessible(address as usize, bytes.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE keeps the complete guest destination writable until copy returns.
    if !unsafe { copy::write(address as usize, &bytes) } {
        return Ok(-EFAULT);
    }
    *offset = next;
    Ok(bytes.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn platform_listing_requires_its_grant_and_publishes_only_admitted_children() {
        let mut files = Descriptors::new();
        files
            .publish(SYSTEM_FRAMEWORK, File::open(".").unwrap(), Some((0, 0)))
            .unwrap();
        for name in [b"framework-res.apk".as_slice(), b"extra.apk"] {
            files
                .publish(
                    &[SYSTEM_FRAMEWORK, b"/", name].concat(),
                    File::open("Cargo.toml").unwrap(),
                    Some((0, 0)),
                )
                .unwrap();
        }
        let fd = files.open(SYSTEM_FRAMEWORK, 0).unwrap() as i32;
        assert_eq!(files.directory_records(fd, 512).unwrap_err(), -13);
        files.framework_scan = true;
        let (bytes, offset, next) = files.directory_records(fd, 512).unwrap();
        assert_eq!(next, 3);
        assert_eq!(&bytes[67..85], b"framework-res.apk\0");
        *offset = next;
        assert!(files.directory_records(fd, 512).unwrap().0.is_empty());
        assert_eq!(
            files.open(b"/system/framework/framework-res.apk", 2),
            Ok(-13)
        );
    }

    #[test]
    fn image_listing_requires_its_grant_and_names_only_direct_exports() {
        let mut files = Descriptors::new();
        let dir = || File::open("src").unwrap();
        let file = || File::open("Cargo.toml").unwrap();
        files
            .publish_system(b"/system/priv-app", dir(), (0, 0), 0o755)
            .unwrap();
        files
            .publish_system(b"/system/priv-app/App", dir(), (0, 0), 0o755)
            .unwrap();
        files
            .publish_system(b"/system/priv-app/App/App.apk", file(), (0, 0), 0o644)
            .unwrap();
        files
            .publish_system(b"/system/priv-apps.xml", file(), (0, 0), 0o644)
            .unwrap();
        files
            .publish(b"/system/plain", dir(), Some((0, 0)))
            .unwrap();
        let fd = files.open(b"/system/priv-app", 0).unwrap() as i32;
        assert_eq!(files.directory_records(fd, 512).unwrap_err(), -13);
        files.image_listing = true;
        let (bytes, _, next) = files.directory_records(fd, 512).unwrap();
        assert_eq!(next, 3);
        assert_eq!((bytes[48 + 18], &bytes[67..71]), (4, &b"App\0"[..]));
        let inner = files.open(b"/system/priv-app/App", 0).unwrap() as i32;
        let (bytes, _, next) = files.directory_records(inner, 512).unwrap();
        assert_eq!(next, 3);
        assert_eq!((bytes[48 + 18], &bytes[67..75]), (8, &b"App.apk\0"[..]));
        // A directory outside a verified image stays closed.
        let plain = files.open(b"/system/plain", 0).unwrap() as i32;
        assert_eq!(files.directory_records(plain, 512).unwrap_err(), -13);
    }

    #[test]
    fn the_trusted_roots_are_listed_through_both_paths() {
        const LINK: &[u8] = b"/system/etc/security/cacerts";
        let mut files = Descriptors::new();
        let mut publish = |name: &[u8], host| {
            let path = [TRUSTED_ROOTS, name].concat();
            files
                .publish(&path, File::open(host).unwrap(), None)
                .unwrap();
        };
        publish(b"", ".");
        publish(b"/6187b673.0", "Cargo.toml");
        files.alias(LINK, TRUSTED_ROOTS).unwrap();
        for path in [TRUSTED_ROOTS, &[LINK, b"/"].concat()] {
            let fd = files.open(path, 0).unwrap() as i32;
            let (bytes, ..) = files.directory_records(fd, 512).unwrap();
            assert_eq!(&bytes[67..79], b"6187b673.0\0\0");
        }
        let file = [TRUSTED_ROOTS, b"/6187b673.0/"].concat();
        assert_eq!(files.open(&file, 0), Ok(-20));
    }

    #[test]
    fn icu_directory_lists_only_granted_names_and_resumes_at_record_boundaries() {
        let mut files = Descriptors::new();
        files
            .publish(ICU_ZONES, File::open(".").unwrap(), None)
            .unwrap();
        for name in [b"/metaZones.res".as_slice(), b"/not-an-icu-resource"] {
            files
                .publish(
                    &[ICU_ZONES, name].concat(),
                    File::open("Cargo.toml").unwrap(),
                    None,
                )
                .unwrap();
        }
        let fd = files.open(ICU_ZONES, 0).unwrap() as i32;
        assert_eq!(files.directory_records(fd, 23).unwrap_err(), -EINVAL);
        let (dots, offset, next) = files.directory_records(fd, 48).unwrap();
        assert_eq!(next, 2);
        assert_eq!(&dots[19..21], b".\0");
        assert_eq!(&dots[43..46], b"..\0");
        *offset = next;
        let (record, offset, next) = files.directory_records(fd, 4096).unwrap();
        assert_eq!(record.len(), 40);
        assert_eq!(&record[19..33], b"metaZones.res\0");
        *offset = next;
        assert!(files.directory_records(fd, 4096).unwrap().0.is_empty());
        let path_only = files.open(ICU_ZONES, O_PATH).unwrap() as i32;
        assert_eq!(
            files.directory_records(path_only, 4096).unwrap_err(),
            -EBADF
        );
    }
}
