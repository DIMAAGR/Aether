//! Read the platform entry from verified PackageManager ABX, without converting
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
}
