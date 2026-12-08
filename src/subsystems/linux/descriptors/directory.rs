use super::{Content, Descriptors, O_PATH};
use crate::platforms::memory::copy;
use crate::subsystems::linux::{
    FILES, Pending, SPACE, binder_policy,
    errno::{EBADF, EFAULT, EINVAL},
};

pub(super) const SYSTEM_FRAMEWORK: &[u8] = b"/system/framework";
const ICU_ZONES: &[u8] = b"/apex/com.android.tzdata/etc/tz/versioned/8/icu";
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
        let private_names;
        let names: &[&[u8]] = match entry.name.as_slice() {
            binder_policy::PERMISSIONS if self.binder_domain.is_some() => PERMISSION_NAMES,
            SYSTEM_FRAMEWORK if self.framework_scan => {
                &[b"framework-res.apk", b"framework.jar", b"services.jar"]
            }
            ICU_ZONES => ZONE_NAMES,
            b"/apex/com.android.i18n/etc/icu" => &[b"icudt75l.dat"],
            path if self
                .private_directories
                .get(path)
                .is_some_and(|d| d.enumerated()) =>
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
        let children = names.iter().copied().filter(|&name| {
            let path = [entry.name.as_slice(), b"/", name].concat();
            self.exports.contains_key(&path)
        });
        let entries = [(&b"."[..], 4u8), (&b".."[..], 4)]
            .into_iter()
            .chain(children.map(|name| (name, 8)));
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
            let inode = if self.framework_scan
                && entry.name == SYSTEM_FRAMEWORK
                && name != b"."
                && name != b".."
            {
                use std::os::unix::fs::MetadataExt;
                let path = [SYSTEM_FRAMEWORK, b"/", name].concat();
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
