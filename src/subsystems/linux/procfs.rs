//! Visão do processo Linux convidado. Nenhum caminho é aberto no host.
use super::{Pending, memory::AddressSpace, runtime, threads};
use std::{io::Write, ops::Range};

#[derive(Clone, Copy)]
pub(super) enum Node {
    Stat,
    Maps,
}

impl Node {
    pub(super) fn at(path: &[u8]) -> Option<Self> {
        match path {
            b"/proc/self/stat" => Some(Self::Stat),
            b"/proc/self/maps" => Some(Self::Maps),
            _ => None,
        }
    }

    pub(super) fn path(self) -> &'static [u8] {
        match self {
            Self::Stat => b"/proc/self/stat",
            Self::Maps => b"/proc/self/maps",
        }
    }

    pub(super) fn metadata(self) -> [u8; 128] {
        let mut stat = [0u8; 128];
        let inode = match self {
            Self::Stat => 1u64,
            Self::Maps => 2,
        };
        stat[8..16].copy_from_slice(&inode.to_le_bytes());
        stat[16..20].copy_from_slice(&0o100444u32.to_le_bytes());
        stat[20..24].copy_from_slice(&1u32.to_le_bytes());
        stat[24..28].copy_from_slice(&super::GUEST_UID.to_le_bytes());
        stat[28..32].copy_from_slice(&super::GUEST_UID.to_le_bytes());
        stat[56..60].copy_from_slice(&1024u32.to_le_bytes());
        stat
    }

    pub(super) fn render(self, space: &AddressSpace) -> Result<Vec<u8>, Pending> {
        Ok(match self {
            Self::Stat => stat(space)?,
            Self::Maps => maps(space)?,
        })
    }
}

// A visão tem a mesma representação decimal de /proc/pid/stat. Campos sem
// contraparte no modelo do convidado não são derivados do processo Darwin.
fn stat(space: &AddressSpace) -> Result<Vec<u8>, Pending> {
    let sp = space
        .initial_sp()
        .ok_or(Pending("procfs: pilha inicial não publicada"))?;
    let mut fields = [0u64; 49]; // campos 4 a 52 (PID, comm e estado vêm antes).
    fields[20 - 4] = threads::attached_count() as u64;
    fields[23 - 4] = space.virtual_size() as u64;
    fields[25 - 4] = u64::MAX; // o perfil não impõe RLIMIT_RSS.
    fields[28 - 4] = sp as u64;
    let pid = crate::platform::process::pid();
    let name = runtime::process_name();
    let mut line = format!("{pid} (").into_bytes();
    line.extend(name.into_iter().take_while(|&byte| byte != 0));
    line.extend_from_slice(b") R");
    for value in fields {
        write!(line, " {value}").unwrap();
    }
    line.push(b'\n');
    Ok(line)
}

#[derive(Clone)]
pub(super) struct Map {
    pub range: Range<usize>,
    pub protection: String,
    pub name: Vec<u8>,
    pub offset: u64,
    dev: u64,
    inode: u64,
    shared: bool,
}

impl Map {
    pub(super) fn new(name: &[u8], offset: u64, dev: u64, inode: u64, shared: bool) -> Self {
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

fn maps(space: &AddressSpace) -> Result<Vec<u8>, Pending> {
    let mut output = Vec::new();
    for row in space.views()? {
        let major = (row.dev >> 8) & 0xfff;
        let minor = (row.dev & 0xff) | ((row.dev >> 12) & 0xfffff00);
        let kind = if row.shared { 's' } else { 'p' };
        write!(
            output,
            "{:08x}-{:08x} {}{} {:08x} {:02x}:{:02x} {}",
            row.range.start,
            row.range.end,
            row.protection,
            kind,
            row.offset,
            major,
            minor,
            row.inode
        )
        .unwrap();
        if !row.name.is_empty() {
            output.push(b' ');
            for c in row.name {
                if c == b'\n' {
                    output.extend_from_slice(b"\\012");
                } else {
                    output.push(c);
                }
            }
        }
        output.push(b'\n');
    }
    Ok(output)
}
