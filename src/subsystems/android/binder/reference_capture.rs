//! On-demand capture of chosen request and reply parcels (AET-169 G1/G5).
//! Enabled only by `AETHER_TEST_BINDER_CAPTURE=descriptor:code,code;...`.
//! It records what the reference regime answers so the Rust encoders can be
//! compared byte for byte; it never grants, refuses or alters a transaction.
//!
//! Each line is `binder-capture id=N dir=request|reply ... objects=O hex=H`.
//! Object offsets are listed so a comparison can mask handles and pointers,
//! which differ between runs. Only platform descriptors can be selected.
use crate::core::constants::environment as env_keys;
use super::{FixturePrincipal, wire::Reader};
use std::{
    collections::BTreeMap,
    fmt::Write,
    io::Write as _,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_SELECTED: usize = 16;
const MAX_CAPTURES: u64 = 512;

pub(super) struct ReferenceCapture {
    selected: BTreeMap<String, Vec<u32>>,
    next: AtomicU64,
    activity_only: bool,
}

impl ReferenceCapture {
    pub(super) fn enabled() -> Option<Box<Self>> {
        let spec = std::env::var(env_keys::TEST_BINDER_CAPTURE).ok()?;
        let mut capture = Self::parse(&spec)?;
        capture.activity_only = std::env::var_os("AETHER_TEST_BINDER_CAPTURE_ACTIVITY_ONLY")
            .is_some_and(|value| value == "1");
        Some(Box::new(capture))
    }

    fn parse(spec: &str) -> Option<Self> {
        let mut selected = BTreeMap::new();
        for entry in spec.split(';').filter(|e| !e.is_empty()) {
            let (descriptor, codes) = entry.split_once(':')?;
            let platform = (descriptor.starts_with("android.")
                || descriptor.starts_with("com.android."))
                && descriptor.len() <= 128
                && descriptor
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$'));
            if !platform {
                return None;
            }
            let codes = codes
                .split(',')
                .map(|c| {
                    c.parse::<u32>()
                        .ok()
                        .filter(|c| (1..=0x00ff_ffff).contains(c))
                })
                .collect::<Option<Vec<_>>>()?;
            selected.insert(descriptor.to_owned(), codes);
        }
        (!selected.is_empty() && selected.len() <= MAX_SELECTED).then_some(Self {
            selected,
            next: AtomicU64::new(1),
            activity_only: false,
        })
    }

    /// The capture id of a selected call, after writing its request.
    pub(super) fn request(
        &self,
        sender: FixturePrincipal,
        target: FixturePrincipal,
        bytes: &[u8],
        objects: &[u64],
        code: u32,
    ) -> Option<u64> {
        if self.activity_only && !matches!(sender, FixturePrincipal::ActivityProbe) {
            return None;
        }
        // Exhaustion is permanent. Avoid even decoding the descriptor
        // after the budget is gone, but leave admitted replies untouched.
        let mut id = self.next.load(Ordering::Relaxed);
        if id > MAX_CAPTURES {
            return None;
        }
        let descriptor = Reader::new(bytes).descriptor().ok()?;
        if !self.selected.get(&descriptor)?.contains(&code) {
            return None;
        }
        // Reuse the initial load. This counter reserves unique IDs only,
        // without publishing parcel memory or ordering other threads' logs.
        loop {
            match self.next.compare_exchange_weak(id, id + 1, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(next) if next <= MAX_CAPTURES => id = next,
                Err(_) => return None,
            }
        }
        // A partial record may already expose the ID. Spend it even on
        // failure, but never attach a reply to an unconfirmed request.
        writeln!(
            std::io::stderr(),
            "binder-capture id={id} dir=request sender={} target={} interface={descriptor} code={code} objects={} hex={}",
            sender.name(),
            target.name(),
            list(objects),
            hex(bytes)
        )
        .ok()?;
        Some(id)
    }

    pub(super) fn reply(&self, id: u64, status: bool, bytes: &[u8], objects: &[u64]) {
        // Failure of the laboratory sink must not unwind Binder delivery.
        let _ = writeln!(
            std::io::stderr(),
            "binder-capture id={id} dir=reply status={} objects={} hex={}",
            u8::from(status),
            list(objects),
            hex(bytes)
        );
    }
}

fn list(objects: &[u64]) -> String {
    if objects.is_empty() {
        return "-".to_owned();
    }
    // A 256 KiB parcel needs at most six digits per offset, plus a
    // separator. Larger synthetic offsets still grow the string normally.
    let mut out = String::with_capacity(objects.len() * 7);
    for (index, offset) in objects.iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        let _ = write!(out, "{offset}");
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 15)] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

    #[test]
    fn scoped_capture_records_only_the_own_historical_activity() {
        use FixturePrincipal::*;
        let mut capture = ReferenceCapture::parse("android.content.IContentProvider:21").unwrap();
        capture.activity_only = true;
        let mut request = Writer::default();
        request.interface("android.content.IContentProvider");
        assert!(
            capture
                .request(SystemServer, SystemServer, &request.bytes, &[], 21)
                .is_none()
        );
        assert!(
            capture
                .request(HomeProbe, SystemServer, &request.bytes, &[], 21)
                .is_none()
        );
        assert_eq!(
            capture.request(ActivityProbe, SystemServer, &request.bytes, &[], 21),
            Some(1)
        );
        assert!(
            capture
                .request(ActivityProbe, SystemServer, &request.bytes, &[], 20)
                .is_none()
        );
    }

    #[test]
    fn selection_is_strict_and_bounded() {
        let ok = ReferenceCapture::parse(
            "android.content.pm.IPackageManager:3,9;android.app.IActivityManager:25",
        )
        .unwrap();
        assert_eq!(
            ok.selected["android.content.pm.IPackageManager"],
            vec![3, 9]
        );
        for bad in [
            "",
            "org.example.IFoo:1",
            "android.app.IActivityManager",
            "android.app.IActivityManager:x",
            "android.app.IActivityManager:0",
            "android app:1",
        ] {
            assert!(ReferenceCapture::parse(bad).is_none(), "{bad}");
        }
        let many = (0..=MAX_SELECTED)
            .map(|i| format!("android.I{i}:1"))
            .collect::<Vec<_>>()
            .join(";");
        assert!(ReferenceCapture::parse(&many).is_none());
    }

    #[test]
    fn only_selected_codes_are_captured() {
        let capture = ReferenceCapture::parse("android.content.pm.IPackageManager:3").unwrap();
        let mut w = Writer::default();
        w.interface("android.content.pm.IPackageManager")
            .string("x");
        let app = FixturePrincipal::ActivityProbe;
        let system = FixturePrincipal::SystemServer;
        assert_eq!(capture.request(app, system, &w.bytes, &[], 3), Some(1));
        assert_eq!(capture.request(app, system, &w.bytes, &[], 9), None);
        assert_eq!(capture.request(app, system, &[0; 3], &[], 3), None);
        assert_eq!(hex(&[0, 0xab]), "00ab");
        assert_eq!(list(&[8, 32]), "8,32");
    }
}
