//! Read package identities from verified PackageManager ABX, without converting
//! modified UTF-8 or treating an unrelated nested package as the platform.
use super::super::binary_xml::named_records;
use std::io;

pub(crate) fn framework_time(bytes: &[u8]) -> io::Result<Option<u64>> {
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let fields = records
        .get(b"android".as_slice())
        .ok_or(io::ErrorKind::InvalidData)?;
    if fields.get(b"codePath".as_slice())
        != Some(&(2, b"/system/framework/framework-res.apk".as_slice()))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    match fields.get(b"ft".as_slice()) {
        Some((9, value)) => Ok(Some(u64::from_be_bytes(
            (*value)
                .try_into()
                .map_err(|_| io::ErrorKind::InvalidData)?,
        ))),
        _ => Ok(None),
    }
}

/// The identity fields written by Settings.writePackageLPr for a regular
/// user-0 app. They do not grant execution, permissions, or data access.
#[derive(Debug, PartialEq)]
pub(crate) struct Installation<'a> {
    pub(crate) uid: u32,
    pub(crate) code_path: &'a str,
}

pub(crate) fn installation<'a>(
    bytes: &'a [u8],
    package: &str,
    version: i64,
    target_sdk: u16,
) -> io::Result<Installation<'a>> {
    let invalid = io::ErrorKind::InvalidData;
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    let fields = records
        .get(package.as_bytes())
        .ok_or(io::ErrorKind::NotFound)?;
    let Some(&(6, id)) = fields.get(b"userId".as_slice()) else {
        return Err(invalid.into());
    };
    let uid = u32::from_be_bytes(id.try_into().map_err(|_| invalid)?);
    if !(10_000..=19_999).contains(&uid)
        || fields.contains_key(b"sharedUserId".as_slice())
        || fields.contains_key(b"appId".as_slice())
        || fields.contains_key(b"sharedUserAppId".as_slice())
        || fields.get(b"version".as_slice()) != Some(&(8, version.to_be_bytes().as_slice()))
        || fields.get(b"targetSdkVersion".as_slice())
            != Some(&(6, i32::from(target_sdk).to_be_bytes().as_slice()))
    {
        return Err(invalid.into());
    }
    let shared = named_records(bytes, b"shared-user", Some(b"packages"))?;
    if shared
        .values()
        .any(|row| row.get(b"userId".as_slice()) == Some(&(6, id)))
    {
        return Err(invalid.into());
    }
    for (name, row) in &records {
        if *name != package.as_bytes()
            && [b"userId".as_slice(), b"sharedUserId"]
                .iter()
                .any(|key| row.get(*key) == Some(&(6, id)))
        {
            return Err(invalid.into());
        }
    }
    let Some(&(2, path)) = fields.get(b"codePath".as_slice()) else {
        return Err(invalid.into());
    };
    let code_path = std::str::from_utf8(path).map_err(|_| invalid)?;
    let (bucket, leaf) = code_path
        .strip_prefix("/data/app/~~")
        .and_then(|s| s.split_once('/'))
        .ok_or(invalid)?;
    let suffix = leaf
        .strip_prefix(package)
        .and_then(|s| s.strip_prefix('-'))
        .ok_or(invalid)?;
    // PackageManagerServiceUtils.getNextCodePath uses 16 random bytes for
    // each padded URL-safe segment. No nested paths or dot components.
    for segment in [bucket, suffix] {
        let value = segment.strip_suffix("==").ok_or(invalid)?;
        if value.len() != 22
            || !value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(invalid.into());
        }
    }
    Ok(Installation { uid, code_path })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_entire_document() {
        let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package\x2f\xff\xff\0\x04name\0\x07android\x2f\xff\xff\0\x08codePath".to_vec();
        let path = b"/system/framework/framework-res.apk";
        data.extend([0, path.len() as u8]);
        data.extend(path);
        data.extend(b"\x9f\xff\xff\0\x02ft");
        data.extend(100000u64.to_be_bytes());
        let end = data.len();
        data.extend(b"\x33\0\x01\x33\0\0\x11");
        assert_eq!(framework_time(&data).unwrap(), Some(100000));
        for n in 0..data.len() - 1 {
            assert!(framework_time(&data[..n]).is_err());
        }
        let mut duplicate = data.clone();
        duplicate.splice(end..end, *b"\x1f\0\x02");
        assert!(framework_time(&duplicate).is_err());
        data[end + 2] = 55;
        assert!(framework_time(&data).is_err());
    }
    #[test]
    fn package_identity_is_bound_to_the_typed_unshared_installation() {
        fn string(data: &mut Vec<u8>, value: &[u8]) {
            data.extend((value.len() as u16).to_be_bytes());
            data.extend(value);
        }
        fn field(data: &mut Vec<u8>, kind: u8, name: &[u8], value: &[u8]) {
            data.extend([kind << 4 | 15, 255, 255]);
            string(data, name);
            if kind == 2 {
                string(data, value);
            } else {
                data.extend(value);
            }
        }
        let path = super::super::app_info::code_path("dev.test", &[1; 16], &[2; 16]);
        let build = |uid: u32, kind, path: &str, extra: &[u8]| {
            let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package".to_vec();
            field(&mut data, 2, b"name", b"dev.test");
            field(&mut data, kind, b"userId", &uid.to_be_bytes());
            field(&mut data, 8, b"version", &7i64.to_be_bytes());
            field(&mut data, 6, b"targetSdkVersion", &35i32.to_be_bytes());
            field(&mut data, 2, b"codePath", path.as_bytes());
            if extra == b"shared" {
                field(&mut data, 6, b"sharedUserId", &uid.to_be_bytes());
            }
            data.extend(b"\x33\0\x01");
            if extra == b"collision" {
                data.extend(b"\x32\0\x01");
                field(&mut data, 2, b"name", b"dev.other");
                field(&mut data, 6, b"userId", &uid.to_be_bytes());
                data.extend(b"\x33\0\x01");
            }
            data.extend(b"\x33\0\0\x11");
            data
        };
        let valid = build(10023, 6, &path, b"");
        assert_eq!(
            installation(&valid, "dev.test", 7, 35).unwrap(),
            Installation {
                uid: 10023,
                code_path: &path
            }
        );
        assert!(installation(&valid, "dev.test", 8, 35).is_err());
        assert!(installation(&valid, "dev.test", 7, 36).is_err());
        assert!(installation(&valid, "dev.other", 7, 35).is_err());
        for invalid in [
            build(1000, 6, &path, b""),
            build(99001, 6, &path, b""),
            build(10023, 7, &path, b""),
            build(10023, 6, &path, b"shared"),
            build(10023, 6, &path, b"collision"),
            build(10023, 6, &format!("{path}/.."), b""),
            build(10023, 6, &path.replace("dev.test", "dev.other"), b""),
            valid[..valid.len() - 2].to_vec(),
        ] {
            assert!(installation(&invalid, "dev.test", 7, 35).is_err());
        }
    }
}
