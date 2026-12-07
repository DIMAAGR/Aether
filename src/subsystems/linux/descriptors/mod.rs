//! Descritores convidados do perfil de arquivos regulares somente leitura.
use super::sockets::Endpoint;
use crate::platforms::unix_stream::Listener;
use crate::subsystems::android::binder;
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
mod exports;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::sync::{Arc, Mutex};

const EMFILE: i64 = 24;
const NO_ENTRY: i64 = 2;
const O_NOFOLLOW: u32 = 0o100000;
const O_LARGEFILE: u32 = 0o400000;
const O_CLOEXEC: u32 = 0o2000000;
const O_PATH: u32 = 0o10000000;
const O_DIRECTORY: u32 = 0o40000;

#[derive(Clone)]
pub(super) struct FileResource {
    pub(super) file: Arc<File>,
    pub(super) owner: Option<(u32, u32)>,
    transferable: bool,
}

enum Content {
    Binder(Arc<Mutex<binder::OpenFile>>),
    Entropy,
    File(FileResource),
    Proc(super::procfs::Node, Option<Vec<u8>>),
    UnixStream(Arc<Endpoint>),
    UnixListener(Arc<Listener>),
    Pipe(Arc<OwnedFd>),
}

pub(super) enum PollDescriptor {
    UnixStream(Arc<Endpoint>),
    UnixListener(Arc<Listener>),
    Pipe(Arc<OwnedFd>),
}

impl AsFd for PollDescriptor {
    fn as_fd(&self) -> BorrowedFd<'_> {
        match self {
            Self::UnixStream(stream) => stream.as_fd(),
            Self::UnixListener(listener) => listener.as_fd(),
            Self::Pipe(pipe) => pipe.as_fd(),
        }
    }
}

struct Descriptor {
    content: Content,
    name: Vec<u8>,
    offset: u64,
    cloexec: bool,
    status_flags: u32,
}

pub(super) struct Descriptors {
    binder_admitted: bool,
    exports: BTreeMap<Vec<u8>, FileResource>,
    opened: BTreeMap<i32, Descriptor>,
    aliases: BTreeMap<Vec<u8>, Vec<u8>>,
    filesystems: BTreeMap<Vec<u8>, [u8; 120]>,
    relro: BTreeMap<Vec<u8>, std::ops::Range<u64>>,
}

impl Descriptors {
    pub(super) const fn new() -> Self {
        Self {
            binder_admitted: false,
            exports: BTreeMap::new(),
            opened: BTreeMap::new(),
            aliases: BTreeMap::new(),
            filesystems: BTreeMap::new(),
            relro: BTreeMap::new(),
        }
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
                    content: Content::File(FileResource {
                        file: Arc::new(stream.file),
                        owner: None,
                        transferable: false,
                    }),
                    name: format!("/dev/fd/{fd}").into_bytes(),
                    offset: 0,
                    cloexec: false,
                    status_flags,
                },
            );
        }
        Ok(())
    }

    pub(super) fn admit_binder(&mut self) {
        self.binder_admitted = true;
    }

    pub(super) fn binder_admitted(&self) -> bool {
        self.binder_admitted
    }

    pub(super) fn binder(&self, number: i32) -> Option<Arc<Mutex<binder::OpenFile>>> {
        match &self.opened.get(&number)?.content {
            Content::Binder(file) => Some(Arc::clone(file)),
            _ => None,
        }
    }

    fn open_binder(&mut self, flags: u32) -> Result<i64, super::Pending> {
        const O_RDWR: u32 = 2;
        if flags != (O_RDWR | O_CLOEXEC) {
            return Err(super::Pending("openat de Binder fora do perfil"));
        }
        let Some(number) = self.next_fd() else {
            return Ok(-EMFILE);
        };
        self.opened.insert(
            number,
            Descriptor {
                content: Content::Binder(Arc::new(Mutex::new(binder::OpenFile::default()))),
                name: binder::DEVICE.to_vec(),
                offset: 0,
                cloexec: true,
                status_flags: O_RDWR | O_LARGEFILE,
            },
        );
        Ok(i64::from(number))
    }

    pub(super) fn open(&mut self, path: &[u8], flags: u32) -> Result<i64, super::Pending> {
        if self.binder_admitted && path == binder::DEVICE {
            return self.open_binder(flags);
        }
        let device = (path == b"/dev/urandom").then_some(Content::Entropy);
        self.open_inner(path, flags, device)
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
            Content::File(file.clone())
        } else {
            return Ok(-NO_ENTRY);
        };
        if flags & O_DIRECTORY != 0 {
            match &content {
                Content::File(file)
                    if file
                        .file
                        .metadata()
                        .map_err(|_| super::Pending("metadados do diretório indisponíveis"))?
                        .is_dir() => {}
                _ => return Ok(-20),
            }
        }
        // 0–2 são reservados às streams do processo de prova.
        let Some(number) = self.next_fd() else {
            return Ok(-EMFILE);
        };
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

    fn next_fd(&self) -> Option<i32> {
        let mut number = 3i32;
        for (&used, _) in self.opened.range(3..) {
            if used != number {
                break;
            }
            number = number.checked_add(1)?;
        }
        Some(number)
    }

    pub(super) fn publish_unix_stream(&mut self, stream: Endpoint) -> std::io::Result<i32> {
        let number = self
            .next_fd()
            .ok_or_else(|| std::io::Error::other("descritores convidados esgotados"))?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::UnixStream(Arc::new(stream)),
                name: format!("socket:[{number}]").into_bytes(),
                offset: 0,
                cloexec: true,
                status_flags: 0o4000 | 2, // O_NONBLOCK | O_RDWR
            },
        );
        Ok(number)
    }

    pub(super) fn unix_stream(&self, number: i32) -> Option<Arc<Endpoint>> {
        match &self.opened.get(&number)?.content {
            Content::UnixStream(stream) => Some(Arc::clone(stream)),
            _ => None,
        }
    }

    pub(super) fn publish_unix_listener(&mut self, listener: Listener) -> std::io::Result<i32> {
        let number = self
            .next_fd()
            .ok_or_else(|| std::io::Error::other("descritores convidados esgotados"))?;
        self.opened.insert(
            number,
            Descriptor {
                content: Content::UnixListener(Arc::new(listener)),
                name: format!("socket:[{number}]").into_bytes(),
                offset: 0,
                cloexec: true,
                status_flags: 0o4000 | 2,
            },
        );
        Ok(number)
    }

    pub(super) fn unix_listener(&self, number: i32) -> Option<Arc<Listener>> {
        match &self.opened.get(&number)?.content {
            Content::UnixListener(listener) => Some(Arc::clone(listener)),
            _ => None,
        }
    }

    pub(super) fn transferable_file(&self, number: i32) -> Option<Arc<File>> {
        self.resource(number)
            .filter(|file| file.transferable)
            .map(|file| Arc::clone(&file.file))
    }

    pub(super) fn publish_transferred(
        &mut self,
        files: Vec<File>,
        cloexec: bool,
    ) -> Option<Vec<i32>> {
        let mut result = Vec::with_capacity(files.len());
        for file in files {
            let Some(fd) = self.next_fd() else {
                for fd in result {
                    self.close(fd);
                }
                return None;
            };
            self.opened.insert(
                fd,
                Descriptor {
                    content: Content::File(FileResource {
                        file: Arc::new(file),
                        owner: None,
                        transferable: true,
                    }),
                    name: format!("fd:[{fd}]").into_bytes(),
                    offset: 0,
                    cloexec,
                    status_flags: O_LARGEFILE,
                },
            );
            result.push(fd);
        }
        Some(result)
    }

    pub(super) fn publish_pipe(
        &mut self,
        [reader, writer]: [OwnedFd; 2],
        flags: u32,
    ) -> Option<[i32; 2]> {
        let add = |this: &mut Self, fd, access| {
            let number = this.next_fd()?;
            this.opened.insert(
                number,
                Descriptor {
                    content: Content::Pipe(Arc::new(fd)),
                    name: format!("pipe:[{number}]").into_bytes(),
                    offset: 0,
                    cloexec: flags & O_CLOEXEC != 0,
                    status_flags: (flags & 0o4000) | access,
                },
            );
            Some(number)
        };
        let read_fd = add(self, reader, 0)?;
        let Some(write_fd) = add(self, writer, 1) else {
            self.close(read_fd);
            return None;
        };
        Some([read_fd, write_fd])
    }

    pub(super) fn pollable(&self, number: i32) -> Result<Option<PollDescriptor>, super::Pending> {
        let Some(entry) = self.opened.get(&number) else {
            return Ok(None);
        };
        match &entry.content {
            Content::UnixStream(stream) => Ok(Some(PollDescriptor::UnixStream(Arc::clone(stream)))),
            Content::UnixListener(listener) => {
                Ok(Some(PollDescriptor::UnixListener(Arc::clone(listener))))
            }
            Content::Pipe(pipe) if entry.status_flags & 3 == 0 => {
                Ok(Some(PollDescriptor::Pipe(Arc::clone(pipe))))
            }
            _ => Err(super::Pending(
                "poll: descritor fora do perfil de socket ou leitor de pipe",
            )),
        }
    }

    pub(super) fn resource(&self, number: i32) -> Option<&FileResource> {
        match &self.opened.get(&number)?.content {
            Content::File(file) => Some(file),
            Content::Binder(..)
            | Content::Entropy
            | Content::Proc(..)
            | Content::UnixStream(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => None,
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
            Content::Binder(..)
            | Content::Entropy
            | Content::File(..)
            | Content::UnixStream(..)
            | Content::UnixListener(..)
            | Content::Pipe(..) => None,
        }
    }

    pub(super) fn resolve_io(&self, number: i32) -> Option<Arc<File>> {
        if self.opened.get(&number)?.status_flags & O_PATH != 0 {
            return None;
        }
        self.resource(number).map(|file| Arc::clone(&file.file))
    }

    pub(super) fn mapping_source(&self, number: i32) -> Option<super::memory::MappingSource> {
        let descriptor = self.opened.get(&number)?;
        if let Content::Binder(binder) = &descriptor.content {
            return Some(super::memory::MappingSource::Binder(Arc::clone(binder)));
        }
        let file = self.resolve_io(number)?;
        Some(super::memory::MappingSource::File(
            super::memory::FileMapping {
                file,
                relro: self.relro.get(&descriptor.name).cloned(),
                name: Arc::from(descriptor.name.as_slice()),
            },
        ))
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

    pub(super) fn set_status_flags(&self, fd: i32, flags: u64) -> Result<i64, super::Pending> {
        let Some(entry) = self.opened.get(&fd) else {
            return Ok(-EBADF);
        };
        if matches!(entry.content, Content::UnixStream(..)) && flags & !3 == 0o4000 {
            // The adopted socket is already nonblocking. Keep its host flags pinned.
            return Ok(0);
        }
        Err(super::Pending(
            "F_SETFL fora do perfil de socket não bloqueante",
        ))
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
            Content::Binder(..) | Content::Entropy => return Ok(Err(-25)), // ENOTTY
            Content::UnixStream(..) | Content::UnixListener(..) | Content::Pipe(..) => {
                return Err(super::Pending("FIONREAD de socket ou pipe fora do perfil"));
            }
            Content::File(file) => {
                let stat = file
                    .file
                    .metadata()
                    .map_err(|_| super::Pending("FIONREAD: metadados indisponíveis"))?;
                if !stat.is_file() {
                    return Ok(Err(-25)); // ENOTTY
                }
                stat.len()
            }
        };
        // Linux escreve a diferença no tipo int, inclusive quando f_pos > i_size.
        let offset = match &entry.content {
            Content::File(file) if file.transferable => (&*file.file)
                .stream_position()
                .map_err(|_| super::Pending("posição do descritor transferido indisponível"))?,
            _ => entry.offset,
        };
        Ok(Ok(size.wrapping_sub(offset) as i32))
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
        if let Content::File(file) = &entry.content
            && file.transferable
        {
            let origin = match how {
                0 if offset >= 0 => SeekFrom::Start(offset as u64),
                1 => SeekFrom::Current(offset),
                2 => SeekFrom::End(offset),
                _ => return Ok(-22),
            };
            return match (&*file.file).seek(origin) {
                Ok(at) => Ok(at as i64),
                Err(error) if error.kind() == std::io::ErrorKind::InvalidInput => Ok(-22),
                Err(_) => Err(super::Pending("lseek de descritor transferido recusado")),
            };
        }
        let end = match &entry.content {
            Content::Binder(..) => return Err(super::Pending("lseek em Binder fora do perfil")),
            Content::Entropy => return Err(super::Pending("lseek em dispositivo de entropia")),
            Content::UnixStream(..) | Content::UnixListener(..) | Content::Pipe(..) => {
                return Ok(-29);
            } // ESPIPE
            Content::File(file) => {
                let stat = file
                    .file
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
            Content::Binder(..) => return Err(super::Pending("read em Binder fora do perfil")),
            Content::Entropy if offset.is_some() => {
                return Err(super::Pending(
                    "leitura posicional em dispositivo de entropia",
                ));
            }
            Content::Entropy => {
                for chunk in bytes.chunks_mut(256) {
                    crate::platforms::process::entropy(chunk)
                        .map_err(|_| super::Pending("entropia do host indisponível"))?;
                }
                if !bytes.is_empty() && !copy_out(bytes) {
                    return Ok(-EFAULT);
                }
                return Ok(bytes.len() as i64);
            }
            Content::UnixStream(..) | Content::UnixListener(..) | Content::Pipe(..)
                if offset.is_some() =>
            {
                return Ok(-29);
            }
            Content::UnixStream(..) | Content::UnixListener(..) | Content::Pipe(..) => {
                return Err(super::Pending("read de socket ou pipe fora do perfil"));
            }
            Content::File(file) => match if file.transferable && offset.is_none() {
                (&*file.file).read(bytes)
            } else {
                file.file.read_at(bytes, at)
            } {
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
            return Ok(-EFAULT);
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
    fn projected_owner_belongs_to_the_export_across_aliases_and_fd_reuse() {
        let mut ds = Descriptors::new();
        ds.publish(
            b"/system/owned",
            File::open("Cargo.toml").unwrap(),
            Some((0, 1234)),
        )
        .unwrap();
        ds.publish(b"/ordinary", File::open("Cargo.toml").unwrap(), None)
            .unwrap();
        ds.alias(b"/system/alias", b"/system/owned").unwrap();
        assert_eq!(ds.by_path(b"/system/alias").unwrap().owner, Some((0, 1234)));
        assert_eq!(ds.open(b"/system/alias", 2), Ok(-EACCES));
        let fd = ds.open(b"/system/alias", O_PATH).unwrap() as i32;
        let retained = ds.resource(fd).unwrap().clone();
        assert!(ds.resolve_io(fd).is_none());
        assert_eq!(ds.close(fd), 0);
        assert_eq!(ds.open(b"/ordinary", 0), Ok(i64::from(fd)));
        assert_eq!(ds.resource(fd).unwrap().owner, None);
        assert_eq!(retained.owner, Some((0, 1234)));
    }

    #[test]
    fn export_does_not_open_host_paths_and_resolved_handle_survives_reuse() {
        let mut ds = Descriptors::new();
        ds.publish(b"/fixture", File::open("Cargo.toml").unwrap(), None)
            .unwrap();
        assert_eq!(ds.open(b"/dev/null", 0), Ok(-2));
        assert_eq!(ds.open(b"/../fixture", 0), Ok(-2));
        let fd = ds.open(b"/fixture", 0).unwrap() as i32;
        let retained = ds.resolve_io(fd).unwrap();
        assert_eq!(ds.close(fd), 0);
        assert!(ds.resolve_io(fd).is_none());
        assert_eq!(ds.open(b"/fixture", 0), Ok(i64::from(fd)));
        assert!(retained.metadata().unwrap().is_file());
        let mut data = [0; 1];
        assert_eq!(ds.read(fd, &mut data, None, |_| false), Ok(-14));
        assert_eq!(ds.read(fd, &mut data, None, |b| b == b"["), Ok(1));
    }
}
