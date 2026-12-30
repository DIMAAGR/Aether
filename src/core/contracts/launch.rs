//! Length-prefixed launch messages on private runtime channels.

use std::io::{self, ErrorKind};

const PREFIX: usize = size_of::<u16>();

fn append_field(bytes: &mut Vec<u8>, first: &str, rest: &[&str]) -> io::Result<()> {
    let mut len = u16::try_from(first.len()).map_err(|_| ErrorKind::InvalidData)?;
    for part in rest {
        let n = u16::try_from(part.len()).map_err(|_| ErrorKind::InvalidData)?;
        len = len
            .checked_add(1)
            .and_then(|sum| sum.checked_add(n))
            .ok_or(ErrorKind::InvalidData)?;
    }
    bytes.reserve(PREFIX + usize::from(len));
    bytes.extend_from_slice(&len.to_be_bytes());
    bytes.extend_from_slice(first.as_bytes());
    for part in rest {
        bytes.push(b' ');
        bytes.extend_from_slice(part.as_bytes());
    }
    Ok(())
}

/// HeadlessServer reads two distinct ASCII names after the visual selector.
pub(crate) fn identity(package: &str, component: &str) -> io::Result<Vec<u8>> {
    for name in [package, component] {
        if name.is_empty() || name.len() > 255 || !name.is_ascii() {
            return Err(ErrorKind::PermissionDenied.into());
        }
    }
    let mut bytes = Vec::with_capacity(2 * PREFIX + package.len() + component.len());
    append_field(&mut bytes, package, &[])?;
    append_field(&mut bytes, component, &[])?;
    Ok(bytes)
}

/// The installer reads the phase byte outside the component field.
pub(crate) fn installer(component: &str, selector: u8) -> io::Result<Vec<u8>> {
    if component.is_empty()
        || component.len() > 512
        || !component.is_ascii()
        || component.contains('\0')
    {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::with_capacity(PREFIX + component.len() + 1);
    append_field(&mut bytes, component, &[])?;
    bytes.push(selector);
    Ok(bytes)
}

/// The adapter reads one field containing a space-separated catalog row.
pub(crate) fn catalog(
    digest: &str,
    signer: &str,
    package: &str,
    component: &str,
) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    append_field(&mut bytes, digest, &[signer, package, component])?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn identity_has_two_independently_bounded_names() {
        assert_eq!(identity("pkg", ".Main").unwrap(), b"\0\x03pkg\0\x05.Main");
        let longest = "a".repeat(255);
        let bytes = identity(&longest, &longest).unwrap();
        assert_eq!(bytes.len(), 514);
        assert_eq!(&bytes[257..259], &[0, 255]);
        for bad in ["", "á", &"a".repeat(256)] {
            for result in [identity(bad, ".Main"), identity("pkg", bad)] {
                assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied);
            }
        }
    }

    #[test]
    fn installer_selector_follows_the_component() {
        for selector in [1, 2] {
            let bytes = installer(&"x".repeat(512), selector).unwrap();
            assert_eq!(&bytes[..2], &[2, 0]);
            assert_eq!(&bytes[2..514], &[b'x'; 512]);
            assert_eq!(&bytes[514..], &[selector]);
        }
        for bad in ["", "á", "a\0b", &"x".repeat(513)] {
            assert_eq!(
                installer(bad, 1).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn catalog_has_one_length_for_all_four_fields() {
        assert_eq!(
            catalog("ab", "cd", "pkg", ".Main").unwrap(),
            b"\0\x0fab cd pkg .Main"
        );
        let tail = "x".repeat(65535 - 6);
        let max = catalog("a", "b", "c", &tail).unwrap();
        assert_eq!(&max[..2], &[255, 255]);
        assert_eq!(max.len(), 65537);
        assert_eq!(
            catalog("aa", "b", "c", &tail).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }
}
