//! Project verified components into the inventory or the caller's sink.
//! Copied bytes stay provisional until the whole traversal succeeds.

use crate::core::constants::units::GIB;

use super::{Component, Distribution, ErrorKind, GappsError, Inventory, Item, inventory};
use crate::shared::algorithms::digest::digest_hex;
use sha2::{Digest, Sha256};
use std::{io, os::unix::fs::FileExt};

const MAX_TOTAL: u64 = 16 * GIB;

impl Distribution {
    /// The files of one component. Decompresses it, and it alone.
    pub fn inspect(&self, component: &Component) -> Result<Vec<Item>, GappsError> {
        let mut items = Vec::new();
        let mut buffer = Vec::new();
        self.walk(component, |path, size, content| {
            items.push(Item::read(
                &component.name,
                path,
                size,
                content,
                &mut buffer,
            )?);
            Ok(())
        })?;
        if items.is_empty() {
            return Err(GappsError::new(ErrorKind::Corrupt, "vazio").within(&component.name));
        }
        inventory::merge(items)
    }

    /// Copies one file, named as [`Item::path`], into `sink`. Discard what the
    /// sink received if this fails.
    pub fn copy(
        &self,
        component: &Component,
        path: &str,
        sink: &mut dyn io::Write,
    ) -> Result<u64, GappsError> {
        let mut copied = None;
        self.walk(component, |found, _, content| {
            if found != path {
                return Ok(());
            }
            // The second name already proves a conflict. Writing its body
            // could mask that error with an unrelated sink failure.
            if copied.is_some() {
                return Err(GappsError::new(
                    ErrorKind::Conflict,
                    format!("`{path}` aparece mais de uma vez"),
                ));
            }
            copied = Some(io::copy(content, sink)?);
            Ok(())
        })?;
        copied.ok_or_else(|| {
            GappsError::new(ErrorKind::Unknown, format!("`{path}` não existe"))
                .within(&component.name)
        })
    }

    /// Everything in the package. Decompresses the components one by one, and
    /// calls `progress` before each with how many are done.
    pub fn inventory(
        &self,
        mut progress: impl FnMut(usize, &Component),
    ) -> Result<Inventory, GappsError> {
        let sha256 = self.sha256()?;
        let (mut items, mut total) = (Vec::new(), 0u64);
        for (done, component) in self.components.iter().enumerate() {
            progress(done, component);
            let found = self.inspect(component)?;
            total = found
                .iter()
                .fold(total, |sum, item| sum.saturating_add(item.size));
            if total > MAX_TOTAL {
                return Err(GappsError::new(
                    ErrorKind::Limit,
                    format!("o pacote aberto passa de {MAX_TOTAL} bytes"),
                ));
            }
            items.extend(found);
        }
        Ok(Inventory {
            sha256,
            size: self.stamp.size,
            properties: self.properties.clone(),
            components: self.components.clone(),
            outside: self.outside.clone(),
            items: inventory::merge(items)?,
        })
    }

    fn sha256(&self) -> Result<String, GappsError> {
        let (mut hash, mut at) = (Sha256::new(), 0);
        let mut buffer = vec![0; crate::core::constants::units::MIB as usize];
        while at < self.stamp.size {
            match self.file.read_at(&mut buffer, at)? {
                0 => break,
                n => {
                    hash.update(&buffer[..n]);
                    at += n as u64;
                }
            }
        }
        self.unchanged()?;
        Ok(digest_hex(&hash.finalize()))
    }
}
