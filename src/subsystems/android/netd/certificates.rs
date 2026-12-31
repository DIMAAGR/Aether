//! The system trust store of an app: `TrustedCertificateStore` finds a root by
//! the old OpenSSL hash of its subject. The roots are those that Apple installs
//! with macOS, updated with it. A root that the user added to the Mac does not
//! enter, as Android gives none of those to the default trust of an app.
use crate::platforms::legacy_digest;
use std::{collections::BTreeMap, io};

pub(crate) use crate::core::constants::android::storage::TRUSTED_ROOTS as DIRECTORY;
/// Where native code has looked since before the module of Conscrypt.
pub(crate) const SYSTEM_DIRECTORY: &str = "/system/etc/security/cacerts";
#[cfg(test)]
const HOST_ROOTS: &str = "/etc/ssl/cert.pem";
const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
const END: &str = "-----END CERTIFICATE-----";

/// The name of each root and its PEM text, the only form that GnuTLS reads.
pub(crate) fn roots() -> io::Result<Vec<(String, String)>> {
    named(&crate::platforms::trust_store::system_roots_pem()?)
}

fn named(bundle: &str) -> io::Result<Vec<(String, String)>> {
    let mut used = BTreeMap::<String, u32>::new();
    let mut roots = Vec::new();
    for block in bundle.split(BEGIN).skip(1) {
        let text = block.split_once(END).ok_or(io::ErrorKind::InvalidData)?.0;
        let der = decode(text).ok_or(io::ErrorKind::InvalidData)?;
        let subject = subject(&der).ok_or(io::ErrorKind::InvalidData)?;
        let digest = legacy_digest::md5(subject)?;
        let hash = u32::from_le_bytes(digest[..4].try_into().expect("sixteen bytes"));
        let hash = format!("{hash:08x}");
        let index = used.entry(hash.clone()).or_default();
        roots.push((format!("{hash}.{index}"), format!("{BEGIN}{text}{END}\n")));
        *index += 1;
    }
    Ok(roots)
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes().filter(|b| !b.is_ascii_whitespace()) {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => continue,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

/// The tag, the contents and the whole of the first DER value, and the rest.
type Value<'a> = (u8, &'a [u8], &'a [u8], &'a [u8]);

fn value(bytes: &[u8]) -> Option<Value<'_>> {
    let (&tag, after) = bytes.split_first()?;
    let (&first, mut after) = after.split_first()?;
    let mut length = usize::from(first);
    if first >= 0x80 {
        let count = usize::from(first & 0x7f);
        if !(1..=4).contains(&count) {
            return None;
        }
        let (digits, rest) = after.split_at_checked(count)?;
        length = digits.iter().fold(0, |sum, b| sum << 8 | usize::from(*b));
        after = rest;
    }
    let (contents, rest) = after.split_at_checked(length)?;
    let whole = &bytes[..bytes.len() - rest.len()];
    Some((tag, contents, whole, rest))
}

/// `Certificate.tbsCertificate.subject`, with its header.
fn subject(der: &[u8]) -> Option<&[u8]> {
    const VERSION: u8 = 0xa0;
    let (0x30, certificate, _, []) = value(der)? else {
        return None;
    };
    let (0x30, mut fields, ..) = value(certificate)? else {
        return None;
    };
    if let (VERSION, _, _, rest) = value(fields)? {
        fields = rest;
    }
    // Serial number, signature algorithm, issuer and validity.
    for _ in 0..4 {
        fields = value(fields)?.3;
    }
    let (0x30, _, subject, _) = value(fields)? else {
        return None;
    };
    Some(subject)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roots_of_the_mac_have_the_names_android_looks_for() {
        let bundle = std::fs::read_to_string(HOST_ROOTS).unwrap();
        let roots = named(&bundle).unwrap();
        assert!(roots.len() > 50);
        // ISRG Root X1 and DigiCert Global Root G2, as OpenSSL names them.
        for name in ["6187b673.0", "c90bc37d.0"] {
            assert!(roots.iter().any(|root| root.0 == name), "{name}");
        }
        assert!(roots.iter().all(|root| named(&root.1).unwrap().len() == 1));
        let twice = named(&bundle.repeat(2)).unwrap();
        assert!(twice.iter().any(|root| root.0 == "6187b673.1"));
    }

    #[test]
    fn a_damaged_root_is_refused() {
        let pem = |body: &str| {
            named(&format!(
                "-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n"
            ))
        };
        for body in ["", "MAA=", "MIL///8=", "M%A="] {
            assert!(pem(body).is_err(), "{body}");
        }
        assert!(named("-----BEGIN CERTIFICATE-----\nMAA=").is_err());
        assert!(named("").unwrap().is_empty());
    }
}
