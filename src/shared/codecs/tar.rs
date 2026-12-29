//! Reader of tar: ustar, long names of GNU and pax. One pass, one block of
//! memory. Only files and directories exist here: links, devices and sparse
//! files are refused, and so is any name that could leave its folder.

use super::entry_path::unsafe_reason;
use std::io::{self, ErrorKind, Read};

const BLOCK: usize = 512;
/// The same limit the ZIP reader puts on a name.
const MAX_NAME: usize = 1024;
/// A pax header carries a few short records.
const MAX_PAX: u64 = 64 * 1024;

fn malformed(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, format!("tar: {message}"))
}

fn refused(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, format!("tar: {message}"))
}

/// What could reach outside the folder it is meant for.
fn escapes(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, format!("tar: {message}"))
}

fn truncated() -> io::Error {
    io::Error::new(ErrorKind::UnexpectedEof, "tar: arquivo truncado")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Relative and safe. A directory has no trailing `/`.
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) directory: bool,
}

/// Reads as the content of the entry that [`TarReader::next_entry`] gave last.
pub(crate) struct TarReader<R> {
    source: R,
    /// Content of the current entry still unread.
    left: u64,
    /// Zeros that complete its last block.
    padding: u64,
    entries: usize,
    max_entries: usize,
    ended: bool,
}

impl<R: Read> TarReader<R> {
    pub(crate) fn new(source: R, max_entries: usize) -> Self {
        Self {
            source,
            left: 0,
            padding: 0,
            entries: 0,
            max_entries,
            ended: false,
        }
    }

    /// The next file or directory, skipping what is left of the current one.
    /// `None` only after reading the source to its end, so that the sums of
    /// the compression around it were checked too.
    pub(crate) fn next_entry(&mut self) -> io::Result<Option<Entry>> {
        let mut long_name: Option<String> = None;
        let mut pax = Pax::default();
        loop {
            self.skip()?;
            let Some(header) = self.header()? else {
                if long_name.is_some() || pax != Pax::default() {
                    return Err(malformed("nome longo sem arquivo"));
                }
                return Ok(None);
            };
            self.entries += 1;
            if self.entries > self.max_entries {
                return Err(io::Error::new(
                    ErrorKind::FileTooLarge,
                    format!("tar: mais de {} registros", self.max_entries),
                ));
            }
            let size = number(&header[124..136])?;
            match header[156] {
                b'L' => {
                    let mut bytes = self.metadata(size, MAX_NAME as u64 + 1)?;
                    // Only the bytes before the terminator are the name. Reuse
                    // this bounded GNU payload, not a larger pax record buffer.
                    bytes.truncate(cut(&bytes).len());
                    let name =
                        String::from_utf8(bytes).map_err(|_| malformed("nome não é UTF-8"))?;
                    if long_name.replace(name).is_some() {
                        return Err(malformed("dois nomes para um arquivo"));
                    }
                }
                b'x' => {
                    let bytes = self.metadata(size, MAX_PAX)?;
                    if pax != Pax::default() {
                        return Err(malformed("dois cabeçalhos pax para um arquivo"));
                    }
                    pax = Pax::parse(&bytes)?;
                }
                b'g' => {
                    let bytes = self.metadata(size, MAX_PAX)?;
                    if Pax::parse(&bytes)? != Pax::default() {
                        return Err(refused("cabeçalho pax global que muda nome ou tamanho"));
                    }
                }
                kind => {
                    if pax.path.is_some() && long_name.is_some() {
                        return Err(malformed("dois nomes para um arquivo"));
                    }
                    let name = match pax.path.take().or(long_name.take()) {
                        Some(name) => name,
                        None => header_name(&header)?,
                    };
                    return self.entry(kind, name, pax.size.unwrap_or(size)).map(Some);
                }
            }
        }
    }

    fn entry(&mut self, kind: u8, mut name: String, size: u64) -> io::Result<Entry> {
        let shown = name.escape_debug();
        let directory = match kind {
            // Before ustar a directory was a file whose name ended with `/`.
            0 | b'0' => name.ends_with('/'),
            b'5' => true,
            b'1' | b'2' | b'K' => return Err(escapes(format_args!("`{shown}` é um link"))),
            b'S' => return Err(refused(format_args!("`{shown}` é esparso"))),
            other => {
                return Err(refused(format_args!(
                    "`{shown}` tem o tipo {:?}",
                    char::from(other)
                )));
            }
        };
        if name.len() > MAX_NAME {
            return Err(malformed("nome longo demais"));
        }
        if let Some(why) = unsafe_reason(&name) {
            return Err(escapes(format_args!("caminho `{shown}` {why}")));
        }
        if directory && size != 0 {
            return Err(malformed(format_args!("diretório `{shown}` com conteúdo")));
        }
        self.content(size);
        // Validate the original path first. Removing a slash before
        // unsafe_reason would turn an empty last component into a valid path.
        if name.ends_with('/') {
            name.pop();
        }
        Ok(Entry {
            path: name,
            size,
            directory,
        })
    }

    fn content(&mut self, size: u64) {
        self.left = size;
        self.padding = (BLOCK as u64 - size % BLOCK as u64) % BLOCK as u64;
    }

    fn metadata(&mut self, size: u64, limit: u64) -> io::Result<Vec<u8>> {
        if size > limit {
            return Err(malformed("cabeçalho estendido grande demais"));
        }
        self.content(size);
        let mut bytes = Vec::with_capacity(size as usize);
        self.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn skip(&mut self) -> io::Result<()> {
        // Empty directories and fully consumed aligned files need no scratch.
        if self.left == 0 && self.padding == 0 {
            return Ok(());
        }
        let mut buffer = [0; 8 * 1024];
        while self.read(&mut buffer)? > 0 {}
        if self.padding > 0 {
            let padding = &mut buffer[..self.padding as usize];
            fill(&mut self.source, padding)?;
            self.padding = 0;
        }
        Ok(())
    }

    /// `None` after the two blocks of zeros and nothing but zeros to the end.
    fn header(&mut self) -> io::Result<Option<[u8; BLOCK]>> {
        if self.ended {
            return Ok(None);
        }
        let mut block = [0; BLOCK];
        fill(&mut self.source, &mut block)?;
        if block.iter().any(|&b| b != 0) {
            check_sum(&block)?;
            return Ok(Some(block));
        }
        fill(&mut self.source, &mut block)?;
        let mut buffer = [0; 8 * 1024];
        let mut clean = block.iter().all(|&b| b == 0);
        while clean {
            match self.source.read(&mut buffer) {
                Ok(0) => {
                    self.ended = true;
                    return Ok(None);
                }
                Ok(n) => clean = buffer[..n].iter().all(|&b| b == 0),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Err(malformed("dados depois do fim"))
    }
}

impl<R: Read> Read for TarReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let room = self.left.min(out.len() as u64) as usize;
        if room == 0 {
            return Ok(0);
        }
        let n = self.source.read(&mut out[..room])?;
        if n == 0 {
            return Err(truncated());
        }
        self.left -= n as u64;
        Ok(n)
    }
}

fn fill(source: &mut impl Read, out: &mut [u8]) -> io::Result<()> {
    source.read_exact(out).map_err(|e| {
        if e.kind() == ErrorKind::UnexpectedEof {
            truncated()
        } else {
            e
        }
    })
}

/// The bytes before the first NUL.
fn cut(field: &[u8]) -> &[u8] {
    field.split(|&b| b == 0).next().unwrap_or_default()
}

fn text(bytes: &[u8]) -> io::Result<&str> {
    std::str::from_utf8(bytes).map_err(|_| malformed("nome não é UTF-8"))
}

fn check_sum(header: &[u8; BLOCK]) -> io::Result<()> {
    let sum: u64 = header
        .iter()
        .enumerate()
        .map(|(at, &b)| u64::from(if (148..156).contains(&at) { b' ' } else { b }))
        .sum();
    if number(&header[148..156])? != sum {
        return Err(malformed("soma do cabeçalho não confere"));
    }
    Ok(())
}

fn header_name(header: &[u8; BLOCK]) -> io::Result<String> {
    let name = text(cut(&header[..100]))?;
    // The old GNU format keeps other things where ustar has the prefix.
    let prefix = if &header[257..263] == b"ustar\0" {
        text(cut(&header[345..500]))?
    } else {
        ""
    };
    Ok(if prefix.is_empty() {
        name.to_owned()
    } else {
        let mut path = String::with_capacity(prefix.len() + 1 + name.len());
        path.push_str(prefix);
        path.push('/');
        path.push_str(name);
        path
    })
}

/// Octal text, or the binary form of GNU for what does not fit in it.
fn number(field: &[u8]) -> io::Result<u64> {
    let bad = || malformed("número inválido no cabeçalho");
    if field.first() == Some(&0x80) {
        let (high, low) = field[1..].split_at(field.len().saturating_sub(9));
        return match <[u8; 8]>::try_from(low) {
            Ok(low) if high.iter().all(|&b| b == 0) => Ok(u64::from_be_bytes(low)),
            _ => Err(bad()),
        };
    }
    let digits = std::str::from_utf8(cut(field))
        .map_err(|_| bad())?
        .trim_matches(' ');
    if digits.is_empty() {
        return Ok(0);
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    u64::from_str_radix(digits, 8).map_err(|_| bad())
}

/// The records of a pax header that change what is read.
#[derive(Default, PartialEq, Eq)]
struct Pax {
    path: Option<String>,
    size: Option<u64>,
}

impl Pax {
    /// Records of the form `<length> <key>=<value>\n`.
    fn parse(mut bytes: &[u8]) -> io::Result<Self> {
        let bad = || malformed("registro pax inválido");
        let mut out = Self::default();
        while !bytes.is_empty() {
            let space = bytes.iter().position(|&b| b == b' ').ok_or_else(bad)?;
            let length: usize = std::str::from_utf8(&bytes[..space])
                .ok()
                .filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse().ok())
                .filter(|&length| length > space + 1 && length <= bytes.len())
                .ok_or_else(bad)?;
            let record = bytes[space + 1..length]
                .strip_suffix(b"\n")
                .ok_or_else(bad)?;
            bytes = &bytes[length..];
            let equals = record.iter().position(|&b| b == b'=').ok_or_else(bad)?;
            let (key, value) = (&record[..equals], &record[equals + 1..]);
            match key {
                b"path" => {
                    if out.path.replace(text(value)?.to_owned()).is_some() {
                        return Err(bad());
                    }
                }
                b"size" => {
                    let size = std::str::from_utf8(value)
                        .ok()
                        .filter(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
                        .and_then(|digits| digits.parse().ok())
                        .ok_or_else(bad)?;
                    if out.size.replace(size).is_some() {
                        return Err(bad());
                    }
                }
                b"linkpath" => return Err(escapes("link em cabeçalho pax")),
                key if key.starts_with(b"GNU.sparse.") => return Err(refused("arquivo esparso")),
                // Times, owners and comments: nothing here is written.
                _ => {}
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn header(name: &str, kind: u8, size: &str) -> [u8; BLOCK] {
        let mut out = [0; BLOCK];
        out[..name.len()].copy_from_slice(name.as_bytes());
        out[100..107].copy_from_slice(b"0000644");
        out[124..124 + size.len()].copy_from_slice(size.as_bytes());
        out[156] = kind;
        out[257..265].copy_from_slice(b"ustar\x0000");
        seal(&mut out);
        out
    }

    fn seal(header: &mut [u8; BLOCK]) {
        header[148..156].fill(b' ');
        let sum: u32 = header.iter().map(|&b| u32::from(b)).sum();
        header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    }

    fn record(name: &str, kind: u8, data: &[u8]) -> Vec<u8> {
        let mut out = header(name, kind, &format!("{:011o}", data.len())).to_vec();
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(BLOCK), 0);
        out
    }

    /// A tar with these records: name, type and content.
    pub(crate) fn build(records: &[(&str, u8, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, kind, data) in records {
            out.extend(record(name, *kind, data));
        }
        out.resize(out.len() + 2 * BLOCK, 0);
        out
    }

    fn list(bytes: &[u8]) -> io::Result<Vec<(String, Vec<u8>)>> {
        let mut reader = TarReader::new(bytes, 100);
        let mut out = Vec::new();
        while let Some(entry) = reader.next_entry()? {
            let mut data = Vec::new();
            reader.read_to_end(&mut data)?;
            assert_eq!(data.len() as u64, entry.size);
            out.push((entry.path, data));
        }
        Ok(out)
    }

    fn kind(bytes: &[u8]) -> ErrorKind {
        list(bytes).unwrap_err().kind()
    }

    #[test]
    fn files_directories_and_unread_content() {
        let big = vec![5; 20_000];
        let tar = build(&[("d/", b'5', b""), ("d/a", b'0', &big), ("d/b", 0, b"xyz")]);
        let all = list(&tar).unwrap();
        assert_eq!(all[0], ("d".into(), Vec::new()));
        assert_eq!(all[1], ("d/a".into(), big));
        assert_eq!(all[2], ("d/b".into(), b"xyz".to_vec()));
        let mut reader = TarReader::new(&tar[..], 100);
        let mut paths = Vec::new();
        while let Some(entry) = reader.next_entry().unwrap() {
            paths.push((entry.path, entry.directory));
        }
        assert_eq!(
            paths,
            [
                ("d".into(), true),
                ("d/a".into(), false),
                ("d/b".into(), false)
            ]
        );
        assert!(reader.next_entry().unwrap().is_none());
    }

    #[test]
    fn long_names_come_from_the_prefix_gnu_and_pax() {
        let long = format!("dir/{}", "n".repeat(300));
        let gnu = [long.as_bytes(), b"\0"].concat();
        let tar = build(&[("././@LongLink", b'L', &gnu), ("cut", b'0', b"1")]);
        assert_eq!(list(&tar).unwrap()[0], (long.clone(), b"1".to_vec()));

        let record = format!(" path={long}\n");
        let pax = format!("{}{record}20 mtime=123.456789\n", record.len() + 3);
        let tar = build(&[("p", b'x', pax.as_bytes()), ("cut", b'0', b"2")]);
        assert_eq!(list(&tar).unwrap()[0], (long, b"2".to_vec()));

        let mut head = header("name", b'0', "0");
        head[345..351].copy_from_slice(b"prefix");
        seal(&mut head);
        let tar = [&head[..], &[0; 2 * BLOCK]].concat();
        assert_eq!(list(&tar).unwrap()[0].0, "prefix/name");
    }

    #[test]
    fn links_devices_and_sparse_files_are_refused() {
        for bad in [b'3', b'4', b'6', b'7', b'S', b'?'] {
            assert_eq!(kind(&build(&[("a", bad, b"")])), ErrorKind::Unsupported);
        }
        for link in [b'1', b'2', b'K'] {
            assert_eq!(kind(&build(&[("a", link, b"")])), ErrorKind::InvalidInput);
        }
        for (pax, expected) in [
            ("14 linkpath=a\n", ErrorKind::InvalidInput),
            ("22 GNU.sparse.major=1\n", ErrorKind::Unsupported),
        ] {
            let tar = build(&[("p", b'x', pax.as_bytes()), ("a", b'0', b"")]);
            assert_eq!(kind(&tar), expected, "{pax}");
        }
        let tar = build(&[("p", b'g', b"10 path=a\n"), ("b", b'0', b"")]);
        assert_eq!(kind(&tar), ErrorKind::Unsupported);
    }

    #[test]
    fn paths_that_leave_the_folder_are_refused_in_every_form() {
        for bad in ["/a", "../a", "a/../../b", "./a", "a//b", "a\\b"] {
            assert_eq!(kind(&build(&[(bad, b'0', b"")])), ErrorKind::InvalidInput);
            let gnu = build(&[("L", b'L', bad.as_bytes()), ("ok", b'0', b"")]);
            assert_eq!(kind(&gnu), ErrorKind::InvalidInput, "{bad}");
            let record = format!("{} path={bad}\n", bad.len() + 9);
            let record = record.replacen(
                &format!("{}", bad.len() + 9),
                &format!("{:02}", bad.len() + 9),
                1,
            );
            let pax = build(&[("p", b'x', record.as_bytes()), ("ok", b'0', b"")]);
            assert_eq!(kind(&pax), ErrorKind::InvalidInput, "{bad}");
        }
    }

    #[test]
    fn cuts_changes_and_ambiguity_are_refused() {
        let tar = build(&[("a", b'0', b"content"), ("b", b'0', b"more")]);
        for len in 0..tar.len() {
            assert_eq!(kind(&tar[..len]), ErrorKind::UnexpectedEof, "{len}");
        }
        for at in (0..BLOCK).step_by(7) {
            let mut bad = tar.clone();
            bad[at] ^= 1;
            assert!(list(&bad).is_err(), "{at}");
        }
        for tail in [&[1][..], &[0, 1], &[7; 600]] {
            assert_eq!(kind(&[&tar[..], tail].concat()), ErrorKind::InvalidData);
        }
        assert!(list(&[&tar[..], &[0; 9000]].concat()).is_ok());
        for records in [
            &[("L", b'L', &b"x"[..]), ("L", b'L', b"y"), ("a", b'0', b"")][..],
            &[
                ("L", b'L', b"x"),
                ("p", b'x', b"10 path=y\n"),
                ("a", b'0', b""),
            ],
            &[("p", b'x', b"10 path=y\n10 path=z\n"), ("a", b'0', b"")],
            &[("L", b'L', b"x")],
            &[("p", b'x', b"99 path=y\n"), ("a", b'0', b"")],
            &[("p", b'x', b"0 "), ("a", b'0', b"")],
            &[("d", b'5', b"content")],
        ] {
            assert_eq!(kind(&build(records)), ErrorKind::InvalidData);
        }
    }

    #[test]
    fn sizes_are_bounded_and_read_in_both_forms() {
        let many: Vec<_> = (0..101).map(|_| ("a", b'0', &b""[..])).collect();
        assert_eq!(kind(&build(&many)), ErrorKind::FileTooLarge);
        let huge = build(&[("L", b'L', &[b'a'; 2000]), ("a", b'0', b"")]);
        assert_eq!(kind(&huge), ErrorKind::InvalidData);
        // Claims eight exbibytes and has nothing.
        let claim = [&header("a", b'0', "777777777777")[..], &[0; 1024]].concat();
        assert_eq!(kind(&claim), ErrorKind::UnexpectedEof);

        let binary = |bytes: [u8; 12]| {
            let mut head = header("a", b'0', "");
            head[124..136].copy_from_slice(&bytes);
            seal(&mut head);
            [&head[..], b"abc", &[0; 509], &[0; 1024]].concat()
        };
        let mut size = [0; 12];
        (size[0], size[11]) = (0x80, 3);
        assert_eq!(list(&binary(size)).unwrap()[0].1, b"abc");
        size[1] = 1;
        assert_eq!(kind(&binary(size)), ErrorKind::InvalidData);
        for bad in ["12x", "9", "-1", "+1"] {
            assert!(list(&[&header("a", b'0', bad)[..], &[0; 2048]].concat()).is_err());
        }
    }
}
