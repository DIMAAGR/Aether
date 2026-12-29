use super::mapping::{Backing, ViewSource};
use super::{AddressSpace, ImagePurpose, PAGE_SIZE, Pending, host};
use crate::platforms::memory::residency::ResidentPages;
use std::{ops::Range, os::unix::fs::MetadataExt};

#[derive(Clone)]
pub(in crate::subsystems::linux) struct Map {
    pub(in crate::subsystems::linux) range: Range<usize>,
    pub(in crate::subsystems::linux) protection: String,
    pub(in crate::subsystems::linux) name: Vec<u8>,
    pub(in crate::subsystems::linux) offset: u64,
    pub(in crate::subsystems::linux) dev: u64,
    pub(in crate::subsystems::linux) inode: u64,
    pub(in crate::subsystems::linux) shared: bool,
}

impl Map {
    fn new(name: &[u8], offset: u64, dev: u64, inode: u64, shared: bool) -> Self {
        Self {
            range: 0..0,
            protection: String::new(),
            name: name.to_vec(),
            offset,
            dev,
            inode,
            shared,
        }
    }
}

impl AddressSpace {
    pub(in crate::subsystems::linux) fn initial_sp(&self) -> Option<usize> {
        (self.initial_sp != 0).then_some(self.initial_sp)
    }

    pub(in crate::subsystems::linux) fn virtual_size(&self) -> usize {
        self.image.len() * PAGE_SIZE + self.owned.iter().map(|m| m.range.len()).sum::<usize>()
    }

    pub(in crate::subsystems::linux) fn residency(
        &mut self,
    ) -> Result<(Range<usize>, ResidentPages, usize), Pending> {
        let image = self
            .image
            .chunk_by(|a, b| a.address + PAGE_SIZE == b.address)
            .map(|pages| pages[0].address..pages.last().unwrap().address + PAGE_SIZE);
        let mut ranges: Vec<_> = image
            .chain(self.owned.iter().map(|m| m.range.clone()))
            .collect();
        ranges.sort_unstable_by_key(|r| r.start);
        let extent = ranges
            .first()
            .zip(ranges.last())
            .map(|(first, last)| first.start..last.end)
            .ok_or(Pending("procfs: espaço convidado vazio"))?;
        let mut pages = ResidentPages::default();
        // A saída Mach fica no host. Reutiliza um buffer por snapshot.
        let mut buffer = vec![0; 4096];
        for range in ranges {
            // SAFETY: só imagens publicadas e mapeamentos com posse vigente.
            // O lock do espaço impede alterações durante a amostragem.
            unsafe { pages.count(range, &mut buffer) }.map_err(host)?;
        }
        let rss = (pages.internal + pages.external) * PAGE_SIZE;
        self.observed_rss_peak = self.observed_rss_peak.max(rss);
        Ok((extent, pages, self.observed_rss_peak))
    }

    pub(in crate::subsystems::linux) fn views(&self) -> Result<Vec<Map>, Pending> {
        let mut result = Vec::new();
        if self.image.is_empty() && self.owned.is_empty() {
            return Ok(result);
        }
        // clear_names splits or removes overlaps before naming or moving
        // pages. The names are disjoint but may arrive in any order. Sort
        // references only for this snapshot, without copying label bytes.
        let single = self.names.first();
        let mut sorted;
        let names = if self.names.len() <= 1 {
            single.as_slice()
        } else {
            sorted = self.names.iter().collect::<Vec<_>>();
            sorted.sort_unstable_by_key(|(r, _)| r.start);
            sorted.as_slice()
        };
        for pages in self.image.chunk_by(|a, b| {
            a.address + PAGE_SIZE == b.address
                && a.purpose == b.purpose
                && match (&a.image, &b.image) {
                    (Some((an, ao)), Some((bn, bo))) => an == bn && *ao + PAGE_SIZE as u64 == *bo,
                    (None, None) => true,
                    _ => false,
                }
        }) {
            let first = &pages[0];
            let start = first.address;
            let end = pages.last().unwrap().address + PAGE_SIZE;
            let stack = first.purpose == ImagePurpose::Stack;
            let (name, offset) = first.image.as_ref().map_or(
                (if stack { b"[stack]".as_slice() } else { b"" }, 0),
                |(name, offset)| (name.as_bytes(), *offset),
            );
            self.describe_range(
                &mut result,
                start..end,
                Map::new(name, offset, 0, 0, false),
                names,
            )?;
        }
        for mapping in &self.owned {
            let shared = matches!(
                mapping.backing,
                Backing::SharedReadOnlyFile
                    | Backing::RecoveryIndex
                    | Backing::PendingIndex { .. }
                    | Backing::SharedMemory { .. }
            );
            let view = if let Some(f) = &mapping.file {
                let (dev, ino) = match &f.source {
                    ViewSource::File(file) => {
                        let stat = file.metadata().map_err(host)?;
                        (stat.dev(), stat.ino())
                    }
                    ViewSource::Index { key, .. } => *key,
                };
                let private_index = matches!(
                    f.source,
                    ViewSource::Index {
                        private_file: Some(_),
                        ..
                    }
                );
                Map::new(&f.name, f.offset, dev, ino, shared && !private_index)
            } else {
                Map::new(b"", 0, 0, 0, shared)
            };
            self.describe_range(&mut result, mapping.range.clone(), view, names)?;
        }
        result.sort_unstable_by_key(|m| m.range.start);
        Ok(result)
    }

    fn describe_range(
        &self,
        result: &mut Vec<Map>,
        range: Range<usize>,
        view: Map,
        names: &[&(Range<usize>, Vec<u8>)],
    ) -> Result<(), Pending> {
        // Mach VM só é consultado dentro dos intervalos publicados. A resposta
        // já vem recortada ao intervalo e não leva nomes nem endereços do host.
        for region in crate::platforms::memory::protections(range.clone()).map_err(host)? {
            let start = range.start + region.range.start;
            let end = range.start + region.range.end;
            if start >= end {
                continue;
            }
            let mut emit = |part: Range<usize>, name: Option<&[u8]>| {
                let mut offset = view.offset;
                let name = if let Some(name) = name {
                    [b"[anon:", name, b"]"].concat()
                } else {
                    if view.name.starts_with(b"/") {
                        offset += (part.start - range.start) as u64;
                    }
                    view.name.clone()
                };
                result.push(Map {
                    range: part,
                    protection: region.protection.to_string(),
                    name,
                    offset,
                    dev: view.dev,
                    inode: view.inode,
                    shared: view.shared,
                });
            };
            // Preserve each named boundary, including adjacent equal labels.
            let first = names.partition_point(|(r, _)| r.end <= start);
            let mut cursor = start;
            for (named, name) in &names[first..] {
                if named.start >= end {
                    break;
                }
                if cursor < named.start {
                    emit(cursor..named.start, None);
                }
                let stop = named.end.min(end);
                emit(cursor.max(named.start)..stop, Some(name));
                cursor = stop;
            }
            if cursor < end {
                emit(cursor..end, None);
            }
        }
        Ok(())
    }

    pub(in crate::subsystems::linux) fn initial_stack_size(&self) -> Option<u64> {
        let pages = self
            .image
            .iter()
            .filter(|page| matches!(page.purpose, ImagePurpose::Stack))
            .count();
        (pages != 0).then_some(pages as u64 * PAGE_SIZE as u64)
    }
}
