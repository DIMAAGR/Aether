//! On-demand capture of chosen request and reply parcels (AET-169 G1/G5).
//! Enabled only by `AETHER_TEST_BINDER_CAPTURE=descriptor:code,code;...`.
//! It records what the reference regime answers so the Rust encoders can be
//! compared byte for byte; it never grants, refuses or alters a transaction.
//!
//! Each line is `binder-capture id=N dir=request|reply ... objects=O hex=H`.
//! Object offsets are listed so a comparison can mask handles and pointers,
//! which differ between runs. Only platform descriptors can be selected.
use super::{FixturePrincipal, wire::Reader};
use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_SELECTED: usize = 16;
const MAX_CAPTURES: u64 = 512;

pub(super) struct ReferenceCapture {
    selected: BTreeMap<String, Vec<u32>>,
    next: AtomicU64,
}

impl ReferenceCapture {
    pub(super) fn enabled() -> Option<Box<Self>> {
        let spec = std::env::var("AETHER_TEST_BINDER_CAPTURE").ok()?;
        Self::parse(&spec).map(Box::new)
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
        let descriptor = Reader::new(bytes).descriptor().ok()?;
        if !self.selected.get(&descriptor)?.contains(&code) {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        if id > MAX_CAPTURES {
            return None;
        }
        eprintln!(
            "binder-capture id={id} dir=request sender={} target={} interface={descriptor} code={code} objects={} hex={}",
            sender.name(),
            target.name(),
            list(objects),
            hex(bytes)
        );
        Some(id)
    }

    pub(super) fn reply(&self, id: u64, status: bool, bytes: &[u8], objects: &[u64]) {
        eprintln!(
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
    objects
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::android::binder::wire::Writer;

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
