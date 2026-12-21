//! Read-only accounting for the current CLI and its descendants. PID
//! observations never confer authority to signal or control another process.
use super::{rusage_for, usage_for};
use std::{collections::BTreeMap, io, mem::MaybeUninit};

#[derive(Debug, Clone, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub footprint: u64,
    pub resident: u64,
    pub threads: u32,
    pub(crate) start: u64,
}

impl Process {
    pub fn same_instance(&self, other: &Self) -> bool {
        (self.pid, self.start) == (other.pid, other.start)
    }
}

const PPID_ONLY: u32 = 6; // <sys/proc_info.h> PROC_PPID_ONLY

fn children(pid: u32, buffer: &mut Vec<i32>) -> io::Result<&[i32]> {
    loop {
        let capacity = i32::try_from(size_of_val(buffer.as_slice()))
            .map_err(|_| io::ErrorKind::InvalidData)?;
        // SAFETY: proc_listpids writes at most capacity bytes to this live
        // pid_t array. The return value is bytes, not the number of PIDs.
        let bytes =
            unsafe { libc::proc_listpids(PPID_ONLY, pid, buffer.as_mut_ptr().cast(), capacity) };
        if bytes < 0 {
            return Err(io::Error::last_os_error());
        }
        if bytes > capacity || bytes % 4 != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if bytes < capacity {
            return Ok(&buffer[..bytes as usize / 4]);
        }
        buffer.resize(buffer.len() * 2, 0);
    }
}

fn process(pid: i32, parent: Option<u32>) -> io::Result<Process> {
    let mut bsd = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    let usage = usage_for(pid)?;
    // SAFETY: the kernel writes a complete proc_bsdinfo or we discard it.
    if unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            bsd.as_mut_ptr().cast(),
            size,
        )
    } != size
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the exact size above initialized this integer-only structure.
    let info = unsafe { bsd.assume_init() };
    let start = usage.usage.ri_proc_start_abstime;
    if info.pbi_pid != pid as u32
        || parent.is_some_and(|ppid| ppid != info.pbi_ppid)
        || start == 0
        || rusage_for(pid)?.ri_proc_start_abstime != start
    {
        return Err(io::ErrorKind::NotFound.into());
    }
    let name = info
        .pbi_name
        .iter()
        .take_while(|&&v| v != 0)
        .map(|&v| {
            let c = v as u8;
            if c.is_ascii_graphic() { c as char } else { '_' }
        })
        .collect();
    Ok(Process {
        pid: info.pbi_pid,
        name,
        start,
        footprint: usage.usage.ri_phys_footprint,
        resident: usage.usage.ri_resident_size,
        threads: usage
            .task
            .ok_or(io::ErrorKind::NotFound)?
            .pti_threadnum
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData)?,
    })
}

pub(crate) fn snapshot() -> io::Result<Vec<Process>> {
    let mut tree = vec![process(std::process::id() as i32, None)?];
    let mut buffer = vec![0; 32];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i].pid;
        for &pid in children(parent, &mut buffer)? {
            if pid <= 0 || tree.iter().any(|p| p.pid == pid as u32) {
                continue;
            }
            match process(pid, Some(parent)) {
                Ok(p) if p.threads > 0 => tree.push(p),
                Ok(_) => {}
                Err(e)
                    if e.raw_os_error() == Some(libc::ESRCH)
                        || e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        i += 1;
    }
    Ok(tree)
}

// Darwin <sys/proc_info.h> proc_regioninfo. Read the counters and object ID,
// never the contents of a mapping. No address or object ID leaves this module.
#[repr(C)]
struct Region {
    protection: [u32; 4],
    offset: u64,
    behavior: [u32; 3],
    resident: u32,
    counters: [u32; 7],
    shared: u32,
    object: u32,
    depth: u32,
    address: u64,
    size: u64,
}
const _: () = assert!(size_of::<Region>() == 96);

/// Estimate from matching VM object views and their two largest distinct
/// mappers. The reported resident page counts do not identify which pages
/// overlap. Aliases and disjoint views of one object never add a second charge.
pub(crate) fn shared_bytes(tree: &[Process]) -> io::Result<u64> {
    // Close has a live watchdog in both supervisors. A failed or slow VM
    // walk must never hold up normal retirement or report a partial total.
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut objects = BTreeMap::<(u32, u64, u64), (u32, u32)>::new();
    for p in tree {
        let mut cursor = 0u64;
        let mut mapped = BTreeMap::<(u32, u64, u64), u32>::new();
        loop {
            if std::time::Instant::now() >= limit {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut region = MaybeUninit::<Region>::zeroed();
            let size = size_of::<Region>() as i32;
            // SAFETY: PROC_PIDREGIONINFO takes a VM cursor and a writable
            // 96-byte output buffer. Only complete records are consumed.
            let n = unsafe {
                libc::proc_pidinfo(p.pid as i32, 7, cursor, region.as_mut_ptr().cast(), size)
            };
            if n != size {
                let e = io::Error::last_os_error();
                if cursor != 0 && n == 0 && e.raw_os_error() == Some(libc::EINVAL) {
                    break;
                }
                return Err(e);
            }
            // SAFETY: exact ABI length checked above, all fields are integers.
            let r = unsafe { region.assume_init() };
            cursor = r
                .address
                .checked_add(r.size)
                .filter(|&end| end > cursor)
                .ok_or(io::ErrorKind::InvalidData)?;
            if r.object != 0 && r.shared > 0 {
                let pages = mapped.entry((r.object, r.offset, r.size)).or_default();
                *pages = (*pages).max(r.shared.min(r.resident));
            }
        }
        if rusage_for(p.pid as i32)?.ri_proc_start_abstime != p.start {
            return Err(io::ErrorKind::NotFound.into());
        }
        for (view, pages) in mapped {
            let (first, second) = objects.entry(view).or_default();
            *second = (*second).max(pages.min(*first));
            *first = (*first).max(pages);
        }
    }
    Ok(shared_pages(objects) * crate::platforms::memory::page_size() as u64)
}

// Require identical object offsets and sizes in distinct processes, then
// take a single maximum per object even if two views overlap.
fn shared_pages(objects: BTreeMap<(u32, u64, u64), (u32, u32)>) -> u64 {
    let mut unique = BTreeMap::<u32, u32>::new();
    for ((object, _, _), (_, common)) in objects {
        let pages = unique.entry(object).or_default();
        *pages = (*pages).max(common);
    }
    unique.values().copied().map(u64::from).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_views_and_single_process_mappings_never_inflate_shared_pages() {
        assert_eq!(
            shared_pages(BTreeMap::from([
                ((1, 0, 65536), (4, 3)),
                ((1, 16384, 32768), (2, 2)),
                ((2, 0, 16384), (1, 0)),
                ((2, 16384, 16384), (1, 0)),
                ((3, 0, 16384), (1, 1))
            ])),
            4
        );
    }

    #[test]
    fn live_tree_contains_its_child_and_rejects_a_reused_pid() -> io::Result<()> {
        use std::process::{Command, Stdio};
        let mut child = Command::new("/bin/cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let pid = child.id();
        let result = (|| {
            let tree = snapshot()?;
            let mut member = tree
                .iter()
                .find(|p| p.pid == pid)
                .ok_or(io::ErrorKind::NotFound)?
                .clone();
            assert!(member.threads > 0 && member.start > 0);
            let observed_child = super::super::child_usage(&mut child)?;
            assert_eq!(member.start, observed_child.usage.ri_proc_start_abstime);
            assert_eq!(tree[0].pid, std::process::id());
            assert!(tree[0].footprint > 0);
            // Other parallel tests own transient children. Only the current
            // process and our piped child are held for the entire VM walk.
            let shared = shared_bytes(&[tree[0].clone(), member.clone()])?;
            println!("shared={shared}");
            member.start += 1;
            assert!(shared_bytes(&[member]).is_err());
            Ok(())
        })();
        drop(child.stdin.take());
        assert!(child.wait()?.success());
        result
    }
}
