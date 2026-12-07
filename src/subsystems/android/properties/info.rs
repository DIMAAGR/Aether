//! Android 15 serialized property_info trie. Match order follows
//! system/core/property_service/libpropertyinfoparser.
use super::word;
use std::io;

const INHERIT: u32 = u32::MAX;

pub(super) struct PropertyInfo(Vec<u8>);

impl PropertyInfo {
    pub(super) fn new(bytes: Vec<u8>) -> io::Result<Self> {
        if word(&bytes, 0) != Some(1)
            || word(&bytes, 4).is_none_or(|version| version > 1)
            || word(&bytes, 8).map(|size| size as usize) != Some(bytes.len())
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self(bytes))
    }

    fn string(&self, offset: u32) -> Option<&str> {
        let bytes = self.0.get(offset as usize..)?;
        let end = bytes.iter().position(|&byte| byte == 0)?;
        std::str::from_utf8(&bytes[..end]).ok()
    }

    fn offset(&self, location: usize) -> Option<usize> {
        let offset = word(&self.0, location)? as usize;
        (offset >= 24 && offset % 4 == 0 && offset < self.0.len()).then_some(offset)
    }

    fn offsets(&self, count: usize, offset: usize) -> Option<impl Iterator<Item = usize> + '_> {
        let count = word(&self.0, count)? as usize;
        let start = word(&self.0, offset)? as usize;
        self.0
            .get(start..start.checked_add(count.checked_mul(4)?)?)?;
        Some((0..count).map(move |index| start + index * 4))
    }

    fn apply(&self, entry: usize, result: &mut [u32; 2]) -> Option<()> {
        for (i, slot) in result.iter_mut().enumerate() {
            let value = word(&self.0, entry + 8 + i * 4)?;
            if value != INHERIT {
                *slot = value;
            }
        }
        Some(())
    }

    fn matches(
        &self,
        slots: impl Iterator<Item = usize>,
        name: &str,
        exact: bool,
        result: &mut [u32; 2],
    ) -> Option<bool> {
        for slot in slots {
            let entry = self.offset(slot)?;
            let label = self.string(word(&self.0, entry)?)?;
            if if exact {
                name == label
            } else {
                let length = word(&self.0, entry + 4)? as usize;
                name.as_bytes().starts_with(label.as_bytes().get(..length)?)
            } {
                self.apply(entry, result)?;
                return Some(true);
            }
        }
        Some(false)
    }

    fn child(&self, node: usize, name: &str) -> Option<Option<usize>> {
        for slot in self.offsets(node + 4, node + 8)? {
            let child = self.offset(slot)?;
            let entry = self.offset(child)?;
            let label = self.string(word(&self.0, entry)?)?;
            match label.cmp(name) {
                std::cmp::Ordering::Equal => return Some(Some(child)),
                std::cmp::Ordering::Greater => break,
                std::cmp::Ordering::Less => {}
            }
        }
        Some(None)
    }

    fn entry_string(&self, table: usize, index: u32) -> Option<&str> {
        let offset = self.offset(table)?;
        if index >= word(&self.0, offset)? {
            return None;
        }
        self.string(word(&self.0, offset + 4 + index as usize * 4)?)
    }

    pub(super) fn resolve(&self, mut name: &str) -> Option<(&str, &str)> {
        let mut node = self.offset(20)?;
        let mut result = [INHERIT; 2];
        loop {
            self.apply(self.offset(node)?, &mut result)?;
            self.matches(
                self.offsets(node + 12, node + 16)?,
                name,
                false,
                &mut result,
            )?;
            let Some((head, tail)) = name.split_once('.') else {
                break;
            };
            let Some(child) = self.child(node, head)? else {
                break;
            };
            node = child;
            name = tail;
        }
        self.matches(self.offsets(node + 20, node + 24)?, name, true, &mut result)?;
        let context = self.entry_string(12, result[0])?;
        // The raw snapshot must not inject a second field in the policy evaluator
        // or select a file outside the session's property area directory.
        if !context.starts_with("u:object_r:")
            || !context
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_:-,".contains(&b))
        {
            return None;
        }
        Some((context, self.entry_string(16, result[1])?))
    }
}
