//! ZIP read from the file itself. The memory is the directory and one buffer,
//! never the archive, and the file is not mapped: another program that cuts it
//! short causes an error and not a signal.

use super::directory::{EOCD_SIZE, End, MAX_COMMENT, find_eocd, read_directory};
use super::{Entry, Method, ZipError, ZipErrorKind};
use crate::shared::algorithms::checksum::Crc32;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::FileExt;

/// Room for 65,535 entries with long names.
const MAX_DIRECTORY: u64 = 32 << 20;
const BUFFER: usize = 64 * 1024;

impl From<ZipError> for io::Error {
    fn from(error: ZipError) -> Self {
        let kind = match error.kind {
            ZipErrorKind::Truncated => ErrorKind::UnexpectedEof,
            ZipErrorKind::Unsupported => ErrorKind::Unsupported,
            ZipErrorKind::Path => ErrorKind::InvalidInput,
            ZipErrorKind::Limit => ErrorKind::FileTooLarge,
            ZipErrorKind::Malformed | ZipErrorKind::Duplicate | ZipErrorKind::Checksum => {
                ErrorKind::InvalidData
            }
        };
        Self::new(kind, format!("ZIP: {error}"))
    }
}

/// A ZIP on disk with its central directory validated, like [`super::ZipArchive`].
#[derive(Debug)]
pub(crate) struct ZipFile {
    file: File,
    entries: Vec<Entry>,
}

impl ZipFile {
    pub(crate) fn open(file: File) -> io::Result<Self> {
        let length = file.metadata()?.len();
        let tail = length.min((EOCD_SIZE + MAX_COMMENT) as u64);
        let mut bytes = vec![0; tail as usize];
        file.read_exact_at(&mut bytes, length - tail)?;
        let at = find_eocd(&bytes)?;
        let end = End::read(&bytes, at, length - tail + at as u64)?;
        if end.size > MAX_DIRECTORY {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!(
                    "diretório central de {} bytes; máximo {MAX_DIRECTORY}",
                    end.size
                ),
            )
            .into());
        }
        let mut directory = vec![0; end.size as usize];
        file.read_exact_at(&mut directory, end.offset)?;
        let entries =
            read_directory::<io::Error>(&directory, &end, |at, out| file.read_exact_at(out, at))?;
        Ok(Self { file, entries })
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// The content of `entry`, decompressed as it is read. The last read
    /// checks the declared size and the CRC-32.
    pub(crate) fn reader<'a>(&'a self, entry: &'a Entry) -> EntryReader<'a> {
        EntryReader {
            file: &self.file,
            entry,
            at: entry.data_offset,
            left: entry.compressed_size,
            inflate: (entry.method == Method::Deflated).then(|| Inflate {
                state: InflateState::new_boxed(DataFormat::Raw),
                buffer: vec![0; BUFFER].into_boxed_slice(),
                at: 0,
                filled: 0,
                ended: false,
            }),
            crc: Crc32::new(),
            produced: 0,
        }
    }

    pub(crate) fn read(&self, entry: &Entry, limit: u64) -> io::Result<Vec<u8>> {
        if entry.size > limit {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!(
                    "`{}` declara {} bytes; máximo {limit}",
                    entry.name, entry.size
                ),
            )
            .into());
        }
        // Leave one byte for the EOF probe that checks size and CRC. A
        // forged size cannot force a reservation larger than one window.
        let initial = entry.size.saturating_add(1).min(BUFFER as u64);
        let mut out = Vec::with_capacity(initial as usize);
        self.reader(entry).read_to_end(&mut out)?;
        Ok(out)
    }
}

struct Inflate {
    state: Box<InflateState>,
    buffer: Box<[u8]>,
    at: usize,
    filled: usize,
    ended: bool,
}

pub(crate) struct EntryReader<'a> {
    file: &'a File,
    entry: &'a Entry,
    at: u64,
    left: u64,
    inflate: Option<Inflate>,
    crc: Crc32,
    produced: u64,
}

impl EntryReader<'_> {
    fn corrupt(&self, why: &str) -> io::Error {
        ZipError::new(
            ZipErrorKind::Checksum,
            format!("`{}`: {why}", self.entry.name),
        )
        .into()
    }

    /// Compressed bytes from the file. Zero only at the end of the entry.
    fn raw(file: &File, at: &mut u64, left: &mut u64, out: &mut [u8]) -> io::Result<usize> {
        let room = (*left).min(out.len() as u64) as usize;
        if room == 0 {
            return Ok(0);
        }
        let n = file.read_at(&mut out[..room], *at)?;
        if n == 0 {
            return Err(ZipError::new(
                ZipErrorKind::Truncated,
                "o arquivo encolheu durante a leitura",
            )
            .into());
        }
        *at += n as u64;
        *left -= n as u64;
        Ok(n)
    }

    fn advance(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let Some(inflater) = self.inflate.as_mut() else {
            return Self::raw(self.file, &mut self.at, &mut self.left, out);
        };
        while !inflater.ended {
            if inflater.at == inflater.filled {
                inflater.at = 0;
                inflater.filled = Self::raw(
                    self.file,
                    &mut self.at,
                    &mut self.left,
                    &mut inflater.buffer,
                )?;
            }
            let input = &inflater.buffer[inflater.at..inflater.filled];
            let had_input = !input.is_empty();
            let result = inflate(&mut inflater.state, input, out, MZFlush::None);
            inflater.at += result.bytes_consumed;
            match result.status {
                Ok(MZStatus::StreamEnd) => inflater.ended = true,
                Ok(MZStatus::Ok) if result.bytes_written > 0 => {}
                Ok(MZStatus::Ok) if had_input && result.bytes_consumed > 0 => continue,
                _ => return Err(self.corrupt("deflate inválido ou truncado")),
            }
            return Ok(result.bytes_written);
        }
        Ok(0)
    }
}

impl Read for EntryReader<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let n = self.advance(out)?;
        self.crc.update(&out[..n]);
        self.produced += n as u64;
        if self.produced > self.entry.size {
            return Err(self.corrupt("maior que o declarado"));
        }
        if n == 0 {
            if self.produced != self.entry.size {
                return Err(self.corrupt("menor que o declarado"));
            }
            if self.crc.finish() != self.entry.crc32 {
                return Err(self.corrupt("CRC-32 não confere"));
            }
        }
        Ok(n)
    }
}

/// Where the central directory of a ZIP begins, from its last bytes. `None`
/// when `tail` does not hold the end record.
pub(crate) fn directory_offset(tail: &[u8]) -> Option<u64> {
    let at = find_eocd(tail).ok()?;
    let end = End::read(tail, at, u64::MAX).ok()?;
    Some(end.offset)
}

#[cfg(test)]
mod tests {
    use super::super::tests::build;
    use super::*;

    fn on_disk(bytes: &[u8], test: impl FnOnce(io::Result<ZipFile>)) {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("aether-zip-file-{}-{next}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let file = File::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        test(ZipFile::open(file));
    }

    #[test]
    fn entries_are_read_in_pieces_with_their_sums() {
        let big: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let zip = build(&[("a", b"first", false), ("b", &big, true), ("c", b"", false)]);
        on_disk(&zip, |zip| {
            let zip = zip.unwrap();
            assert_eq!(zip.entries().len(), 3);
            for (name, expected) in [("a", &b"first"[..]), ("b", &big), ("c", b"")] {
                let entry = zip.find(name).unwrap();
                assert_eq!(zip.read(entry, 300_000).unwrap(), expected, "{name}");
            }
            let limit = zip.read(zip.find("b").unwrap(), 299_999).unwrap_err();
            assert_eq!(limit.kind(), ErrorKind::FileTooLarge);
        });
    }

    #[test]
    fn a_changed_byte_and_a_cut_file_fail() {
        let mut zip = build(&[("a", b"first", false)]);
        for len in [0, 10, zip.len() / 2, zip.len() - 1] {
            on_disk(&zip[..len], |zip| {
                assert_eq!(zip.unwrap_err().kind(), ErrorKind::UnexpectedEof, "{len}");
            });
        }
        zip[31] ^= 1;
        on_disk(&zip, |zip| {
            let zip = zip.unwrap();
            let error = zip.read(zip.find("a").unwrap(), 10).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData);
        });
    }
}
