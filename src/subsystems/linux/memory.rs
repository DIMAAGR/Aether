//! Operações de memória Linux AArch64 do bootstrap Bionic (AET-015).
//!
//! O convidado enxerga os intervalos que criou por `mmap` e as páginas
//! publicadas pelo loader para operações de proteção. O resto do
//! processo, inclusive o próprio Aether, aparece como não mapeado quando o host
//! também não o mapeia. Quando o host mapeia, a operação fica fora do recorte:
//! o worker para sem executá-la, em vez de devolver um erro inventado.
//!
//! Erros de argumento seguem a ordem das validações do Linux
//! (`arch/arm64/kernel/sys.c`, `mm/mmap.c`, `mm/mprotect.c`, `mm/madvise.c`).
//! `PROT_EXEC` em memória anônima é negado com `EACCES` para preservar W^X:
//! é diferença registrada, porque o Android de referência aceita.
use super::Pending;
use crate::platforms::memory::{
    Protection, Reservation, anonymous, file, protection_at, residency::ResidentPages,
};
use crate::platforms::thread_pointer::publish_fixed_code;
use std::fs::File;
use std::ops::Range;
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

/// Página que o Bionic recebe em `AT_PAGESZ` e que estas operações aplicam.
pub const PAGE_SIZE: usize = 16384;

pub(super) const MUNMAP: u64 = 215;
pub(super) const MREMAP: u64 = 216;
pub(super) const MMAP: u64 = 222;
pub(super) const MPROTECT: u64 = 226;
pub(super) const PRCTL: u64 = 167;

const ENOMEM: i64 = 12;
const EFAULT: i64 = 14;
const EACCES: i64 = 13;
const EBADF: i64 = 9;
const EINVAL: i64 = 22;

const PROT_READ: u64 = 0x1;
const PROT_WRITE: u64 = 0x2;
const PROT_EXEC: u64 = 0x4;
// PROT_SEM, PROT_BTI e PROT_MTE: válidos no arm64, fora do recorte.
const PROT_ARM64: u64 = 0x8 | 0x10 | 0x20;
const PROT_GROWSDOWN: u64 = 0x0100_0000;
const PROT_GROWSUP: u64 = 0x0200_0000;

const MAP_TYPE: u64 = 0x0f;
const MAP_SHARED: u64 = 0x01;
const MAP_PRIVATE: u64 = 0x02;
const MAP_SHARED_VALIDATE: u64 = 0x03;
const MAP_FIXED: u64 = 0x10;
const MAP_ANONYMOUS: u64 = 0x20;
const MAP_NORESERVE: u64 = 0x4000;

const MREMAP_MAYMOVE: u64 = 0x1;
const MREMAP_FIXED: u64 = 0x2;
const MREMAP_DONTUNMAP: u64 = 0x4;

const PR_SET_VMA: u64 = 0x5356_4d41;
const PR_SET_VMA_ANON_NAME: u64 = 0;

/// Mapeamentos anônimos administrados pelo convidado e páginas de imagem
/// autorizadas pelo loader. Só os primeiros aceitam `munmap` e `MAP_FIXED`.
#[derive(Debug, Default)]
pub(super) struct AddressSpace {
    owned: Vec<Mapping>,
    image: Vec<ImagePage>,
    stacks: Vec<Range<usize>>,
    thread_mappings: Vec<Range<usize>>,
    names: Vec<(Range<usize>, Vec<u8>)>,
    check_art_address_space: bool,
    initial_sp: usize,
    observed_rss_peak: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backing {
    Anonymous,
    PrivateFile,
    SharedReadOnlyFile,
    ExecutableFile,
    Relro { sealed: bool },
}

pub(super) struct FileMapping {
    pub file: std::sync::Arc<File>,
    pub relro: Option<Range<u64>>,
    pub name: Arc<[u8]>,
}

#[derive(Clone, Debug)]
struct FileView {
    name: Arc<[u8]>,
    offset: u64,
    file: Arc<File>,
}

#[derive(Debug)]
struct Mapping {
    range: Range<usize>,
    backing: Backing,
    aux: Option<std::sync::Arc<Reservation>>,
    file: Option<FileView>,
}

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

/// Parte de `range` fora do espaço do convidado.
enum Outside {
    /// Tudo pertence ao convidado.
    Nothing,
    /// Nenhum mapeamento do host toca a parte restante.
    Unmapped,
    /// O host mapeia parte do intervalo.
    Host,
}

fn page_align(len: u64) -> Option<usize> {
    usize::try_from(len)
        .ok()?
        .checked_next_multiple_of(PAGE_SIZE)
}

fn protection(prot: u64) -> Result<Protection, i64> {
    if prot & PROT_EXEC != 0 {
        return Err(-EACCES);
    }
    Ok(match prot & (PROT_READ | PROT_WRITE) {
        0 => Protection::None,
        PROT_READ => Protection::Read,
        // Como no arm64, escrita implica leitura.
        _ => Protection::ReadWrite,
    })
}

fn host(error: std::io::Error) -> Pending {
    eprintln!("linux: falha do host: {error}");
    Pending("operação de memória recusada pelo host")
}

impl AddressSpace {
    pub(super) const fn new() -> Self {
        Self {
            owned: Vec::new(),
            image: Vec::new(),
            stacks: Vec::new(),
            thread_mappings: Vec::new(),
            names: Vec::new(),
            check_art_address_space: false,
            initial_sp: 0,
            observed_rss_peak: 0,
        }
    }

    pub(super) fn check_art_address_space(&mut self) {
        self.check_art_address_space = true;
    }

    pub(super) fn initial_sp(&self) -> Option<usize> {
        (self.initial_sp != 0).then_some(self.initial_sp)
    }

    pub(super) fn virtual_size(&self) -> usize {
        self.image.len() * PAGE_SIZE + self.owned.iter().map(|m| m.range.len()).sum::<usize>()
    }

    pub(super) fn residency(&mut self) -> Result<(Range<usize>, ResidentPages, usize), Pending> {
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

    pub(super) fn set_initial_sp(&mut self, sp: usize) -> Result<(), Pending> {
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

    pub(super) fn views(&self) -> Result<Vec<super::procfs::Map>, Pending> {
        use super::procfs::Map;
        let mut result = Vec::new();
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
            self.describe_range(&mut result, start..end, Map::new(name, offset, 0, 0, false))?;
        }
        for mapping in &self.owned {
            let shared = mapping.backing == Backing::SharedReadOnlyFile;
            let view = if let Some(f) = &mapping.file {
                let stat = f.file.metadata().map_err(host)?;
                Map::new(&f.name, f.offset, stat.dev(), stat.ino(), shared)
            } else {
                Map::new(b"", 0, 0, 0, shared)
            };
            self.describe_range(&mut result, mapping.range.clone(), view)?;
        }
        result.sort_unstable_by_key(|m| m.range.start);
        Ok(result)
    }

    fn describe_range(
        &self,
        result: &mut Vec<super::procfs::Map>,
        range: Range<usize>,
        view: super::procfs::Map,
    ) -> Result<(), Pending> {
        // Mach VM só é consultado dentro dos intervalos publicados. A resposta
        // já vem recortada ao intervalo e não leva nomes nem endereços do host.
        for region in crate::platforms::memory::protections(range.clone()).map_err(host)? {
            let start = range.start + region.range.start;
            let end = range.start + region.range.end;
            let mut points = vec![start, end];
            for (named, _) in &self.names {
                points.extend(
                    [named.start, named.end]
                        .into_iter()
                        .filter(|p| start < *p && *p < end),
                );
            }
            points.sort_unstable();
            points.dedup();
            for pair in points.windows(2) {
                let mut row = view.clone();
                row.range = pair[0]..pair[1];
                row.protection = region.protection.to_string();
                if let Some((_, name)) = self.names.iter().find(|(r, _)| r.contains(&pair[0])) {
                    row.name = [b"[anon:", name.as_slice(), b"]"].concat();
                } else if row.name.starts_with(b"/") {
                    row.offset += (pair[0] - range.start) as u64;
                }
                result.push(row);
            }
        }
        Ok(())
    }

    pub(super) fn initial_stack_size(&self) -> Option<u64> {
        let pages = self
            .image
            .iter()
            .filter(|page| matches!(page.purpose, ImagePurpose::Stack))
            .count();
        (pages != 0).then_some(pages as u64 * PAGE_SIZE as u64)
    }

    pub(super) fn publish_image(&mut self, pages: Vec<ImagePage>) -> Result<(), Pending> {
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
            super::signals::add_code(group[0].address..group[group.len() - 1].address + PAGE_SIZE)?;
        }
        self.image = pages;
        Ok(())
    }

    pub(super) fn pin_stack(&mut self, range: Range<usize>) {
        self.stacks.push(range);
    }

    pub(super) fn unpin_stack(&mut self, range: &Range<usize>) {
        self.stacks.retain(|entry| entry != range);
    }

    pub(super) fn stack_conflicts(
        &self,
        range: &Range<usize>,
        keep: Option<&Range<usize>>,
    ) -> bool {
        self.stacks
            .iter()
            .any(|entry| Some(entry) != keep && entry.start < range.end && range.start < entry.end)
    }

    pub(super) fn pin_thread_mapping(
        &mut self,
        sp: usize,
        tls: usize,
        parent_tid: usize,
        child_tid: usize,
    ) -> Result<Range<usize>, Pending> {
        let Some(mapping) = self
            .owned
            .iter()
            .find(|m| m.range.contains(&sp) && m.backing == Backing::Anonymous)
        else {
            return Err(Pending("clone sem reserva anônima própria"));
        };
        let range = mapping.range.clone();
        let contains = |at: usize, size: usize| {
            at >= range.start && at.checked_add(size).is_some_and(|end| end <= range.end)
        };
        if sp % 16 != 0
            || tls % 16 != 0
            || !contains(sp, 16)
            || !contains(tls, 16)
            || !contains(parent_tid, 4)
            || !contains(child_tid, 4)
            || !self.accessible(sp, 16, true)?
            || !self.accessible(tls, 16, true)?
            || !self.atomic_word(parent_tid, true)?
            || !self.atomic_word(child_tid, true)?
        {
            return Err(Pending("clone: pilha, TID ou TLS fora da reserva RW"));
        }
        if self
            .thread_mappings
            .iter()
            .any(|r| r.start < range.end && range.start < r.end)
        {
            return Err(Pending("clone: reserva de pilha já em uso"));
        }
        self.thread_mappings.push(range.clone());
        Ok(range)
    }

    pub(super) fn unpin_thread_mapping(&mut self, range: &Range<usize>) {
        self.thread_mappings.retain(|r| r != range);
    }

    fn check_thread_backing(&self, range: &Range<usize>) -> Result<(), Pending> {
        if self
            .thread_mappings
            .iter()
            .any(|r| r.start < range.end && range.start < r.end)
        {
            return Err(Pending("memória pertence à pilha ou TLS de thread ativa"));
        }
        Ok(())
    }

    fn check_unpinned(&self, range: &Range<usize>) -> Result<(), Pending> {
        if self.stack_conflicts(range, None) {
            Err(Pending("pilha de sinais ainda registrada"))
        } else {
            Ok(())
        }
    }

    fn overlaps_immutable_file(&self, range: &Range<usize>) -> bool {
        self.owned.iter().any(|m| {
            m.range.start < range.end
                && m.range.end > range.start
                && matches!(
                    m.backing,
                    Backing::ExecutableFile | Backing::Relro { sealed: true }
                )
        })
    }

    fn image_pages(&self, range: &Range<usize>) -> Range<usize> {
        self.image.partition_point(|p| p.address < range.start)
            ..self.image.partition_point(|p| p.address < range.end)
    }

    fn protect_image(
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
        if super::trace_enabled() {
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

    fn outside(&self, range: &Range<usize>) -> Result<Outside, Pending> {
        let mut cursor = range.start;
        let mut gaps = Vec::new();
        for Mapping { range: owned, .. } in &self.owned {
            if owned.end <= cursor || owned.start >= range.end {
                continue;
            }
            if owned.start > cursor {
                gaps.push(cursor..owned.start);
            }
            cursor = cursor.max(owned.end);
        }
        if cursor < range.end {
            gaps.push(cursor..range.end);
        }
        if gaps.is_empty() {
            return Ok(Outside::Nothing);
        }
        for gap in gaps {
            if !anonymous::is_free(gap.start, gap.len()).map_err(host)? {
                return Ok(Outside::Host);
            }
        }
        Ok(Outside::Unmapped)
    }

    fn remove(&mut self, range: &Range<usize>) {
        let mut kept = Vec::with_capacity(self.owned.len() + 1);
        for Mapping {
            range: owned,
            backing,
            aux,
            file,
        } in self.owned.drain(..)
        {
            if owned.end <= range.start || owned.start >= range.end {
                kept.push(Mapping {
                    range: owned,
                    backing,
                    aux,
                    file,
                });
                continue;
            }
            if owned.start < range.start {
                kept.push(Mapping {
                    range: owned.start..range.start,
                    backing,
                    aux: aux.clone(),
                    file: file.clone(),
                });
            }
            if owned.end > range.end {
                kept.push(Mapping {
                    range: range.end..owned.end,
                    backing,
                    aux,
                    file: file.map(|mut f| {
                        f.offset += (range.end - owned.start) as u64;
                        f
                    }),
                });
            }
        }
        self.owned = kept;
        self.clear_names(range);
    }

    fn clear_names(&mut self, range: &Range<usize>) {
        let mut kept = Vec::with_capacity(self.names.len());
        for (named, name) in self.names.drain(..) {
            if named.end <= range.start || named.start >= range.end {
                kept.push((named, name));
                continue;
            }
            if named.start < range.start {
                kept.push((named.start..range.start, name.clone()));
            }
            if named.end > range.end {
                kept.push((range.end..named.end, name));
            }
        }
        self.names = kept;
    }

    fn insert(
        &mut self,
        range: Range<usize>,
        backing: Backing,
        aux: Option<std::sync::Arc<Reservation>>,
        file: Option<FileView>,
    ) {
        self.remove(&range);
        let at = self.owned.partition_point(|r| r.range.start < range.start);
        self.owned.insert(
            at,
            Mapping {
                range,
                backing,
                aux,
                file,
            },
        );
    }

    #[cfg(test)]
    pub(super) fn mmap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        self.map(args, |_| None)
    }

    pub(super) fn map(
        &mut self,
        args: [u64; 6],
        resolve: impl FnOnce(i32) -> Option<FileMapping>,
    ) -> Result<i64, Pending> {
        let [addr, len, prot, flags, fd, offset] = args;
        if offset % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let anonymous = flags & MAP_ANONYMOUS != 0;
        let kind = flags & MAP_TYPE;
        let shared = kind == MAP_SHARED || kind == MAP_SHARED_VALIDATE;
        let file = if anonymous {
            None
        } else {
            let Some(file) = resolve(fd as i32) else {
                return Ok(-EBADF);
            };
            Some(file)
        };
        if len == 0 {
            return Ok(-EINVAL);
        }
        let Some(len) = page_align(len) else {
            return Ok(-ENOMEM);
        };
        let fixed = flags & MAP_FIXED != 0;
        if fixed && addr % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if !shared && kind != MAP_PRIVATE {
            return Ok(-EINVAL);
        }
        if (anonymous && shared)
            || flags & !(MAP_TYPE | MAP_ANONYMOUS | MAP_FIXED | MAP_NORESERVE) != 0
            || prot & !(PROT_READ | PROT_WRITE | PROT_EXEC) != 0
        {
            return Err(Pending("mmap fora do perfil"));
        }
        if shared && prot & PROT_WRITE != 0 {
            return Ok(-EACCES);
        }
        let file_view = file.as_ref().map(|f| FileView {
            name: f.name.clone(),
            offset,
            file: Arc::clone(&f.file),
        });
        let exec_file = file.is_some() && prot == PROT_READ | PROT_EXEC;
        let at = if fixed {
            let start = addr as usize;
            let Some(end) = start.checked_add(len) else {
                return Ok(-ENOMEM);
            };
            self.check_unpinned(&(start..end))?;
            self.check_thread_backing(&(start..end))?;
            if self.overlaps_immutable_file(&(start..end)) {
                return Ok(-EACCES);
            }
            if !matches!(self.outside(&(start..end))?, Outside::Nothing) {
                return Err(Pending("MAP_FIXED fora do espaço do convidado"));
            }
            Some(start)
        } else {
            None
        };
        if exec_file {
            let Some(address) = at.filter(|_| !shared) else {
                return Err(Pending("mmap RX exige MAP_PRIVATE|MAP_FIXED"));
            };
            let file = &file.as_ref().expect("objeto de mmap RX").file;
            let range = address..address + len;
            // SAFETY: a política autorizou a substituição integral do intervalo.
            let aux =
                unsafe { publish_fixed_code(file, address, offset as usize, len) }.map_err(host)?;
            super::signals::remove_code(&range);
            self.insert(
                range.clone(),
                Backing::ExecutableFile,
                aux.map(std::sync::Arc::new),
                file_view,
            );
            super::signals::add_code(range)?;
            return Ok(address as i64);
        }
        let protection = match protection(prot) {
            Ok(p) => p,
            Err(errno) => return Ok(errno),
        };
        // SAFETY: sem `at`, o mapeamento é novo; com `at`, o intervalo inteiro
        // foi criado pelo convidado e só ele o usa.
        let (start, backing) = if let Some(FileMapping { file, relro, .. }) = file {
            let file_pages = offset
                ..offset
                    .checked_add(len as u64)
                    .ok_or(Pending("offset de arquivo extrapolado"))?;
            let Ok(offset) = i64::try_from(offset) else {
                return Ok(-75);
            };
            let backing = if shared {
                Backing::SharedReadOnlyFile
            } else if let Some(relro) =
                relro.filter(|_| fixed && protection == Protection::ReadWrite)
            {
                if file_pages == relro {
                    Backing::Relro { sealed: false }
                } else if file_pages.start == relro.start {
                    return Err(Pending("mmap do PT_LOAD com RELRO diverge do recorte"));
                } else {
                    Backing::PrivateFile
                }
            } else {
                Backing::PrivateFile
            };
            // SAFETY: o destino fixo só pode substituir páginas do convidado.
            let start = unsafe { file::map(file.as_fd(), at, len, offset, shared, protection) }
                .map_err(host)?;
            (start, backing)
        } else {
            let address = match at {
                // SAFETY: o destino fixo só pode substituir páginas do convidado.
                Some(_) => unsafe { anonymous::map(at, len, protection) },
                None => anonymous::hint(addr as usize / PAGE_SIZE * PAGE_SIZE, len, protection),
            }
            .map_err(host)?;
            if super::trace_enabled() && at.is_none() && (1..1u64 << 32).contains(&addr) {
                eprintln!("memoria: mmap prefere {addr:#x} tamanho={len:#x} efetivo={address:#x}");
            }
            (address, Backing::Anonymous)
        };
        if let Some(at) = at {
            super::signals::remove_code(&(at..at + len));
        }
        self.insert(start..start + len, backing, None, file_view);
        if self.check_art_address_space
            && at.is_none()
            && anonymous
            && protection == Protection::ReadWrite
            && addr != 0
            && addr < 1 << 32
            && start >= 1 << 32
        {
            // O ART deste perfil tenta ocupar a faixa baixa antes de criar
            // os objetos. Reporta a operação real e evita sua busca linear
            // em endereços que o XNU não pode oferecer ao processo ARM64.
            self.munmap([start as u64, len as u64, 0, 0, 0, 0])?;
            eprintln!(
                "ART_LOW4G pedido={addr:#x} tamanho={len:#x} efetivo={start:#x} liberado=sim"
            );
            return Err(Pending(
                "ART requer heap abaixo de 4 GiB; mmap Darwin devolveu endereço alto",
            ));
        }
        Ok(start as i64)
    }

    // Valida a origem e a proteção efetiva enquanto SPACE impede alterações
    // concorrentes no mapa. Imagens publicadas têm vida útil da sessão.
    pub(super) fn accessible(&self, at: usize, len: usize, write: bool) -> Result<bool, Pending> {
        let Some(end) = at.checked_add(len) else {
            return Ok(false);
        };
        let Some(stop) = end.checked_next_multiple_of(PAGE_SIZE) else {
            return Ok(false);
        };
        for page in (at / PAGE_SIZE * PAGE_SIZE..stop).step_by(PAGE_SIZE) {
            let owned = self.owned.iter().any(|m| m.range.contains(&page))
                || self
                    .image
                    .binary_search_by_key(&page, |p| p.address)
                    .is_ok();
            if !owned
                || !protection_at(page)
                    .map_err(host)?
                    .is_some_and(|p| if write { p.write } else { p.read })
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // Futex precisa de uma palavra residente com acesso atômico. Este perfil
    // usa anon e páginas copiadas pelo loader, sem a possibilidade de SIGBUS
    // decorrente de truncar um arquivo mapeado.
    pub(super) fn atomic_word(&self, at: usize, write: bool) -> Result<bool, Pending> {
        let page = at / PAGE_SIZE * PAGE_SIZE;
        let anonymous = self
            .owned
            .iter()
            .any(|m| m.range.contains(&page) && m.backing == Backing::Anonymous)
            || self
                .image
                .binary_search_by_key(&page, |p| p.address)
                .is_ok();
        Ok(at % 4 == 0 && anonymous && self.accessible(at, 4, write)?)
    }

    pub(super) fn mprotect(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [start, len, prot, ..] = args;
        if prot & PROT_GROWSDOWN != 0 && prot & PROT_GROWSUP != 0 || start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if len == 0 {
            return Ok(0);
        }
        let Some(range) = page_align(len).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-ENOMEM);
        };
        let valid = PROT_READ | PROT_WRITE | PROT_EXEC | PROT_ARM64;
        if prot & !(valid | PROT_GROWSDOWN | PROT_GROWSUP) != 0 {
            return Ok(-EINVAL);
        }
        if prot & (PROT_ARM64 | PROT_GROWSDOWN | PROT_GROWSUP) != 0 {
            return Err(Pending("proteção arm64 fora do recorte"));
        }
        self.check_unpinned(&range)?;
        let pages = self.image_pages(&range);
        if !pages.is_empty() {
            return self.protect_image(range, pages, prot);
        }
        let (applied, result) = match self.outside(&range)? {
            Outside::Nothing => (range.end, 0),
            // Como no Linux, as páginas anteriores ao primeiro buraco mudam
            // antes do ENOMEM; com o início não mapeado, nada muda.
            Outside::Unmapped => (self.mapped_prefix(&range), -ENOMEM),
            Outside::Host => return Err(Pending("mprotect fora do espaço do convidado")),
        };
        if self.owned.iter().any(|m| {
            m.backing == Backing::ExecutableFile
                && m.range.start < applied
                && m.range.end > range.start
        }) {
            return Ok(-EACCES);
        }
        let protection = match protection(prot) {
            Ok(p) => p,
            Err(errno) => return Ok(errno),
        };
        if protection == Protection::ReadWrite {
            if let Some(denied) = self.owned.iter().find(|m| {
                matches!(
                    m.backing,
                    Backing::SharedReadOnlyFile | Backing::Relro { sealed: true }
                ) && m.range.start < applied
                    && m.range.end > range.start
            }) {
                let prefix = denied.range.start.saturating_sub(range.start);
                if prefix != 0 {
                    // SAFETY: trecho anterior à VMA que negou escrita, coberto pelo convidado.
                    unsafe { anonymous::protect(range.start, prefix, protection) }.map_err(host)?;
                }
                return Ok(-EACCES);
            }
        }
        if applied > range.start {
            if protection == Protection::Read
                && self.owned.iter().any(|m| {
                    m.backing == (Backing::Relro { sealed: false })
                        && m.range.start < applied
                        && m.range.end > range.start
                        && (range.start > m.range.start || applied < m.range.end)
                })
            {
                return Err(Pending("selamento parcial de RELRO fora do perfil"));
            }
            // SAFETY: o trecho foi criado pelo convidado e só ele o usa.
            unsafe { anonymous::protect(range.start, applied - range.start, protection) }
                .map_err(host)?;
            if protection == Protection::Read {
                for mapping in &mut self.owned {
                    if mapping.backing == (Backing::Relro { sealed: false })
                        && mapping.range.start >= range.start
                        && mapping.range.end <= applied
                    {
                        mapping.backing = Backing::Relro { sealed: true };
                        if super::trace_enabled() {
                            let read_only =
                                mapping.range.clone().step_by(PAGE_SIZE).all(|address| {
                                    protection_at(address).is_ok_and(|p| {
                                        p.is_some_and(|p| p.read && !p.write && !p.execute)
                                    })
                                });
                            eprintln!(
                                "biblioteca: RELRO selado {:#x} bytes efetivo={read_only}",
                                mapping.range.len()
                            );
                        }
                    }
                }
            }
        }
        Ok(result)
    }

    pub(super) fn madvise(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [address, length, advice, ..] = args;
        if address % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(length) = page_align(length) else {
            return Ok(-EINVAL);
        };
        let start = address as usize;
        let Some(end) = start.checked_add(length) else {
            return Ok(-EINVAL);
        };
        if length == 0 {
            return Ok(0);
        }
        let range = start..end;
        if advice == 1 {
            return match self.outside(&range)? {
                Outside::Nothing => {
                    // SAFETY: a consulta acima confirmou a posse integral do intervalo.
                    unsafe { anonymous::advise_random(start, length) }.map_err(host)?;
                    Ok(0)
                }
                Outside::Unmapped => Ok(-ENOMEM),
                Outside::Host => Err(Pending("MADV_RANDOM fora do espaço do convidado")),
            };
        }
        if advice != 4 {
            return Err(Pending("madvise fora do perfil"));
        }
        self.check_unpinned(&range)?;
        let pages = self.image_pages(&range);
        if pages.is_empty() {
            match self.outside(&range)? {
                Outside::Unmapped => return Ok(-ENOMEM),
                Outside::Host => return Err(Pending("madvise fora do espaço do convidado")),
                Outside::Nothing => {}
            }
            if self.owned.iter().any(|m| {
                m.range.start < end && start < m.range.end && m.backing != Backing::Anonymous
            }) {
                return Err(Pending("MADV_DONTNEED em arquivo fora do perfil"));
            }
        } else {
            let frame = std::ptr::addr_of!(address) as usize;
            if pages.len() != range.len() / PAGE_SIZE
                || !self.image[pages]
                    .iter()
                    .all(|page| page.purpose == ImagePurpose::Stack)
                || !crate::platforms::process::is_initial_thread()
                || end > frame / PAGE_SIZE * PAGE_SIZE
            {
                return Err(Pending(
                    "MADV_DONTNEED fora da parte inativa da pilha inicial",
                ));
            }
        }
        // Uma consulta Mach por região, não por página: o from-space do
        // SemiSpace tem 256 MiB. Toda página precisa estar mapeada.
        let mut runs: Vec<(Range<usize>, Protection)> = Vec::new();
        let mut cursor = start;
        for region in crate::platforms::memory::protections(range.clone()).map_err(host)? {
            let run = start + region.range.start..start + region.range.end;
            if run.start != cursor {
                return Err(Pending("página ausente durante MADV_DONTNEED"));
            }
            let observed = region.protection;
            let protection = match (observed.read, observed.write, observed.execute) {
                (false, false, false) => Protection::None,
                (true, false, false) => Protection::Read,
                (true, true, false) => Protection::ReadWrite,
                _ => return Err(Pending("proteção de página incompatível com MADV_DONTNEED")),
            };
            cursor = run.end;
            if let Some((last, _)) = runs.last_mut().filter(|(_, p)| *p == protection) {
                last.end = run.end;
            } else {
                runs.push((run, protection));
            }
        }
        if cursor != end {
            return Err(Pending("página ausente durante MADV_DONTNEED"));
        }
        for (run, protection) in runs {
            // SAFETY: MAP_FIXED substitui apenas páginas anônimas do convidado.
            // O intervalo e as permissões são os mesmos, e os dados ficam zerados.
            unsafe { anonymous::map(Some(run.start), run.len(), protection) }.map_err(host)?;
        }
        Ok(0)
    }

    pub(super) fn msync_probe(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [address, size, flags, ..] = args;
        if address % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        if flags != 0 {
            return Err(Pending("msync com sincronização explícita fora do perfil"));
        }
        let start = address as usize;
        let Some(end) = page_align(size).and_then(|size| start.checked_add(size)) else {
            return Ok(-ENOMEM);
        };
        // Com flags zero, Linux consulta as VMAs e não bloqueia em writeback.
        // Ausência na visão do convidado inclui regiões reservadas ao host.
        for page in (start..end).step_by(PAGE_SIZE) {
            if !self.owned.iter().any(|m| m.range.contains(&page))
                && self
                    .image
                    .binary_search_by_key(&page, |p| p.address)
                    .is_err()
            {
                return Ok(-ENOMEM);
            }
        }
        Ok(0)
    }

    /// Fim do trecho contínuo do convidado que começa em `range.start`.
    fn mapped_prefix(&self, range: &Range<usize>) -> usize {
        let mut end = range.start;
        for Mapping { range: owned, .. } in &self.owned {
            if owned.start <= end && owned.end > end {
                end = owned.end.min(range.end);
            }
        }
        end
    }

    pub(super) fn munmap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [start, len, ..] = args;
        if start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(range) = page_align(len).filter(|&len| len != 0).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-EINVAL);
        };
        self.check_unpinned(&range)?;
        self.check_thread_backing(&range)?;
        if matches!(self.outside(&range)?, Outside::Host) {
            return Err(Pending("munmap fora do espaço do convidado"));
        }
        let owned: Vec<_> = self
            .owned
            .iter()
            .map(|m| &m.range)
            .filter(|r| r.start < range.end && r.end > range.start)
            .map(|r| r.start.max(range.start)..r.end.min(range.end))
            .collect();
        for piece in owned {
            // SAFETY: trecho criado pelo convidado; deixa de ser dele abaixo.
            unsafe { anonymous::unmap(piece.start, piece.len()) }.map_err(host)?;
            self.remove(&piece);
            super::signals::remove_code(&piece);
        }
        Ok(0)
    }

    /// Recorte do linker: mover páginas sem mudar o tamanho, com
    /// `MREMAP_MAYMOVE | MREMAP_FIXED`, entre intervalos do convidado. O kernel
    /// de referência (6.6) confere a origem antes de desfazer o destino.
    pub(super) fn mremap(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [old, old_len, new_len, flags, new, _] = args;
        if flags & !(MREMAP_MAYMOVE | MREMAP_FIXED | MREMAP_DONTUNMAP) != 0
            || flags & MREMAP_FIXED != 0 && flags & MREMAP_MAYMOVE == 0
            || flags & MREMAP_DONTUNMAP != 0 && (flags & MREMAP_MAYMOVE == 0 || old_len != new_len)
            || old % PAGE_SIZE as u64 != 0
        {
            return Ok(-EINVAL);
        }
        let (Some(old_len), Some(len)) = (page_align(old_len), page_align(new_len)) else {
            return Ok(-EINVAL);
        };
        if len == 0 {
            return Ok(-EINVAL);
        }
        if flags != MREMAP_MAYMOVE | MREMAP_FIXED || old_len != len {
            return Err(Pending("mremap fora do recorte"));
        }
        let range = |start: u64| Some(start as usize..(start as usize).checked_add(len)?);
        let (Some(from), Some(to)) = (range(old), range(new)) else {
            return Ok(-EINVAL);
        };
        if new % PAGE_SIZE as u64 != 0 || from.start < to.end && to.start < from.end {
            return Ok(-EINVAL);
        }
        self.check_unpinned(&from)?;
        self.check_unpinned(&to)?;
        self.check_thread_backing(&from)?;
        self.check_thread_backing(&to)?;
        if self.overlaps_immutable_file(&to) {
            return Ok(-EACCES);
        }
        match self.outside(&from)? {
            Outside::Nothing => {}
            Outside::Unmapped => return Ok(-EFAULT),
            Outside::Host => return Err(Pending("mremap fora do espaço do convidado")),
        }
        if !matches!(self.outside(&to)?, Outside::Nothing) {
            return Err(Pending("destino de mremap fora do espaço do convidado"));
        }
        if self.owned.iter().any(|m| {
            m.range.start < from.end && m.range.end > from.start && m.backing != Backing::Anonymous
        }) {
            return Err(Pending("mremap de arquivo fora do perfil"));
        }
        let moved_names: Vec<_> = self
            .names
            .iter()
            .filter_map(|(named, name)| {
                let start = named.start.max(from.start);
                let end = named.end.min(from.end);
                (start < end).then(|| {
                    (
                        to.start + (start - from.start)..to.start + (end - from.start),
                        name.clone(),
                    )
                })
            })
            .collect();
        // SAFETY: origem e destino foram criados pelo convidado e não se
        // sobrepõem; só ele os usa.
        unsafe { anonymous::move_pages(from.start, to.start, len) }.map_err(host)?;
        super::signals::remove_code(&to);
        self.remove(&from);
        self.insert(to, Backing::Anonymous, None, None);
        self.names.extend(moved_names);
        Ok(new as i64)
    }

    /// Os nomes pertencem à visão Linux do espaço convidado.
    pub(super) fn name(&mut self, args: [u64; 6]) -> Result<i64, Pending> {
        let [option, kind, start, len, address, _] = args;
        if option != PR_SET_VMA || kind != PR_SET_VMA_ANON_NAME {
            return Err(Pending("prctl fora do recorte"));
        }
        if start % PAGE_SIZE as u64 != 0 {
            return Ok(-EINVAL);
        }
        let Some(range) = page_align(len).and_then(|len| {
            let start = start as usize;
            Some(start..start.checked_add(len)?)
        }) else {
            return Ok(-EINVAL);
        };
        if range.is_empty() {
            return Ok(0);
        }
        let mut name = Vec::new();
        if address != 0 {
            for index in 0..80 {
                let Some(at) = (address as usize).checked_add(index) else {
                    return Ok(-14);
                };
                let mut byte = [0];
                if !self.accessible(at, 1, false)?
                    || !crate::platforms::memory::copy::read(at, &mut byte)
                {
                    return Ok(-14);
                }
                if byte[0] == 0 {
                    break;
                }
                if index == 79 || !(b' '..=b'~').contains(&byte[0]) || b"\\`$[]".contains(&byte[0])
                {
                    return Ok(-EINVAL);
                }
                name.push(byte[0]);
            }
        }
        let named_image;
        let pages = self.image_pages(&range);
        if !pages.is_empty() {
            if pages.len() != range.len() / PAGE_SIZE {
                return Err(Pending("nome cruza a fronteira da imagem"));
            }
            // PT_LOAD de arquivo só permite nomear as páginas inteiramente BSS.
            if !self.image[pages].iter().all(|p| p.bss) {
                return Ok(-EBADF);
            }
            named_image = true;
        } else if self.owned.iter().any(|m| {
            m.range.start < range.end
                && m.range.end > range.start
                && m.backing != Backing::Anonymous
        }) {
            return Ok(-EBADF);
        } else {
            named_image = false;
            match self.outside(&range)? {
                Outside::Nothing => {}
                Outside::Unmapped => return Ok(-ENOMEM),
                Outside::Host => return Err(Pending("prctl fora do espaço do convidado")),
            }
        }
        self.clear_names(&range);
        if named_image && super::trace_enabled() {
            eprintln!(
                "imagem: nome {:#x} {:#x} {}",
                range.start,
                range.len(),
                String::from_utf8_lossy(&name)
            );
        }
        if address != 0 {
            self.names.push((range, name));
        }
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RW: u64 = PROT_READ | PROT_WRITE;
    const ANON: u64 = MAP_PRIVATE | MAP_ANONYMOUS;

    fn call(
        op: fn(&mut AddressSpace, [u64; 6]) -> Result<i64, Pending>,
        s: &mut AddressSpace,
        a: &[u64],
    ) -> i64 {
        let mut args = [0; 6];
        args[..a.len()].copy_from_slice(a);
        op(s, args).unwrap()
    }

    #[test]
    fn guest_ranges_track_mapping_protection_and_release() {
        crate::shared::testing::isolated(
            module_path!(),
            "guest_ranges_track_mapping_protection_and_release",
            || {
                let mut s = AddressSpace::new();
                let p = PAGE_SIZE as u64;
                let a = call(
                    AddressSpace::mmap,
                    &mut s,
                    &[0, 3 * p, 0, ANON, u64::MAX, 0],
                );
                assert!(a > 0 && a as u64 % p == 0);
                let a = a as u64;
                assert_eq!(call(AddressSpace::mprotect, &mut s, &[a + p, p, RW]), 0);
                assert_eq!(
                    call(
                        AddressSpace::mmap,
                        &mut s,
                        &[a + p, 1, PROT_READ, ANON | MAP_FIXED, u64::MAX, 0]
                    ),
                    (a + p) as i64
                );
                assert_eq!(call(AddressSpace::munmap, &mut s, &[a + p, p]), 0);
                assert_eq!(
                    s.owned.iter().map(|m| m.range.clone()).collect::<Vec<_>>(),
                    [
                        a as usize..(a + p) as usize,
                        (a + 2 * p) as usize..(a + 3 * p) as usize
                    ]
                );
                assert_eq!(
                    call(AddressSpace::mprotect, &mut s, &[a, 2 * p, PROT_READ]),
                    -ENOMEM
                );
                let observed = |at: u64| {
                    crate::platforms::memory::protection_at(at as usize)
                        .unwrap()
                        .unwrap()
                        .to_string()
                };
                assert_eq!(observed(a), "r--");
                assert_eq!(
                    call(AddressSpace::mprotect, &mut s, &[a + p, 2 * p, 0]),
                    -ENOMEM
                );
                assert_eq!(observed(a + 2 * p), "---");
                assert_eq!(call(AddressSpace::name, &mut s, &[PR_SET_VMA, 0, a, 1]), 0);
                assert_eq!(call(AddressSpace::munmap, &mut s, &[a, 3 * p]), 0);
                assert!(s.owned.is_empty());
            },
        );
    }

    #[test]
    fn dontneed_zeroes_mixed_runs_and_keeps_their_protection() {
        let mut s = AddressSpace::new();
        let p = PAGE_SIZE as u64;
        let a = call(
            AddressSpace::mmap,
            &mut s,
            &[0, 4 * p, RW, ANON, u64::MAX, 0],
        ) as u64;
        for page in 0..4 {
            // SAFETY: a página pertence ao mapeamento RW recém-criado.
            unsafe { *((a + page * p) as *mut u8) = 0x5a };
        }
        assert_eq!(
            call(AddressSpace::mprotect, &mut s, &[a + p, p, PROT_READ]),
            0
        );
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[a + 2 * p, p, 0]), 0);
        assert_eq!(call(AddressSpace::madvise, &mut s, &[a, 4 * p, 4]), 0);
        let observed = |at: u64| {
            crate::platforms::memory::protection_at(at as usize)
                .unwrap()
                .unwrap()
                .to_string()
        };
        assert_eq!(
            [
                observed(a),
                observed(a + p),
                observed(a + 2 * p),
                observed(a + 3 * p)
            ],
            ["rw-", "r--", "---", "rw-"]
        );
        // SAFETY: páginas legíveis do mesmo mapeamento.
        unsafe {
            assert_eq!(*(a as *const u8), 0);
            assert_eq!(*((a + p) as *const u8), 0);
            assert_eq!(*((a + 3 * p) as *const u8), 0);
        }
        assert_eq!(call(AddressSpace::munmap, &mut s, &[a + p, p]), 0);
        assert_eq!(call(AddressSpace::madvise, &mut s, &[a, 4 * p, 4]), -ENOMEM);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[a, 4 * p]), 0);
    }

    #[test]
    fn linux_argument_errors_come_before_the_profile() {
        let mut s = AddressSpace::new();
        let p = PAGE_SIZE as u64;
        assert_eq!(
            call(AddressSpace::mmap, &mut s, &[0, 0, RW, ANON, u64::MAX, 0]),
            -EINVAL
        );
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[0, p, RW, MAP_ANONYMOUS, u64::MAX, 0]
            ),
            -EINVAL
        );
        assert_eq!(
            call(AddressSpace::mmap, &mut s, &[0, p, RW, ANON, u64::MAX, 1]),
            -EINVAL
        );
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[1, p, RW, ANON | MAP_FIXED, u64::MAX, 0]
            ),
            -EINVAL
        );
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[1, p, RW]), -EINVAL);
        assert_eq!(call(AddressSpace::mprotect, &mut s, &[p, 0, 0x40]), 0);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[1, p]), -EINVAL);
        assert_eq!(call(AddressSpace::munmap, &mut s, &[p, 0]), -EINVAL);
        assert_eq!(
            call(
                AddressSpace::mmap,
                &mut s,
                &[0, p, RW | PROT_EXEC, ANON, u64::MAX, 0]
            ),
            -EACCES
        );
        assert!(s.owned.is_empty());
    }

    #[test]
    fn mremap_moves_guest_pages_and_checks_the_source_first() {
        crate::shared::testing::isolated(
            module_path!(),
            "mremap_moves_guest_pages_and_checks_the_source_first",
            || {
                let mut s = AddressSpace::new();
                let p = PAGE_SIZE as u64;
                let fixed = MREMAP_MAYMOVE | MREMAP_FIXED;
                let r = call(
                    AddressSpace::mmap,
                    &mut s,
                    &[0, 4 * p, 0, ANON, u64::MAX, 0],
                ) as u64;
                let a = call(AddressSpace::mmap, &mut s, &[0, p, RW, ANON, u64::MAX, 0]) as u64;
                assert_eq!(
                    call(AddressSpace::mremap, &mut s, &[a, p, p, fixed, r + p]),
                    (r + p) as i64
                );
                assert_eq!(
                    call(AddressSpace::mremap, &mut s, &[a, p, p, fixed, r]),
                    -EFAULT
                );
                assert_eq!(
                    call(
                        AddressSpace::mremap,
                        &mut s,
                        &[r, p, p, MREMAP_FIXED, r + p]
                    ),
                    -EINVAL
                );
                assert_eq!(
                    call(
                        AddressSpace::mremap,
                        &mut s,
                        &[r, 2 * p, 2 * p, fixed, r + p]
                    ),
                    -EINVAL
                );
                assert!(s.mremap([r, p, 2 * p, fixed, r + 2 * p, 0]).is_err());
                assert_eq!(
                    s.owned.iter().map(|r| r.range.len()).sum::<usize>(),
                    4 * PAGE_SIZE
                );
                assert_eq!(call(AddressSpace::munmap, &mut s, &[r, 4 * p]), 0);
                assert!(s.owned.is_empty());
            },
        );
    }

    #[test]
    fn host_memory_is_outside_the_guest() {
        let mut s = AddressSpace::new();
        let host = vec![0u8; 4 * PAGE_SIZE];
        let at = (host.as_ptr() as u64).next_multiple_of(PAGE_SIZE as u64);
        let p = PAGE_SIZE as u64;
        assert!(s.munmap([at, p, 0, 0, 0, 0]).is_err());
        assert!(s.mprotect([at, p, PROT_READ, 0, 0, 0]).is_err());
        assert!(s.mmap([at, p, RW, ANON | MAP_FIXED, u64::MAX, 0]).is_err());
        assert_eq!(s.mmap([0, p, RW, MAP_PRIVATE, 3, 0]).unwrap(), -EBADF);
        assert_eq!(host[PAGE_SIZE], 0);
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::platforms::memory::{Reservation, protection_at};

    #[test]
    fn procfs_only_observes_authorized_guest_regions() {
        let mut host_only = Reservation::new(PAGE_SIZE).unwrap();
        host_only
            .load(0..PAGE_SIZE, 0, &[42], Protection::ReadWrite)
            .unwrap();
        let mut space = AddressSpace::new();
        let start = space
            .mmap([0, PAGE_SIZE as u64, 3, 0x22, u64::MAX, 0])
            .unwrap() as usize;
        let view = space.views().unwrap();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].range, start..start + PAGE_SIZE);
        assert!(!view[0].range.contains(&host_only.base()));
        assert_eq!(view[0].protection, "rw-");
        let (extent, resident, _) = space.residency().unwrap();
        assert_eq!(extent, start..start + PAGE_SIZE);
        assert_eq!(resident.internal, 0);
        // SAFETY: a faixa é RW e possui uma página que segue sob controle do teste.
        unsafe { std::ptr::write_volatile(start as *mut u8, 42) };
        let (_, resident, peak) = space.residency().unwrap();
        assert_eq!(
            (resident.internal, resident.internal_dirty, peak),
            (1, 1, PAGE_SIZE)
        );
        assert_eq!(
            space.munmap([start as u64, PAGE_SIZE as u64, 0, 0, 0, 0]),
            Ok(0)
        );
        assert!(space.views().unwrap().is_empty());
    }

    #[test]
    fn protects_guest_image_by_purpose_and_seal() {
        crate::shared::testing::isolated(
            module_path!(),
            "protects_guest_image_by_purpose_and_seal",
            || {
                let p = PAGE_SIZE;
                let mut image = Reservation::new(5 * p).unwrap();
                for (i, protection) in [
                    Protection::ReadWrite,
                    Protection::ReadWrite,
                    Protection::ReadExecute,
                    Protection::Read,
                ]
                .into_iter()
                .enumerate()
                {
                    image
                        .load(i * p..(i + 1) * p, i * p, &[], protection)
                        .unwrap();
                }
                let base = image.base();
                let mut space = AddressSpace::new();
                space
                    .publish_image(vec![
                        ImagePage {
                            address: base,
                            purpose: ImagePurpose::Data,
                            bss: true,
                            image: None,
                        },
                        ImagePage {
                            address: base + p,
                            purpose: ImagePurpose::Relro { sealed: false },
                            bss: false,
                            image: None,
                        },
                        ImagePage {
                            address: base + 2 * p,
                            purpose: ImagePurpose::Code,
                            bss: false,
                            image: None,
                        },
                        ImagePage {
                            address: base + 3 * p,
                            purpose: ImagePurpose::ReadOnly,
                            bss: false,
                            image: None,
                        },
                    ])
                    .unwrap();
                let args = |offset: usize, len: usize, prot| {
                    [(base + offset) as u64, len as u64, prot, 0, 0, 0]
                };
                let observed = |offset| protection_at(base + offset).unwrap().unwrap().to_string();
                assert_eq!(space.mprotect(args(0, 2 * p, PROT_READ)).unwrap(), 0);
                assert_eq!(observed(0), "r--");
                assert_eq!(observed(p), "r--");
                assert_eq!(space.mprotect(args(0, 2 * p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(0), "r--");
                assert_eq!(space.mprotect(args(0, p, 3)).unwrap(), 0);
                assert_eq!(observed(0), "rw-");
                assert_eq!(space.mprotect(args(0, p, 7)).unwrap(), -EACCES);
                assert_eq!(space.mprotect(args(2 * p, p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(2 * p), "r-x");
                assert_eq!(space.mprotect(args(3 * p, p, 3)).unwrap(), -EACCES);
                assert_eq!(observed(3 * p), "r--");
                assert!(space.mprotect(args(3 * p, 2 * p, PROT_READ)).is_err());
                assert!(space.munmap(args(0, p, 0)).is_err());
                assert!(
                    space
                        .mmap([base as u64, p as u64, 3, 0x32, u64::MAX, 0])
                        .is_err()
                );
                assert_eq!(
                    space
                        .name([PR_SET_VMA, 0, base as u64, p as u64, 0, 0])
                        .unwrap(),
                    0
                );
                assert_eq!(
                    space
                        .name([PR_SET_VMA, 0, (base + p) as u64, p as u64, 0, 0])
                        .unwrap(),
                    -9
                );
                assert_eq!(observed(4 * p), "---");
                image.release().unwrap();
            },
        );
    }
}
