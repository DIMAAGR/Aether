//! DomainVerificationPersistence for a new user without verified links.
//! Domain IDs in package headers and active states must agree.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "G6.7 initial packages.xml composition")
)]
use super::entry::Document;
use crate::android::{binder::bundle::java_hash, uuid};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

// DomainVerificationPkgState.hashCode. No auto-verification, states,
// user overrides, backup signature or relative filter groups.
fn state_hash(name: &str, id: [u8; 16]) -> i32 {
    let hash = id
        .chunks_exact(4)
        .fold(0, |v, b| v ^ i32::from_be_bytes(b.try_into().unwrap()));
    [java_hash(name), hash, 1237, 0, 0, 0, 0]
        .into_iter()
        .fold(1i32, |s, x| s.wrapping_mul(31).wrapping_add(x))
}

#[derive(Default)]
pub(super) struct Domains<'a> {
    active: BTreeMap<i32, (&'a str, [u8; 16])>,
    legacy: BTreeSet<&'a str>,
}

impl<'a> Domains<'a> {
    pub(super) fn add(&mut self, name: &'a str, id: [u8; 16], apex: bool) -> io::Result<[u8; 36]> {
        let hash = state_hash(name, id);
        if (name != "android" && !super::super::manifest::is_package_name(name))
            || self.active.contains_key(&hash)
            || self
                .active
                .values()
                .any(|(n, value)| *n == name || *value == id)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.active.insert(hash, (name, id));
        if !apex {
            self.legacy.insert(name);
        }
        Ok(uuid::label(id))
    }

    pub(super) fn write(self, doc: &mut Document) -> io::Result<()> {
        doc.emit(0x32, b"domain-verifications", &[])?;
        doc.emit(0x32, b"active", &[])?;
        for (name, id) in self.active.into_values() {
            doc.emit(0x32, b"package-state", &[])?;
            doc.emit(0x2f, b"packageName", name.as_bytes())?;
            doc.emit(0x2f, b"id", &uuid::label(id))?;
            doc.emit(0x33, b"package-state", &[])?;
        }
        doc.emit(0x33, b"active", &[])?;
        doc.emit(0x32, b"restored", &[])?;
        doc.emit(0x33, b"restored", &[])?;
        doc.emit(0x33, b"domain-verifications", &[])?;
        doc.emit(0x32, b"domain-verifications-legacy", &[])?;
        let mut names: Vec<_> = self.legacy.into_iter().collect();
        names.sort_by_key(|s| java_hash(s));
        for name in names {
            doc.emit(0x32, b"user-states", &[])?;
            doc.emit(0x2f, b"packageName", name.as_bytes())?;
            doc.emit(0x32, b"user-state", &[])?;
            doc.emit(0x6f, b"userId", &0i32.to_be_bytes())?;
            doc.emit(0x6f, b"state", &0i32.to_be_bytes())?;
            doc.emit(0x33, b"user-state", &[])?;
            doc.emit(0x33, b"user-states", &[])?;
        }
        doc.emit(0x33, b"domain-verifications-legacy", &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_domain_is_unique_across_apks_and_modules() -> io::Result<()> {
        let mut domains = Domains::default();
        let id = uuid::random_bytes()?;
        assert_eq!(domains.add("dev.app", id, false)?, uuid::label(id));
        assert!(domains.add("dev.module", id, true).is_err());
        assert!(domains.add("dev.app", uuid::random_bytes()?, true).is_err());
        domains.add("dev.module", uuid::random_bytes()?, true)?;
        assert_eq!(domains.legacy.len(), 1);
        assert_eq!(domains.active.len(), 2);
        Ok(())
    }
}
