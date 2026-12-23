//! Memory state of the host, as the Darwin kernel reports it.
use super::fd_events;
use std::{
    ffi::{CStr, c_void},
    io, mem,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
};

// dispatch/source.h
const DISPATCH_MEMORYPRESSURE_NORMAL: usize = 0x01;
const DISPATCH_MEMORYPRESSURE_WARN: usize = 0x02;
const DISPATCH_MEMORYPRESSURE_CRITICAL: usize = 0x04;

type Handler = extern "C" fn(*mut c_void);

unsafe extern "C" {
    static _dispatch_source_type_memorypressure: c_void;
    fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut c_void;
    fn dispatch_source_create(
        kind: *const c_void,
        handle: usize,
        mask: usize,
        queue: *mut c_void,
    ) -> *mut c_void;
    fn dispatch_set_context(object: *mut c_void, context: *mut c_void);
    fn dispatch_set_finalizer_f(object: *mut c_void, finalizer: Handler);
    fn dispatch_source_set_event_handler_f(source: *mut c_void, handler: Handler);
    fn dispatch_resume(object: *mut c_void);
    fn dispatch_source_cancel(source: *mut c_void);
    fn dispatch_release(object: *mut c_void);
    fn mach_port_deallocate(
        task: libc::mach_port_t,
        name: libc::mach_port_t,
    ) -> libc::kern_return_t;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PressureLevel {
    Normal,
    Warning,
    Critical,
}

impl PressureLevel {
    /// The level now, from `kern.memorystatus_vm_pressure_level`. It uses the
    /// values of the dispatch source.
    pub(crate) fn current() -> io::Result<Self> {
        let level: u32 = sysctl(c"kern.memorystatus_vm_pressure_level")?;
        match level as usize {
            DISPATCH_MEMORYPRESSURE_NORMAL => Ok(Self::Normal),
            DISPATCH_MEMORYPRESSURE_WARN => Ok(Self::Warning),
            DISPATCH_MEMORYPRESSURE_CRITICAL => Ok(Self::Critical),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }
}

/// Sizes in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HostMemory {
    pub(crate) total: u64,
    pub(crate) free: u64,
    /// Already included in free_count (mach/vm_statistics.h).
    pub(crate) speculative: u64,
    /// Resident pages backed by a file.
    pub(crate) file_backed: u64,
    /// Darwin grows its swap on demand, so this is the free part of the swap
    /// files that exist now.
    pub(crate) swap_free: u64,
    pub(crate) swap_used: u64,
    pub(crate) compressor: u64,
    pub(crate) uncompressed_in_compressor: u64,
    // Cumulative page counts since host boot.
    pub(crate) compressions: u64,
    pub(crate) decompressions: u64,
    pub(crate) swapins: u64,
    pub(crate) swapouts: u64,
}

impl HostMemory {
    #[allow(deprecated)] // libc points to mach2, which the project does not use.
    pub(crate) fn current() -> io::Result<Self> {
        let mut statistics = mem::MaybeUninit::<libc::vm_statistics64>::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        // SAFETY: mach_host_self returns a send right to the host port.
        let host = unsafe { libc::mach_host_self() };
        if host == 0 {
            return Err(io::Error::other("porta do host indisponível"));
        }
        // SAFETY: the buffer holds the number of words given in count.
        let status = unsafe {
            libc::host_statistics64(
                host,
                libc::HOST_VM_INFO64,
                statistics.as_mut_ptr().cast(),
                &mut count,
            )
        };
        // SAFETY: release exactly the send right acquired above, on success or failure.
        let released = unsafe { mach_port_deallocate(libc::mach_task_self(), host) };
        if status != libc::KERN_SUCCESS || released != libc::KERN_SUCCESS {
            return Err(io::Error::other("host_statistics64 ou liberação recusada"));
        }
        // SAFETY: the call succeeded and the buffer started zeroed. The
        // returned word count is checked before any field is interpreted.
        let statistics = unsafe { statistics.assume_init() };
        // SAFETY: the query has no memory operands.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        Self::from_statistics(
            &statistics,
            count,
            page,
            sysctl(c"hw.memsize")?,
            sysctl(c"vm.swapusage")?,
        )
    }

    fn from_statistics(
        statistics: &libc::vm_statistics64,
        count: libc::mach_msg_type_number_t,
        page: libc::c_long,
        total: u64,
        swap: libc::xsw_usage,
    ) -> io::Result<Self> {
        // mach/host_info.h: REV1 includes external_page_count and the
        // compressor counters, up to (but excluding) swapped_count.
        const REV1: usize =
            mem::offset_of!(libc::vm_statistics64, swapped_count) / size_of::<libc::integer_t>();
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let page = u64::try_from(page)
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(invalid)?;
        if (count as usize) < REV1 || count > libc::HOST_VM_INFO64_COUNT {
            return Err(invalid());
        }
        let bytes = |pages: u64| pages.checked_mul(page).ok_or_else(invalid);
        let free = bytes(statistics.free_count.into())?;
        let speculative = bytes(statistics.speculative_count.into())?;
        if total == 0
            || free > total
            || speculative > free
            || swap.xsu_used > swap.xsu_total
            || swap.xsu_avail > swap.xsu_total
        {
            return Err(invalid());
        }
        Ok(Self {
            total,
            free,
            speculative,
            file_backed: bytes(statistics.external_page_count.into())?,
            swap_free: swap.xsu_avail,
            swap_used: swap.xsu_used,
            compressor: bytes(statistics.compressor_page_count.into())?,
            uncompressed_in_compressor: bytes(statistics.total_uncompressed_pages_in_compressor)?,
            compressions: statistics.compressions,
            decompressions: statistics.decompressions,
            swapins: statistics.swapins,
            swapouts: statistics.swapouts,
        })
    }
}

/// The memory of this Mac, in megabytes.
#[cfg(feature = "keystore")]
pub(crate) fn physical_memory() -> io::Result<u32> {
    let bytes: u64 = sysctl(c"hw.memsize")?;
    u32::try_from(bytes >> 20).map_err(|_| io::ErrorKind::InvalidData.into())
}

/// `T` is a plain C value for which any bit pattern is valid.
fn sysctl<T: Copy>(name: &CStr) -> io::Result<T> {
    let mut value = mem::MaybeUninit::<T>::zeroed();
    let mut size = size_of::<T>();
    // SAFETY: the output holds the size given, and nothing is written back.
    if unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if size != size_of::<T>() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: sysctl filled the value, whose type accepts any bits.
    Ok(unsafe { value.assume_init() })
}

/// Wakes its owner when the host moves to another pressure level.
pub(crate) struct PressureMonitor {
    source: *mut c_void,
    changed: OwnedFd,
}

extern "C" fn pressure_changed(context: *mut c_void) {
    // SAFETY: the context is the OwnedFd given to the source, which outlives
    // every handler.
    let writer = unsafe { &*context.cast::<OwnedFd>() };
    // A full pipe already holds a wake up.
    let _ = fd_events::write_marker(writer.as_fd());
}

extern "C" fn release_writer(context: *mut c_void) {
    // SAFETY: dispatch runs the finalizer once, after the last handler.
    drop(unsafe { Box::from_raw(context.cast::<OwnedFd>()) });
}

impl PressureMonitor {
    pub(crate) fn new() -> io::Result<Self> {
        let [changed, writer] = fd_events::pipe(true)?;
        // SAFETY: the type and the queue are global objects of libdispatch.
        let source = unsafe {
            dispatch_source_create(
                &raw const _dispatch_source_type_memorypressure,
                0,
                DISPATCH_MEMORYPRESSURE_NORMAL
                    | DISPATCH_MEMORYPRESSURE_WARN
                    | DISPATCH_MEMORYPRESSURE_CRITICAL,
                dispatch_get_global_queue(0, 0),
            )
        };
        if source.is_null() {
            return Err(io::Error::other("fonte de pressão de memória indisponível"));
        }
        // SAFETY: the new source is suspended until resumed. It owns the
        // writer from here on and gives it to the finalizer.
        unsafe {
            dispatch_set_context(source, Box::into_raw(Box::new(writer)).cast());
            dispatch_set_finalizer_f(source, release_writer);
            dispatch_source_set_event_handler_f(source, pressure_changed);
            dispatch_resume(source);
        }
        Ok(Self { source, changed })
    }

    /// Forget the wake ups received so far.
    pub(crate) fn drain(&self) {
        while fd_events::read_marker(self.changed.as_fd()).is_ok() {}
    }
}

impl AsFd for PressureMonitor {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.changed.as_fd()
    }
}

impl Drop for PressureMonitor {
    fn drop(&mut self) {
        // SAFETY: new created the source and this is its only reference.
        unsafe {
            dispatch_source_cancel(self.source);
            dispatch_release(self.source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_reports_its_memory() {
        let memory = HostMemory::current().unwrap();
        assert!(memory.total >= 1 << 30);
        assert!(memory.free < memory.total && memory.file_backed < memory.total);
        PressureLevel::current().unwrap();
    }

    #[test]
    #[allow(deprecated)]
    fn host_statistics_revision_and_units() {
        const PAGE: u64 = 16_384;
        const REV1: libc::mach_msg_type_number_t =
            (mem::offset_of!(libc::vm_statistics64, swapped_count) / size_of::<libc::integer_t>())
                as _;
        // SAFETY: the statistics structure consists of numeric C fields.
        let mut statistics: libc::vm_statistics64 = unsafe { mem::zeroed() };
        // SAFETY: xsw_usage consists of numeric C fields.
        let mut swap: libc::xsw_usage = unsafe { mem::zeroed() };
        statistics.free_count = 20;
        statistics.speculative_count = 3;
        statistics.external_page_count = 9;
        statistics.compressor_page_count = 5;
        statistics.total_uncompressed_pages_in_compressor = 13;
        statistics.compressions = 101;
        statistics.decompressions = 40;
        statistics.swapins = 0;
        statistics.swapouts = 7;
        swap.xsu_total = 1024;
        swap.xsu_avail = 900;
        swap.xsu_used = 124;
        let parse = |stats: &libc::vm_statistics64, count, page| {
            HostMemory::from_statistics(stats, count, page, 100 * PAGE, swap)
        };
        let memory = parse(&statistics, REV1, PAGE as _).unwrap();
        assert_eq!(memory.free - memory.speculative, 17 * PAGE);
        assert_eq!(memory.compressor, 5 * PAGE);
        assert_eq!(memory.uncompressed_in_compressor, 13 * PAGE);
        assert_eq!((memory.swap_free, memory.swap_used), (900, 124));
        assert_eq!(
            (
                memory.compressions,
                memory.decompressions,
                memory.swapins,
                memory.swapouts
            ),
            (101, 40, 0, 7)
        );
        for count in [REV1 - 1, libc::HOST_VM_INFO64_COUNT + 1] {
            assert!(parse(&statistics, count, PAGE as _).is_err());
        }
        for page in [0, -1] {
            assert!(parse(&statistics, REV1, page).is_err());
        }
        statistics.total_uncompressed_pages_in_compressor = u64::MAX;
        assert!(parse(&statistics, REV1, PAGE as _).is_err());
        statistics.total_uncompressed_pages_in_compressor = 1;
        statistics.speculative_count = 21;
        assert!(parse(&statistics, REV1, PAGE as _).is_err());
    }

    #[test]
    fn monitor_releases_its_pipe() {
        for _ in 0..8 {
            let monitor = PressureMonitor::new().unwrap();
            monitor.drain();
        }
        let monitor = PressureMonitor::new().unwrap();
        let (reader, writer) = {
            let pair = fd_events::pipe(true).map_err(io::Error::from);
            let [reader, writer] = pair.unwrap();
            (reader, Box::into_raw(Box::new(writer)))
        };
        // The handler and the finalizer, called the way dispatch does.
        pressure_changed(writer.cast());
        fd_events::read_marker(reader.as_fd()).unwrap();
        assert_eq!(
            fd_events::read_marker(reader.as_fd()).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        release_writer(writer.cast());
        // A concurrent fork can hold a CLOEXEC writer until exec (AET-149).
        // Wait for disconnection, then require actual EOF, never a timeout.
        let interest = fd_events::Interest {
            fd: reader.as_fd(),
            read: true,
            write: false,
        };
        let ready = fd_events::poll(&[interest], Some(std::time::Duration::from_secs(2))).unwrap();
        assert!(ready[0].hangup);
        assert_eq!(
            fd_events::read_marker(reader.as_fd()).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        drop(monitor);
    }
}
