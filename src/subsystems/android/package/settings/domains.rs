//! DomainVerificationPersistence for a new user without verified links.
//! Domain IDs in package headers and active states must agree.
use super::entry::Document;
use crate::android::{binder::bundle::java_hash, uuid};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

// DomainVerificationPkgState.hashCode. No verified states, user overrides,
// backup signature or relative filter groups.
fn state_hash(name_hash: i32, id: [u8; 16], auto_verify: bool) -> i32 {
    let hash = id
        .chunks_exact(4)
        .fold(0, |v, b| v ^ i32::from_be_bytes(b.try_into().unwrap()));
    let auto = if auto_verify { 1231 } else { 1237 };
    [name_hash, hash, auto, 0, 0, 0, 0]
        .into_iter()
        .fold(1i32, |s, x| s.wrapping_mul(31).wrapping_add(x))
}

#[derive(Default)]
pub(super) struct Domains<'a> {
    active: BTreeMap<i32, (&'a str, [u8; 16], bool)>,
    legacy: BTreeSet<(i32, &'a str)>,
}

impl<'a> Domains<'a> {
    pub(super) fn add(
        &mut self,
        name: &'a str,
        id: [u8; 16],
        apex: bool,
        auto_verify: bool,
    ) -> io::Result<[u8; 36]> {
        let name_hash = java_hash(name);
        let hash = state_hash(name_hash, id, auto_verify);
        if (name != "android" && !super::super::manifest::is_package_name(name))
            || self.active.contains_key(&hash)
            || self
                .active
                .values()
                .any(|(n, value, _)| *n == name || *value == id)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.active.insert(hash, (name, id, auto_verify));
        if !apex {
            // Equal Java hashes keep the old lexical tie-break.
            self.legacy.insert((name_hash, name));
        }
        Ok(uuid::label(id))
    }

    pub(super) fn write(self, doc: &mut Document) -> io::Result<()> {
        doc.emit(0x32, b"domain-verifications", &[])?;
        doc.emit(0x32, b"active", &[])?;
        for (name, id, auto_verify) in self.active.into_values() {
            doc.emit(0x32, b"package-state", &[])?;
            doc.emit(0x2f, b"packageName", name.as_bytes())?;
            doc.emit(0x2f, b"id", &uuid::label(id))?;
            if auto_verify {
                doc.emit(0xcf, b"hasAutoVerifyDomains", &[])?;
            }
            doc.emit(0x33, b"package-state", &[])?;
        }
        doc.emit(0x33, b"active", &[])?;
        doc.emit(0x32, b"restored", &[])?;
        doc.emit(0x33, b"restored", &[])?;
        doc.emit(0x33, b"domain-verifications", &[])?;
        doc.emit(0x32, b"domain-verifications-legacy", &[])?;
        for (_, name) in self.legacy {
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
        assert_eq!(domains.add("dev.app", id, false, false)?, uuid::label(id));
        assert!(domains.add("dev.module", id, true, false).is_err());
        assert!(
            domains
                .add("dev.app", uuid::random_bytes()?, true, false)
                .is_err()
        );
        domains.add("dev.module", uuid::random_bytes()?, true, false)?;
        domains.add("dev.links", uuid::random_bytes()?, false, true)?;
        assert_eq!(domains.legacy.len(), 2);
        assert_eq!(domains.active.len(), 3);
        Ok(())
    }
}
