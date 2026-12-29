//! Visão do processo Linux convidado. Nenhum caminho é aberto no host.
use super::{Pending, memory::AddressSpace, runtime, threads};
use std::io::Write;

#[derive(Clone, Copy)]
pub(super) enum Node {
    Stat,
    Maps,
    Status(u32),
    SmapsRollup,
    /// Sizes in pages, which the Dart VM reads for `ProcessInfo.currentRss`.
    Statm,
    /// The processor lists of sysfs. Bionic counts them for `sysconf`, hence
    /// for `Runtime.availableProcessors`, and answers one without the file.
    Cpus(&'static str),
    MemInfo,
    KernelConfig,
    /// /proc/self/task/<tid>/stat: ART's thread dump and ProcessCpuTracker
    /// read a thread's state and CPU ticks there.
    TaskStat(i32),
}

impl Node {
    pub(super) fn at(path: &[u8], files: &super::descriptors::Descriptors) -> Option<Self> {
        match path {
            b"/proc/meminfo"
                if !files.has_path(path)
                    && files.binder_domain().is_some_and(|d| d.is_system_server()) =>
            {
                Some(Self::MemInfo)
            }
            // Android 15 kernels must expose CONFIG_IKCONFIG_PROC, and
            // Debug.isVmapStack treats a missing file as fatal. Only
            // system_server reads it, as with /proc/meminfo.
            b"/proc/config.gz"
                if !files.has_path(path)
                    && files.binder_domain().is_some_and(|d| d.is_system_server()) =>
            {
                Some(Self::KernelConfig)
            }
            b"/proc/self/stat" => Some(Self::Stat),
            _ if path.starts_with(b"/proc/self/task/") => task_stat(&path[16..]),
            b"/proc/self/maps" => Some(Self::Maps),
            b"/proc/self/status" => Some(Self::Status(files.guest_uid())),
            b"/proc/self/smaps_rollup" => Some(Self::SmapsRollup),
            b"/proc/self/statm" => Some(Self::Statm),
            b"/sys/devices/system/cpu/online" => Some(Self::Cpus("online")),
            b"/sys/devices/system/cpu/possible" => Some(Self::Cpus("possible")),
            b"/sys/devices/system/cpu/present" => Some(Self::Cpus("present")),
            _ if path.starts_with(b"/proc/") && path.get(6).is_some_and(u8::is_ascii_digit) => {
                // ContentProviderHelper verifies its own process via numeric
                // PID. Never consult the host process list or alias a peer.
                let end = path[6..].iter().position(|&b| b == b'/')? + 6;
                let (pid, node) = (&path[6..end], &path[end + 1..]);
                if pid != crate::platforms::process::pid().to_string().as_bytes() {
                    return None;
                }
                match node {
                    b"stat" => Some(Self::Stat),
                    b"smaps_rollup" => Some(Self::SmapsRollup),
                    b"statm" => Some(Self::Statm),
                    b"status" => Some(Self::Status(files.guest_uid())),
                    _ if node.starts_with(b"task/") => task_stat(&node[5..]),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn path(self) -> std::borrow::Cow<'static, [u8]> {
        if let Self::TaskStat(tid) = self {
            return format!("/proc/self/task/{tid}/stat").into_bytes().into();
        }
        if let Self::Cpus(list) = self {
            return format!("/sys/devices/system/cpu/{list}")
                .into_bytes()
                .into();
        }
        std::borrow::Cow::Borrowed(match self {
            Self::MemInfo => b"/proc/meminfo",
            Self::KernelConfig => b"/proc/config.gz",
            Self::Stat => b"/proc/self/stat",
            Self::Maps => b"/proc/self/maps",
            Self::Status(_) => b"/proc/self/status",
            Self::SmapsRollup => b"/proc/self/smaps_rollup",
            Self::Statm => b"/proc/self/statm",
            Self::TaskStat(_) | Self::Cpus(_) => unreachable!("rendered above"),
        })
    }

    pub(super) fn metadata(self) -> [u8; 128] {
        let mut stat = [0u8; 128];
        let inode = match self {
            Self::Stat => 1u64,
            Self::Maps => 2,
            Self::Status(_) => 3,
            Self::SmapsRollup => 4,
            Self::MemInfo => 5,
            Self::KernelConfig => 6,
            Self::Statm => 7,
            Self::Cpus("online") => 8,
            Self::Cpus("possible") => 9,
            Self::Cpus(_) => 10,
            Self::TaskStat(tid) => 0x1_0000 + tid as u64,
        };
        stat[8..16].copy_from_slice(&inode.to_le_bytes());
        stat[16..20].copy_from_slice(&0o100444u32.to_le_bytes());
        stat[20..24].copy_from_slice(&1u32.to_le_bytes());
        stat[24..28].copy_from_slice(&super::GUEST_UID.to_le_bytes());
        stat[28..32].copy_from_slice(&super::GUEST_UID.to_le_bytes());
        stat[56..60].copy_from_slice(&1024u32.to_le_bytes());
        stat
    }

    pub(super) fn render(self, space: &mut AddressSpace) -> Result<Vec<u8>, Pending> {
        Ok(match self {
            Self::MemInfo => {
                // Process.getFreeMemory adds MemFree and Cached. Project the
                // resident file cache once, excluding speculative pages from
                // Darwin free_count. This is not a MemAvailable estimate.
                let m = crate::platforms::memory_pressure::HostMemory::current()
                    .map_err(|_| Pending("estatísticas de memória do Darwin indisponíveis"))?;
                format!(
                    "MemTotal: {} kB\nMemFree: {} kB\nCached: {} kB\nSwapFree: {} kB\n",
                    m.total / 1024,
                    m.free
                        .checked_sub(m.speculative)
                        .ok_or(Pending("contagem de páginas especulativas inconsistente"))?
                        / 1024,
                    m.file_backed / 1024,
                    m.swap_free / 1024
                )
                .into_bytes()
            }
            Self::KernelConfig => gzip_stored(KERNEL_CONFIG),
            Self::Stat => stat(space)?,
            Self::TaskStat(tid) => task(tid)?,
            Self::Maps => maps(space)?,
            Self::Cpus(_) => cpu_list(super::dispatch::cpus()?),
            Self::Statm => {
                // Size, resident and shared. The pages of code and data are not
                // told apart here, and Linux itself leaves lib and dt at zero.
                let (_, pages, _) = space.residency()?;
                let size = space.virtual_size() / super::memory::PAGE_SIZE;
                let resident = pages.internal + pages.external;
                format!("{size} {resident} {} 0 0 0 0\n", pages.external).into_bytes()
            }
            Self::Status(_) | Self::SmapsRollup => self.render_memory(space)?,
        })
    }

    fn render_memory(self, space: &mut AddressSpace) -> Result<Vec<u8>, Pending> {
        use super::memory::PAGE_SIZE;
        let (extent, pages, rss_peak) = space.residency()?;
        let kib = |count| count * (PAGE_SIZE / 1024);
        let anon = kib(pages.internal);
        let external = kib(pages.external);
        let rss = anon + external;
        let mut out = Vec::new();
        if let Self::Status(uid) = self {
            out.extend_from_slice(b"Name:\t");
            let name = runtime::process_name();
            for byte in name.into_iter().take_while(|&b| b != 0) {
                match byte {
                    b'\n' => out.extend_from_slice(b"\\n"),
                    b'\\' => out.extend_from_slice(b"\\\\"),
                    byte => out.push(byte),
                }
            }
            let pid = crate::platforms::process::pid();
            writeln!(out, "\nTgid:\t{pid}\nPid:\t{pid}").unwrap();
            // This worker has no change of real, effective, saved or FS uid.
            writeln!(out, "Uid:\t{uid}\t{uid}\t{uid}\t{uid}").unwrap();
            for (field, value) in [
                ("VmSize", space.virtual_size() / 1024),
                ("VmHWM", rss_peak / 1024),
                ("VmRSS", rss),
                ("RssAnon", anon),
                ("RssFile", external),
                ("RssShmem", 0),
            ] {
                writeln!(out, "{field}:\t{value:8} kB").unwrap();
            }
            writeln!(out, "Threads:\t{}", threads::attached_count()).unwrap();
        } else {
            writeln!(
                out,
                "{:08x}-{:08x} ---p 00000000 00:00 0          [rollup]",
                extent.start, extent.end
            )
            .unwrap();
            writeln!(out, "Rss:             {rss:8} kB").unwrap();
            // O perfil tem backing interno privado. O XNU não informa o
            // número de mapeamentos Linux das páginas externas.
            if pages.external == 0 {
                writeln!(out, "Pss:             {rss:8} kB").unwrap();
            }
            writeln!(
                out,
                "Private_Clean:   {:8} kB",
                kib(pages.internal - pages.internal_dirty)
            )
            .unwrap();
            writeln!(out, "Private_Dirty:   {:8} kB", kib(pages.internal_dirty)).unwrap();
        }
        Ok(out)
    }
}

// A visão tem a mesma representação decimal de /proc/pid/stat. Campos sem
// contraparte no modelo do convidado não são derivados do processo Darwin.
/// Configuration of the guest Linux ABI, not of the Darwin host. It declares
/// only what the subsystem implements: no option is claimed to satisfy a check.
/// CONFIG_VMAP_STACK is unset: the subsystem has no guest kernel-mode stacks,
/// so Debug.isVmapStack reports false and ActivityManager accounts them as such.
const KERNEL_CONFIG: &[u8] = b"#\n# Aether Linux guest ABI\n#\nCONFIG_64BIT=y\nCONFIG_ARM64=y\n\
CONFIG_ARM64_16K_PAGES=y\nCONFIG_IKCONFIG=y\nCONFIG_IKCONFIG_PROC=y\n\
# CONFIG_VMAP_STACK is not set\n";

/// gzip (RFC 1952) with a single stored deflate block (RFC 1951 BTYPE=00), which
/// zlib's gzread accepts without a compressor on the host.
fn gzip_stored(data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len()).expect("configuração do kernel cabe em um bloco");
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3, 1];
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&(!crc).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

/// The kernel's list format: every processor of the Mac is on for the guest.
fn cpu_list(count: usize) -> Vec<u8> {
    match count {
        0 | 1 => b"0\n".to_vec(),
        count => format!("0-{}\n", count - 1).into_bytes(),
    }
}

fn stat(space: &AddressSpace) -> Result<Vec<u8>, Pending> {
    let sp = space
        .initial_sp()
        .ok_or(Pending("procfs: pilha inicial não publicada"))?;
    let mut fields = [0u64; 49]; // campos 4 a 52 (PID, comm e estado vêm antes).
    fields[20 - 4] = threads::attached_count() as u64;
    fields[23 - 4] = space.virtual_size() as u64;
    fields[25 - 4] = u64::MAX; // o perfil não impõe RLIMIT_RSS.
    fields[28 - 4] = sp as u64;
    let pid = crate::platforms::process::pid();
    Ok(stat_line(pid, b'R', &fields))
}

/// `<tid>/stat` of a live guest thread, without a host path.
fn task_stat(rest: &[u8]) -> Option<Node> {
    let digits = rest.strip_suffix(b"/stat")?;
    if digits.is_empty() || digits.len() > 9 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let tid: i32 = std::str::from_utf8(digits).ok()?.parse().ok()?;
    threads::cpu_ticks(tid).map(|_| Node::TaskStat(tid))
}

/// Fields 14 and 15 carry the thread's own user and system ticks. The comm
/// is the process name: the guest keeps each thread's name only for itself.
fn task(tid: i32) -> Result<Vec<u8>, Pending> {
    // The thread may have exited since open: Linux then fails the read.
    let (user, system, state) =
        threads::cpu_ticks(tid).ok_or(Pending("procfs: thread encerrada"))?;
    let mut fields = [0u64; 49];
    fields[14 - 4] = user;
    fields[15 - 4] = system;
    fields[20 - 4] = threads::attached_count() as u64;
    Ok(stat_line(tid, state, &fields))
}

fn stat_line(id: i32, state: u8, fields: &[u64; 49]) -> Vec<u8> {
    // Signed ID, 16-byte comm, punctuation and state, 49 space-separated
    // fields (at most four nonzero today), newline. A hint, not a limit.
    let mut line = Vec::with_capacity(11 + 16 + 5 + 49 * 2 + 4 * 19 + 1);
    write!(line, "{id} (").unwrap();
    line.extend(
        runtime::process_name()
            .into_iter()
            .take_while(|&byte| byte != 0),
    );
    line.extend_from_slice(b") ");
    line.push(state);
    for value in fields {
        write!(line, " {value}").unwrap();
    }
    line.push(b'\n');
    line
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_stat_names_only_a_live_numeric_thread() {
        for rest in [
            &b"stat"[..],
            b"/stat",
            b"x1/stat",
            b"1/status",
            b"1234567890/stat",
            b"1",
        ] {
            assert!(task_stat(rest).is_none());
        }
        // No guest thread is attached in a unit test: the node does not exist.
        assert!(task_stat(b"1/stat").is_none());
    }

    #[test]
    fn processor_lists_follow_the_kernel_format() {
        assert_eq!(cpu_list(1), b"0\n");
        assert_eq!(cpu_list(8), b"0-7\n");
        let files = super::super::descriptors::Descriptors::new();
        for list in ["online", "possible", "present"] {
            let path = format!("/sys/devices/system/cpu/{list}");
            let node = Node::at(path.as_bytes(), &files).unwrap();
            assert_eq!(&node.path()[..], path.as_bytes());
        }
        assert!(Node::at(b"/sys/devices/system/cpu/offline", &files).is_none());
    }

    #[test]
    fn numeric_identity_is_limited_to_the_current_process() {
        let files = super::super::descriptors::Descriptors::new();
        let pid = crate::platforms::process::pid();
        let node = |path: &str| Node::at(path.as_bytes(), &files);
        assert!(matches!(
            node("/proc/self/smaps_rollup"),
            Some(Node::SmapsRollup)
        ));
        for path in ["self".to_owned(), pid.to_string()] {
            let statm = node(&format!("/proc/{path}/statm")).unwrap();
            assert_eq!(&statm.path()[..], b"/proc/self/statm");
        }
        assert!(node("/proc/1/statm").is_none());
        assert!(matches!(
            node(&format!("/proc/{pid}/stat")),
            Some(Node::Stat)
        ));
        assert!(
            matches!(node(&format!("/proc/{pid}/status")), Some(Node::Status(uid)) if uid == files.guest_uid())
        );
        for path in [
            format!("/proc/{}/stat", pid + 1),
            format!("/proc/0{pid}/status"),
            format!("/proc/{pid}/maps"),
            format!("/proc/{pid}/status/extra"),
            format!("/proc/{pid}/fd/0"),
        ] {
            assert!(node(&path).is_none());
        }
        // Outside system_server the kernel configuration stays hidden.
        assert!(node("/proc/config.gz").is_none());
    }

    #[test]
    fn kernel_config_is_a_valid_gzip_stream() {
        let gz = gzip_stored(KERNEL_CONFIG);
        assert_eq!(&gz[..3], &[0x1f, 0x8b, 8]);
        assert_eq!(gz[10], 1, "BFINAL with stored block");
        let len = usize::from(u16::from_le_bytes([gz[11], gz[12]]));
        assert_eq!(u16::from_le_bytes([gz[13], gz[14]]), !(len as u16));
        assert_eq!(&gz[15..15 + len], KERNEL_CONFIG);
        let tail = &gz[15 + len..];
        // CRC-32 of "123456789" is cbf43926; check the same routine.
        assert_eq!(
            &gzip_stored(b"123456789")[24..28],
            &0xcbf4_3926u32.to_le_bytes()
        );
        assert_eq!(
            u32::from_le_bytes(tail[4..8].try_into().unwrap()) as usize,
            len
        );
        let text = std::str::from_utf8(KERNEL_CONFIG).unwrap();
        assert!(text.contains("# CONFIG_VMAP_STACK is not set"));
        assert!(!text.contains("CONFIG_VMAP_STACK=y"));
    }
}
