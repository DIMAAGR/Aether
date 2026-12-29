//! Keep installation order and certificate references scoped to the
//! document being written. No table is shared between publications.
use super::*;

impl<'a> Tables<'a> {
    pub(in super::super) fn install(&mut self, identity: &Signing<'a>) -> io::Result<()> {
        let key = identity.public_key;
        if key.is_empty() || key.len() > u16::MAX as usize {
            return Err(InvalidData.into());
        }
        if !self.keys.contains(&key) {
            self.keys.push(key);
        }
        Ok(())
    }

    pub(in super::super) fn package(&mut self, doc: &mut Document, identity: &Signing<'a>) -> io::Result<()> {
        let key = self
            .keys
            .iter()
            .position(|&k| k == identity.public_key)
            .ok_or(InvalidData)?;
        self.signatures(doc, identity)?;
        doc.emit(0x32, b"proper-signing-keyset", &[])?;
        doc.emit(0x8f, b"identifier", &(key as i64 + 1).to_be_bytes())?;
        doc.emit(0x33, b"proper-signing-keyset", &[])
    }

    pub(in super::super) fn signatures(
        &mut self,
        doc: &mut Document,
        identity: &Signing<'a>,
    ) -> io::Result<()> {
        doc.emit(0x32, b"sigs", &[])?;
        doc.emit(0x6f, b"count", &1i32.to_be_bytes())?;
        doc.emit(0x6f, b"schemeVersion", &identity.scheme.to_be_bytes())?;
        self.certificate(doc, identity.certificate, None)?;
        if !identity.past.is_empty() {
            doc.emit(0x32, b"pastSigs", &[])?;
            doc.emit(0x6f, b"count", &(identity.past.len() as i32).to_be_bytes())?;
            for (cert, flags) in &identity.past {
                self.certificate(doc, cert, Some(*flags))?;
            }
            doc.emit(0x33, b"pastSigs", &[])?;
        }
        doc.emit(0x33, b"sigs", &[])
    }

    /// `PackageSignatures.writeCertsListXml`: the flags only for a past one.
    fn certificate(
        &mut self,
        doc: &mut Document,
        cert: &'a [u8],
        flags: Option<i32>,
    ) -> io::Result<()> {
        if cert.is_empty() || cert.len() > u16::MAX as usize {
            return Err(InvalidData.into());
        }
        let index = self
            .certificates
            .iter()
            .position(|&c| c == cert)
            .unwrap_or(self.certificates.len());
        doc.emit(0x32, b"cert", &[])?;
        doc.emit(
            0x6f,
            b"index",
            &i32::try_from(index).map_err(|_| InvalidData)?.to_be_bytes(),
        )?;
        if index == self.certificates.len() {
            doc.emit(0x4f, b"key", cert)?;
            self.certificates.push(cert);
        }
        if let Some(flags) = flags {
            doc.emit(0x6f, b"flags", &flags.to_be_bytes())?;
        }
        doc.emit(0x33, b"cert", &[])
    }

    pub(in super::super) fn finish(self, doc: &mut Document) -> io::Result<()> {
        doc.emit(0x32, b"keyset-settings", &[])?;
        doc.emit(0x6f, b"version", &1i32.to_be_bytes())?;
        doc.emit(0x32, b"keys", &[])?;
        for (id, key) in (1i64..).zip(&self.keys) {
            doc.emit(0x32, b"public-key", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x5f, b"value", key)?;
            doc.emit(0x33, b"public-key", &[])?;
        }
        doc.emit(0x33, b"keys", &[])?;
        doc.emit(0x32, b"keysets", &[])?;
        let count = self.keys.len() as i64;
        for id in 1..=count {
            doc.emit(0x32, b"keyset", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x32, b"key-id", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x33, b"key-id", &[])?;
            doc.emit(0x33, b"keyset", &[])?;
        }
        doc.emit(0x33, b"keysets", &[])?;
        for name in [b"lastIssuedKeyId".as_slice(), b"lastIssuedKeySetId"] {
            doc.emit(0x32, name, &[])?;
            doc.emit(0x8f, b"value", &count.to_be_bytes())?;
            doc.emit(0x33, name, &[])?;
        }
        doc.emit(0x33, b"keyset-settings", &[])
    }
}
