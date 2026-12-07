//! Descritores convidados do perfil de arquivos regulares somente leitura.
use std::collections::BTreeMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::sync::Arc;

const EBADF: i64 = 9;
const EACCES: i64 = 13;
const EMFILE: i64 = 24;
const NO_ENTRY: i64 = 2;
const O_NOFOLLOW: u32 = 0o100000;
const O_LARGEFILE: u32 = 0o400000;
const O_CLOEXEC: u32 = 0o2000000;
const O_PATH: u32 = 0o10000000;
const O_DIRECTORY: u32 = 0o40000;

fn absolute(path: &[u8]) -> bool {
    path.first() == Some(&b'/')
        && !path[1..]
            .split(|&b| b == b'/')
            .any(|part| matches!(part, b"" | b"." | b"..") || part.contains(&0))
}

enum Content {
    File(Arc<File>),
    Proc(super::procfs::Node, Option<Vec<u8>>),
}

struct Descriptor {
    content: Content,
    name: Vec<u8>,
    offset: u64,
    cloexec: bool,
    status_flags: u32,
}

pub(super) struct Descriptors {
    exports: BTreeMap<Vec<u8>, Arc<File>>,
    opened: BTreeMap<i32, Descriptor>,
    aliases: BTreeMap<Vec<u8>, Vec<u8>>,
    filesystems: BTreeMap<Vec<u8>, [u8; 120]>,
    relro: BTreeMap<Vec<u8>, std::ops::Range<u64>>,
}

impl Descriptors {
    pub(super) const fn new() -> Self {
        Self {
            exports: BTreeMap::new(),
            opened: BTreeMap::new(),
            aliases: BTreeMap::new(),
            filesystems: BTreeMap::new(),
            relro: BTreeMap::new(),
        }
    }

    pub(super) fn publish_filesystem(
        &mut self,
        path: &[u8],
        stat: [u8; 120],
    ) -> std::io::Result<()> {
        if !self.exports.contains_key(path) {
            return Err(std::io::Error::other("filesystem sem recurso publicado"));
        }
        self.filesystems.insert(path.to_vec(), stat);
        Ok(())
    }

    pub(super) fn filesystem(&self, fd: i32) -> Result<Option<[u8; 120]>, super::Pending> {
        self.opened
            .get(&fd)
            .map(|d| {
                self.filesystems
                    .get(&d.name)
                    .copied()
                    .ok_or(super::Pending("filesystem sem metadados de referência"))
            })
            .transpose()
    }

    pub(super) fn filesystem_by_path(
        &self,
        path: &[u8],
    ) -> Result<Option<[u8; 120]>, super::Pending> {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        if !self.exports.contains_key(canonical) {
            return Ok(None);
        }
        self.filesystems
            .get(canonical)
            .copied()
            .map(Some)
            .ok_or(super::Pending("filesystem sem metadados de referência"))
    }

    pub(super) fn publish(&mut self, path: &[u8], file: File) -> std::io::Result<()> {
        let metadata = file.metadata()?;
        if !absolute(path) || self.has_path(path) || !(metadata.is_file() || metadata.is_dir()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "exportação de arquivo inválida",
            ));
        }
        self.exports.insert(path.to_vec(), Arc::new(file));
        Ok(())
    }

    pub(super) fn inherit_streams(&mut self) -> std::io::Result<()> {
        for stream in crate::platforms::process::inherited_streams()? {
            let fd = stream.number;
            let access = match (stream.readable, stream.writable) {
                (true, true) => 2,
                (_, true) => 1,
                _ => 0,
            };
            let status_flags = access
                | (u32::from(stream.nonblocking) * 0o4000)
                | (u32::from(stream.append) * 0o2000);
            self.opened.insert(
                fd,
                Descriptor {
                    content: Content::File(Arc::new(stream.file)),
                    name: format!("/dev/fd/{fd}").into_bytes(),
                    offset: 0,
                    cloexec: false,
                    status_flags,
                },
            );
        }
        Ok(())
    }

    pub(super) fn has_path(&self, path: &[u8]) -> bool {
        self.exports.contains_key(path) || self.aliases.contains_key(path)
    }

    pub(super) fn alias(&mut self, path: &[u8], target: &[u8]) -> std::io::Result<()> {
        if !absolute(path) || self.has_path(path) || !self.exports.contains_key(target) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "alias fora do namespace",
            ));
        }
        self.aliases.insert(path.to_vec(), target.to_vec());
        Ok(())
    }

    pub(super) fn by_path(&self, path: &[u8]) -> Option<Arc<File>> {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        self.exports.get(canonical).cloned()
    }

    pub(super) fn link(&self, path: &[u8]) -> Option<&[u8]> {
        if let Some(number) = path.strip_prefix(b"/proc/self/fd/") {
            let number = std::str::from_utf8(number).ok()?.parse::<i32>().ok()?;
            return self.opened.get(&number).map(|d| d.name.as_slice());
        }
        self.aliases.get(path).map(Vec::as_slice)
    }

    pub(super) fn open(&mut self, path: &[u8], flags: u32) -> Result<i64, super::Pending> {
        self.open_inner(path, flags, None)
    }

    pub(super) fn open_proc(
        &mut self,
        node: super::procfs::Node,
        flags: u32,
    ) -> Result<i64, super::Pending> {
        self.open_inner(node.path(), flags, Some(Content::Proc(node, None)))
    }

    fn open_inner(
        &mut self,
        path: &[u8],
        flags: u32,
        virtual_file: Option<Content>,
    ) -> Result<i64, super::Pending> {
        const SUPPORTED: u32 = O_CLOEXEC | O_LARGEFILE | O_NOFOLLOW | O_PATH | O_DIRECTORY;
        if flags & 3 == 1 || flags & 3 == 2 {
            return Ok(-EACCES);
        }
        if flags & !SUPPORTED != 0 {
            return Err(super::Pending("openat: flags fora do perfil"));
        }
        if flags & O_NOFOLLOW != 0 && self.aliases.contains_key(path) {
            return if flags & O_PATH != 0 {
                Err(super::Pending("O_PATH para link sem seguir o alvo"))
            } else {
                Ok(-40)
            };
        }
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        let content = if let Some(content) = virtual_file {
            content
        } else if let Some(file) = self.exports.get(canonical) {
            Content::File(Arc::clone(file))
        } else {
            return Ok(-NO_ENTRY);
        };
        if flags & O_DIRECTORY != 0 {
            match &content {
                Content::File(file)
                    if file
                        .metadata()
                        .map_err(|_| super::Pending("metadados do diretório indisponíveis"))?
                        .is_dir() => {}
                _ => return Ok(-20),
            }
        }
        // 0–2 são reservados às streams do processo de prova.
        let mut number = 3i32;
        for (&used, _) in self.opened.range(3..) {
            if used != number {
                break;
            }
            let Some(next) = number.checked_add(1) else {
                return Ok(-EMFILE);
            };
            number = next;
        }
        self.opened.insert(
            number,
            Descriptor {
                content,
                name: canonical.to_vec(),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: if flags & O_PATH != 0 {
                    flags & (O_PATH | O_DIRECTORY | O_NOFOLLOW)
                } else {
                    O_LARGEFILE | (flags & (O_NOFOLLOW | O_DIRECTORY))
                },
            },
        );
        Ok(i64::from(number))
    }

    pub(super) fn resolve(&self, number: i32) -> Option<Arc<File>> {
        match &self.opened.get(&number)?.content {
            Content::File(file) => Some(Arc::clone(file)),
            Content::Proc(..) => None,
        }
    }

    pub(super) fn readable(&self, number: i32) -> bool {
        self.opened
            .get(&number)
            .is_some_and(|d| d.status_flags & O_PATH == 0)
    }

    pub(super) fn materialize(
        &mut self,
        number: i32,
        render: impl FnOnce(super::procfs::Node) -> Result<Vec<u8>, super::Pending>,
    ) -> Result<(), super::Pending> {
        if let Some(d) = self.opened.get_mut(&number)
            && let Content::Proc(node, data @ None) = &mut d.content
        {
            *data = Some(render(*node)?);
        }
        Ok(())
    }

    pub(super) fn proc_node(&self, number: i32) -> Option<super::procfs::Node> {
        match &self.opened.get(&number)?.content {
            Content::Proc(node, _) => Some(*node),
            Content::File(..) => None,
        }
    }

    pub(super) fn resolve_io(&self, number: i32) -> Option<Arc<File>> {
        if self.opened.get(&number)?.status_flags & O_PATH != 0 {
            return None;
        }
        self.resolve(number)
    }

    pub(super) fn publish_relro(
        &mut self,
        path: &[u8],
        span: std::ops::Range<u64>,
    ) -> std::io::Result<()> {
        let page = super::PAGE_SIZE as u64;
        if !self.exports.contains_key(path)
            || span.is_empty()
            || span.start % page != 0
            || span.end % page != 0
        {
            return Err(std::io::Error::other("RELRO de arquivo inválido"));
        }
        self.relro.insert(path.to_vec(), span);
        Ok(())
    }

    pub(super) fn mapping_file(&self, number: i32) -> Option<super::memory::FileMapping> {
        let descriptor = self.opened.get(&number)?;
        let file = self.resolve_io(number)?;
        Some(super::memory::FileMapping {
            file,
            relro: self.relro.get(&descriptor.name).cloned(),
            name: Arc::from(descriptor.name.as_slice()),
        })
    }

    pub(super) fn set_fd_flags(&mut self, fd: i32, flags: u64) -> i64 {
        let Some(entry) = self.opened.get_mut(&fd) else {
            return -EBADF;
        };
        entry.cloexec = flags & 1 != 0;
        0
    }

    pub(super) fn fcntl(&self, fd: i32, cmd: u32) -> Result<i64, super::Pending> {
        let Some(entry) = self.opened.get(&fd) else {
            return Ok(-EBADF);
        };
        match cmd {
            1 => Ok(i64::from(entry.cloexec)),      // F_GETFD
            3 => Ok(i64::from(entry.status_flags)), // F_GETFL
            _ => Err(super::Pending("fcntl: comando fora do perfil")),
        }
    }

    pub(super) fn close(&mut self, number: i32) -> i64 {
        if self.opened.remove(&number).is_some() {
            0
        } else {
            -EBADF
        }
    }

    pub(super) fn available(&self, number: i32) -> Result<Result<i32, i64>, super::Pending> {
        let Some(entry) = self
            .opened
            .get(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(Err(-EBADF));
        };
        let size = match &entry.content {
            Content::Proc(..) => 0,
            Content::File(file) => {
                let stat = file
                    .metadata()
                    .map_err(|_| super::Pending("FIONREAD: metadados indisponíveis"))?;
                if !stat.is_file() {
                    return Ok(Err(-25)); // ENOTTY
                }
                stat.len()
            }
        };
        // Linux escreve a diferença no tipo int, inclusive quando f_pos > i_size.
        Ok(Ok(size.wrapping_sub(entry.offset) as i32))
    }

    pub(super) fn seek(
        &mut self,
        number: i32,
        offset: i64,
        how: u32,
    ) -> Result<i64, super::Pending> {
        let Some(entry) = self
            .opened
            .get_mut(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(-EBADF);
        };
        let end = match &entry.content {
            Content::File(file) => {
                let stat = file
                    .metadata()
                    .map_err(|_| super::Pending("lseek: metadados indisponíveis"))?;
                if !stat.is_file() {
                    return Ok(-29);
                }
                Some(stat.len())
            }
            Content::Proc(..) => None,
        };
        let base = match how {
            0 => 0,
            1 => entry.offset,
            2 => match end {
                Some(size) => size,
                None => return Ok(-22),
            },
            _ => {
                return Err(super::Pending(
                    "lseek fora de SEEK_SET, SEEK_CUR e SEEK_END",
                ));
            }
        };
        let Some(position) = base
            .checked_add_signed(offset)
            .filter(|at| *at <= i64::MAX as u64)
        else {
            return Ok(-22);
        };
        if position == 0
            && let Content::Proc(_, data) = &mut entry.content
        {
            *data = None;
        }
        entry.offset = position;
        Ok(position as i64)
    }

    pub(super) fn read(
        &mut self,
        number: i32,
        bytes: &mut [u8],
        offset: Option<u64>,
        copy_out: impl FnOnce(&[u8]) -> bool,
    ) -> Result<i64, super::Pending> {
        let Some(entry) = self
            .opened
            .get_mut(&number)
            .filter(|d| d.status_flags & O_PATH == 0)
        else {
            return Ok(-EBADF);
        };
        let at = offset.unwrap_or(entry.offset);
        let consumed = match &entry.content {
            Content::File(file) => match file.read_at(bytes, at) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Ok(-4),
                Err(e) if e.kind() == std::io::ErrorKind::IsADirectory => return Ok(-21),
                Err(_) => return Err(super::Pending("leitura: operação recusada pelo host")),
            },
            Content::Proc(_, data) => {
                let data = data
                    .as_ref()
                    .ok_or(super::Pending("procfs: leitura sem snapshot"))?;
                let from = (at as usize).min(data.len());
                let n = bytes.len().min(data.len() - from);
                bytes[..n].copy_from_slice(&data[from..from + n]);
                n
            }
        };
        if consumed != 0 && !copy_out(&bytes[..consumed]) {
            return Ok(-14);
        }
        if offset.is_none() {
            entry.offset += consumed as u64;
        }
        Ok(consumed as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_does_not_open_host_paths_and_resolved_handle_survives_reuse() {
        let mut ds = Descriptors::new();
        ds.publish(b"/fixture", File::open("Cargo.toml").unwrap())
            .unwrap();
        assert_eq!(ds.open(b"/dev/null", 0), Ok(-2));
        assert_eq!(ds.open(b"/../fixture", 0), Ok(-2));
        let fd = ds.open(b"/fixture", 0).unwrap() as i32;
        let retained = ds.resolve(fd).unwrap();
        assert_eq!(ds.close(fd), 0);
        assert!(ds.resolve(fd).is_none());
        assert_eq!(ds.open(b"/fixture", 0), Ok(i64::from(fd)));
        assert!(retained.metadata().unwrap().is_file());
        let mut data = [0; 1];
        assert_eq!(ds.read(fd, &mut data, None, |_| false), Ok(-14));
        assert_eq!(ds.read(fd, &mut data, None, |b| b == b"["), Ok(1));
    }
}
