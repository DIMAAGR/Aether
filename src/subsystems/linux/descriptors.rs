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

struct Descriptor {
    file: Arc<File>,
    offset: u64,
    cloexec: bool,
    status_flags: u32,
}

pub(super) struct Descriptors {
    exports: BTreeMap<Vec<u8>, Arc<File>>,
    opened: BTreeMap<i32, Descriptor>,
}

impl Descriptors {
    pub(super) const fn new() -> Self {
        Self {
            exports: BTreeMap::new(),
            opened: BTreeMap::new(),
        }
    }

    pub(super) fn publish(&mut self, path: &[u8], file: File) -> std::io::Result<()> {
        if path.first() != Some(&b'/')
            || path[1..]
                .split(|&b| b == b'/')
                .any(|part| matches!(part, b"" | b"." | b"..") || part.contains(&0))
            || self.exports.contains_key(path)
            || !file.metadata()?.is_file()
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "exportação de arquivo inválida",
            ));
        }
        self.exports.insert(path.to_vec(), Arc::new(file));
        Ok(())
    }

    pub(super) fn has_path(&self, path: &[u8]) -> bool {
        self.exports.contains_key(path)
    }

    pub(super) fn open(&mut self, path: &[u8], flags: u32) -> Result<i64, super::Pending> {
        const SUPPORTED: u32 = O_CLOEXEC | O_LARGEFILE | O_NOFOLLOW; // CLOEXEC, NOFOLLOW, LARGEFILE
        if flags & 3 == 1 || flags & 3 == 2 {
            return Ok(-EACCES);
        }
        if flags & !SUPPORTED != 0 {
            return Err(super::Pending("openat: flags fora do perfil"));
        }
        let Some(file) = self.exports.get(path) else {
            return Ok(-NO_ENTRY);
        };
        // 0–2 são reservados às streams do processo de prova.
        let mut number = 3i32;
        for &used in self.opened.keys() {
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
                file: Arc::clone(file),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: O_LARGEFILE | (flags & O_NOFOLLOW),
            },
        );
        Ok(i64::from(number))
    }

    pub(super) fn resolve(&self, number: i32) -> Option<Arc<File>> {
        self.opened.get(&number).map(|d| Arc::clone(&d.file))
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

    pub(super) fn read(
        &mut self,
        number: i32,
        bytes: &mut [u8],
        offset: Option<u64>,
        copy_out: impl FnOnce(&[u8]) -> bool,
    ) -> Result<i64, super::Pending> {
        let Some(entry) = self.opened.get_mut(&number) else {
            return Ok(-EBADF);
        };
        let consumed = match entry.file.read_at(bytes, offset.unwrap_or(entry.offset)) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Ok(-4),
            Err(_) => return Err(super::Pending("leitura: operação recusada pelo host")),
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
