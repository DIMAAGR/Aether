use super::syscalls::{PROT_READ, PROT_WRITE};
use super::{AddressSpace, PAGE_SIZE, Pending, host};
use crate::platforms::memory::{Protection, anonymous, protection_at};
use crate::subsystems::linux::errno::EACCES;
use std::{ops::Range, sync::Arc};

/// O loader mantém a posse. O convidado só recebe autorização sobre
/// páginas publicadas, com finalidade inicial e estado de selamento explícitos.
#[derive(Debug)]
pub(crate) struct ImagePage {
    pub(crate) address: usize,
    pub(crate) purpose: ImagePurpose,
    pub(crate) bss: bool,
    pub(crate) image: Option<(Arc<str>, u64)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ImagePurpose {
    ReadOnly,
    Code,
    Stack,
    Data,
    Relro { sealed: bool },
}

impl AddressSpace {
    pub(in crate::subsystems::linux) fn set_initial_sp(
        &mut self,
        sp: usize,
    ) -> Result<(), Pending> {
        if self
            .image
            .binary_search_by_key(&(sp / PAGE_SIZE * PAGE_SIZE), |p| p.address)
            .ok()
            .is_none_or(|i| self.image[i].purpose != ImagePurpose::Stack)
        {
            return Err(Pending("SP inicial fora da pilha publicada"));
        }
        self.initial_sp = sp;
        Ok(())
    }

    pub(in crate::subsystems::linux) fn publish_image(
        &mut self,
        pages: Vec<ImagePage>,
    ) -> Result<(), Pending> {
        if !self.image.is_empty()
            || pages.is_empty()
            || pages.windows(2).any(|w| w[0].address >= w[1].address)
        {
            return Err(Pending("páginas da imagem duplicadas ou fora de ordem"));
        }
        let codes: Vec<_> = pages
            .iter()
            .filter(|p| p.purpose == ImagePurpose::Code)
            .collect();
        for group in codes.chunk_by(|a, b| a.address + PAGE_SIZE == b.address) {
            crate::subsystems::linux::signals::add_code(
                group[0].address..group[group.len() - 1].address + PAGE_SIZE,
            )?;
        }
        self.image = pages;
        Ok(())
    }

    pub(super) fn image_pages(&self, range: &Range<usize>) -> Range<usize> {
        self.image.partition_point(|p| p.address < range.start)
            ..self.image.partition_point(|p| p.address < range.end)
    }

    pub(super) fn protect_image(
        &mut self,
        range: Range<usize>,
        pages: Range<usize>,
        prot: u64,
    ) -> Result<i64, Pending> {
        let covered = pages.len() == range.len() / PAGE_SIZE;
        if !covered {
            return Err(Pending("mprotect cruza a fronteira da imagem"));
        }
        let protection = match prot {
            0 => Protection::None,
            PROT_READ => Protection::Read,
            prot if prot == PROT_READ | PROT_WRITE => Protection::ReadWrite,
            _ => return Ok(-EACCES),
        };
        let allowed = self.image[pages.clone()].iter().all(|p| match p.purpose {
            ImagePurpose::Code => false,
            ImagePurpose::Stack => matches!(protection, Protection::None | Protection::ReadWrite),
            ImagePurpose::ReadOnly | ImagePurpose::Relro { sealed: true } => {
                protection == Protection::Read
            }
            ImagePurpose::Data | ImagePurpose::Relro { sealed: false } => {
                protection != Protection::None
            }
        });
        if !allowed {
            return Ok(-EACCES);
        }

        // SAFETY: as páginas estão publicadas pelo dono da reserva. A
        // política exclui código, lacunas, escrita em rodata e RELRO selado.
        unsafe { anonymous::protect(range.start, range.len(), protection) }.map_err(host)?;
        if protection == Protection::Read {
            for page in &mut self.image[pages] {
                if let ImagePurpose::Relro { sealed } = &mut page.purpose {
                    *sealed = true;
                }
            }
        }
        if crate::subsystems::linux::trace_enabled() {
            let (readable, writable, label) = match protection {
                Protection::None => (false, false, "---"),
                Protection::Read => (true, false, "r--"),
                Protection::ReadWrite => (true, true, "rw-"),
                _ => unreachable!("proteção de imagem já validada"),
            };
            let effective = (range.start..range.end).step_by(PAGE_SIZE).all(|p| {
                protection_at(p).is_ok_and(|v| {
                    v.is_some_and(|p| p.read == readable && p.write == writable && !p.execute)
                })
            });
            eprintln!(
                "imagem: protege {:#x} {:#x} {} efetivo={effective}",
                range.start,
                range.len(),
                label
            );
        }
        Ok(0)
    }
}
