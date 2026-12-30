use super::clock::{clock_gettime, gettimeofday, nanosleep};
use super::descriptors::Change;
use super::file_syscalls::{
    available, faccessat, fstat, fstatat, fstatfs, openat, read, readlinkat,
    readonly_system_directory, statfs,
};
use super::{
    AddressSpace, FILES, GETPID, GETTID, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL, Pending,
    SET_TID_ADDRESS, SPACE, runtime, signals, sockets, streams, threads,
};
use crate::platforms::{memory::copy, process};
use crate::subsystems::guest_abi::iovec;
use crate::subsystems::linux::errno::EFAULT;

fn getrandom(args: [u64; 6]) -> Result<i64, Pending> {
    const MAX_ENTROPY_REQUEST: u64 = 4096;
    let [at, len, flags, ..] = args;
    if flags & !7 != 0 || flags & 6 == 6 {
        return Ok(-22);
    }
    // GRND_INSECURE permits pre-initialization output. The Darwin source is
    // already initialized when the guest runs, so the same source suffices.
    if flags & 2 != 0 || len > MAX_ENTROPY_REQUEST {
        return Err(Pending("getrandom fora do perfil"));
    }
    if len == 0 {
        return Ok(0);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let at = at as usize;
    let len = len as usize;
    if !space.accessible(at, len, true)? {
        return Ok(-EFAULT);
    }
    let mut bytes = vec![0u8; len];
    process::entropy(&mut bytes).map_err(|_| Pending("entropia do host indisponível"))?;
    // SAFETY: faixa RW do convidado, mantida pelo lock durante a cópia.
    if !unsafe { copy::write(at, &bytes) } {
        return Ok(-EFAULT);
    }
    Ok(len as i64)
}

// sched_getparam: SCHED_OTHER has priority 0. Real-time classes are never
// granted to guest threads, so a host real-time class has no guest contract.
fn parameters(args: [u64; 6]) -> Result<i64, Pending> {
    let class = threads::policy(args[0] as i32)?;
    if class < 0 {
        return Ok(class);
    }
    if class != 0 {
        return Err(Pending(
            "sched_getparam em classe de tempo real sem contrato",
        ));
    }
    let address = args[1] as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, 4, true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: four RW guest bytes, kept mapped by the lock during the copy.
    Ok(if unsafe { copy::write(address, &0i32.to_ne_bytes()) } {
        0
    } else {
        -EFAULT
    })
}

// process_vm_readv on this process only: libunwindstack reads its own stacks
// this way so that a bad address fails instead of faulting (ART's SIGQUIT
// dump, debuggerd). Another process is not visible here, as in procfs. As on
// Linux, the copy stops at the first remote page that cannot be read and
// returns the bytes already copied; -EFAULT only when nothing was copied.
fn process_vm_readv(args: [u64; 6]) -> Result<i64, Pending> {
    const IOV_MAX: u64 = iovec::MAX_IOVECS as u64;
    const EINVAL: i64 = 22;
    const ESRCH: i64 = 3;
    let [pid, local, local_count, remote, remote_count, flags] = args;
    if flags != 0 || local_count > IOV_MAX || remote_count > IOV_MAX {
        return Ok(-EINVAL);
    }
    if pid as i32 != process::pid() {
        return Ok(-ESRCH);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    // Snapshot both tables before writing anything. A destination may
    // overlap the remote table, but must never change a later address.
    let vectors = |at: u64, count: u64| -> Result<Option<Vec<u8>>, Pending> {
        let bytes = count as usize * iovec::IOVEC_SIZE;
        if !space.accessible(at as usize, bytes, false)? {
            return Ok(None);
        }
        let mut raw = vec![0u8; bytes];
        if bytes != 0 && !copy::read(at as usize, &mut raw) {
            return Ok(None);
        }
        Ok(Some(raw))
    };
    let (Some(local), Some(remote)) =
        (vectors(local, local_count)?, vectors(remote, remote_count)?)
    else {
        return Ok(-EFAULT);
    };
    let page = super::memory::PAGE_SIZE;
    let mut copied = 0usize;
    let mut l = iovec::entries(&local).filter(|&(_, n)| n != 0);
    let mut r = iovec::entries(&remote).filter(|&(_, n)| n != 0);
    let (mut to, mut from) = (l.next(), r.next());
    if to.is_none() || from.is_none() {
        return Ok(0);
    }
    let mut buffer = vec![0u8; page];
    while let (Some((dst, dst_len)), Some((src, src_len))) = (to, from) {
        // Never cross a remote page in one step, so a fault ends the copy there.
        let room = page - src % page;
        let n = dst_len.min(src_len).min(room);
        if !space.accessible(src, n, false)? || !copy::read(src, &mut buffer[..n]) {
            break;
        }
        if !space.accessible(dst, n, true)? {
            return Ok(if copied == 0 { -EFAULT } else { copied as i64 });
        }
        // SAFETY: n RW guest bytes, kept mapped by the lock during the copy.
        if !unsafe { copy::write(dst, &buffer[..n]) } {
            return Ok(if copied == 0 { -EFAULT } else { copied as i64 });
        }
        copied += n;
        to = if n == dst_len {
            l.next()
        } else {
            Some((dst + n, dst_len - n))
        };
        from = if n == src_len {
            r.next()
        } else {
            Some((src + n, src_len - n))
        };
    }
    Ok(if copied == 0 && from.is_some() && to.is_some() {
        -EFAULT
    } else {
        copied as i64
    })
}

/// The processors the guest sees, the same in `sched_getaffinity` and in sysfs.
pub(super) fn cpus() -> Result<usize, Pending> {
    std::thread::available_parallelism()
        .map(std::num::NonZero::get)
        .map_err(|_| Pending("CPUs do hospedeiro indisponíveis"))
}

fn affinity(args: [u64; 6]) -> Result<i64, Pending> {
    let [tid, size, address, ..] = args;
    if tid as i32 != 0 && i64::from(tid as i32) != threads::tid()? {
        return Err(Pending("afinidade de outra thread fora do perfil"));
    }
    let cpus = cpus()?;
    let length = cpus.div_ceil(64) * 8;
    if size < length as u64 || size % 8 != 0 {
        return Ok(-22);
    }
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, length, true)? {
        return Ok(-EFAULT);
    }
    // The kernel reports whole 64-bit words, including the zero padding.
    // The usual one-word result needs no allocation while SPACE is held.
    let mut word = [0; 8];
    let mut wide;
    let mask = if length == 8 {
        &mut word[..]
    } else {
        wide = vec![0; length];
        &mut wide[..]
    };
    let full = cpus / 8;
    mask[..full].fill(u8::MAX);
    if cpus % 8 != 0 {
        mask[full] = (1 << (cpus % 8)) - 1;
    }
    // SAFETY: buffer RW do convidado, protegido pelo lock.
    Ok(if unsafe { copy::write(address, mask) } {
        length as i64
    } else {
        -EFAULT
    })
}

/// Executa a syscall Linux `number` com os argumentos x0..x5 e devolve o valor
/// de x0 visto pelo convidado: resultado ou `-errno`.
pub fn syscall(number: u64, args: [u64; 6]) -> Result<i64, Pending> {
    let memory = |op: fn(&mut AddressSpace, [u64; 6]) -> Result<i64, Pending>| {
        let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        op(&mut space, args)
    };
    match number {
        5..=16
            if FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .has_app_volume() =>
        {
            super::file_syscalls::app_attributes(number, args)
        }
        6 => super::file_syscalls::lsetxattr(args),
        9 => super::file_syscalls::lgetxattr(args),
        5 | 8 => super::file_syscalls::user_serial(args, number == 5),
        90 => {
            let granted = FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .eventhub_power();
            super::capabilities::get(args, granted)
        }
        SET_TID_ADDRESS => threads::set_tid_address(args[0] as usize),
        GETPID => Ok(i64::from(process::pid())),
        GETTID => threads::tid(),
        29 if args[1] == 0x541b => available(args[0] as i32, args[2] as usize), // FIONREAD
        291 => super::file_syscalls::statx_record(args),
        29 if args[1] == 0xc004_6686 => {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            Ok(match files.resource(args[0] as i32) {
                Some(f) if files.verity_capable(f) => -13, // No MEASURE_VERITY xperm on system_data_file.
                Some(_) => -25,
                None => -9,
            })
        }
        29 if args[1] == 0x4080_6685 => super::file_syscalls::enable_verity(args),
        29 if args[1] >> 8 & 0xff == 0x77 => super::ashmem::ioctl(args),
        // SQLite asks the filesystem for the F2FS atomic writes. The volume is an
        // ext4, which has no request of that family.
        29 if args[1] >> 8 & 0xff == 0xf5 && super::file_syscalls::in_volume(args[0] as i32) => {
            Ok(-25)
        }
        29 => sockets::netlink::interface(args).unwrap_or_else(|| super::binder::ioctl(args)),
        52 => {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let (fd, mode) = (args[0] as i32, args[1] as u32);
            Ok(files
                .volume_set_open_mode(fd, mode)
                .unwrap_or_else(|| files.chmod_private(fd, mode)))
        }
        55 => FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .chown_private(args[0] as i32, args[1] as u32, args[2] as u32),
        35 => super::file_syscalls::private_unlink(args),
        36 => {
            super::file_syscalls::new_link(args[2] as usize, args[1] as i32, Change::SymbolicLink)
        }
        37 => super::file_syscalls::new_link(args[3] as usize, args[2] as i32, Change::HardLink),
        38 => super::file_syscalls::private_rename(args, 0),
        276 => super::file_syscalls::private_rename(args, args[4] as u32),
        34 => readonly_system_directory(args, true),
        53 => readonly_system_directory(args, false),
        54 => super::file_syscalls::system_file_owner(args),
        26 => super::inotify::create(args),
        27 => super::inotify::add(args),
        28 => super::inotify::remove(args),
        19 => super::eventfd::create(args),
        20 => super::epoll::create(args),
        21 => super::epoll::control(args),
        22 => super::epoll::wait(args),
        17 => runtime::getcwd(args[0] as usize, args[1]),
        98 => threads::futex(args),
        220 => threads::clone_process(args),
        101 => nanosleep(args),
        113 => clock_gettime(args),
        131 => signals::tgkill(args),
        132 => signals::sigaltstack(args),
        134 => signals::sigaction(args),
        135 => signals::sigprocmask(args),
        137 => signals::sigtimedwait(args),
        140 if args[0] == 0 => threads::priority(args[1] as i32, Some(args[2] as i32)),
        141 if args[0] == 0 => threads::priority(args[1] as i32, None),
        120 => threads::policy(args[0] as i32),
        121 => parameters(args),
        123 => affinity(args),
        270 => process_vm_readv(args),
        124 => {
            std::thread::yield_now();
            Ok(0)
        }
        278 => getrandom(args),
        25 if matches!(
            args[1] as u32,
            super::file_syscalls::GET_LOCK
                | super::file_syscalls::SET_LOCK
                | super::file_syscalls::WAIT_LOCK
        ) =>
        {
            super::file_syscalls::record_lock(args[0] as i32, args[1] as u32, args[2] as usize)
        }
        25 if args[1] == 37 => super::network_config::lock(args[0] as i32, args[2] as usize),
        25 => {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let fd = args[0] as i32;
            let cmd = args[1] as u32;
            if cmd == 0 || cmd == 1030 {
                files.dup_record(fd, args[2] as i32, cmd == 1030)
            } else if cmd == 2 {
                Ok(files.set_fd_flags(fd, args[2]))
            } else if cmd == 4 {
                files.set_status_flags(fd, args[2])
            } else {
                files.fcntl(fd, cmd)
            }
        }
        23 => FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .dup_record(args[0] as i32, 0, false),
        24 if args[2] & !0o2000000 != 0 => Ok(-22),
        24 => {
            let (result, replaced) = FILES.lock().unwrap_or_else(|e| e.into_inner()).dup_over(
                args[0] as i32,
                args[1] as i32,
                args[2] != 0,
            )?;
            // Drop outside FILES, as `close` does.
            if let Some(descriptor) = replaced {
                descriptor.finish_close();
            }
            Ok(result)
        }
        71 => sendfile(args),
        47 => Ok(FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .allocate_stage(
                args[0] as i32,
                args[1] as u32,
                args[2] as i64,
                args[3] as i64,
            )),
        46 => super::file_syscalls::truncate(args[0] as i32, args[1] as i64),
        82 | 83 => FILES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sync_private_file(args[0] as i32),
        223 => Ok(advise(args)),
        44 => fstatfs(args[0] as i32, args[1] as usize),
        43 => statfs(args[0] as usize, args[1] as usize),
        48 => faccessat(args),
        56 => openat(args),
        59 => super::fd_events::pipe(args),
        57 => {
            let descriptor = FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .unlink(args[0] as i32);
            // Drop outside FILES: a Binder lease forwards release to its supervisor.
            Ok(descriptor.map_or(-super::errno::EBADF, |d| d.finish_close()))
        }
        64 if !is_stream(args[0]) => write_one(args[0] as i32, args[1] as usize, args[2]),
        68 => super::file_syscalls::private_write(
            args[0] as i32,
            args[1] as usize,
            args[2],
            Some(args[3]),
        ),
        66 if let Some(result) = streams::write_parts(args) => result,
        64 | 66 => streams::write(args, number == 66),
        62 => FILES.lock().unwrap_or_else(|e| e.into_inner()).seek(
            args[0] as i32,
            args[1] as i64,
            args[2] as u32,
        ),
        61 => super::descriptors::getdents(args),
        63 | 67 => read(args, number == 67),
        65 | 69 => streams::read_parts(args, number == 69),
        72 => super::fd_events::select(args),
        73 => super::fd_events::poll(args),
        78 => readlinkat(args),
        79 => fstatat(args),
        80 => fstat(args[0] as i32, args[1] as usize),
        85 => super::timerfd::create(args),
        86 => super::timerfd::set_time(args),
        87 => super::timerfd::get_time(args),
        88 => super::file_syscalls::utimensat(args),
        MMAP => {
            let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            space.map(args, |fd| {
                FILES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .mapping_source(fd)
            })
        }
        MPROTECT => memory(AddressSpace::mprotect),
        MUNMAP => memory(AddressSpace::munmap),
        MREMAP => memory(AddressSpace::mremap),
        233 => memory(AddressSpace::madvise),
        227 => memory(AddressSpace::msync_probe),
        PRCTL if args[0] == 0x4145_4355 && args[4] <= 1 => {
            if !super::FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .binder_domain()
                .is_some_and(|domain| domain.is_system_server())
            {
                return Ok(-13);
            }
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            if args[4] == 0 {
                space.copy_encoded_string(args[1] as usize, args[2] as usize, args[3] as usize)
            } else if args[3] <= crate::core::contracts::bytes::mebibytes(1) {
                space.copy_string_bytes(args[1] as usize, args[2] as usize, args[3] as usize, false)
            } else {
                Ok(-22)
            }
        }
        PRCTL
            if matches!(
                args[0],
                super::display::DESCRIBE
                    | super::display::WATCH
                    | super::display::VSYNC
                    | super::display::REFRESH_HZ
            ) =>
        {
            super::display::control(args)
        }
        PRCTL if args[0] == super::suspend_blocker::SUSPEND_BLOCKER => {
            super::suspend_blocker::change(args)
        }
        PRCTL if args[0] == threads::SET_THREAD_GROUP => {
            threads::set_group(args[1] as i32, args[2] as i32)
        }
        PRCTL if args[0] == threads::SET_THREAD_CPUSET => {
            threads::set_cpuset(args[1] as i32, args[2] as i32)
        }
        // PR_GET_DUMPABLE: o perfil de prova não executa imagens set-ID.
        // Esta é a disposição Linux inicial, independente de core dumps Darwin.
        PRCTL if args[0] == 3 => Ok(1),
        // Nenhum PR_SET_NO_NEW_PRIVS foi aplicado nesta sessão descartável.
        // O perfil limita a execução pelo Gate In e não implementa execve.
        PRCTL if args[0] == 39 => Ok(0),
        PRCTL if matches!(args[0], 15 | 16) => runtime::thread_name(args),
        PRCTL if args[0] == super::capabilities::PR_CAPBSET_READ => {
            Ok(super::capabilities::bounding_member(args[1]))
        }
        PRCTL if args[0] == 54 => Ok(-22), // PAC do Linux não é disponibilizado ao convidado.
        PRCTL if args[0] == 56 => Ok(0),   // Tagged addresses estão desativados.
        160 => runtime::uname(args[0] as usize),
        163 => runtime::getrlimit(args[0], args[1] as usize),
        280 if matches!(args[0], 1..=4 | 7 | 15) => super::network_config::control(args),
        282 => Ok(-38), // O backend não fornece userfaultfd.
        // Ausência da syscall permite ao ART usar seu checkpoint de classes.
        // Nenhum comando pode registrar ou alegar uma barreira entre threads.
        283 => Ok(-38), // membarrier
        // O perfil não aceita endereços etiquetados cruzando a fronteira.
        PRCTL if args[0] == 55 => Ok(-22),
        169 => gettimeofday(args),
        179 => runtime::sysinfo(args[0] as usize),
        // The worker's host parent launched it, as Zygote launches an app.
        173 => Ok(i64::from(std::os::unix::process::parent_id())),
        129 => {
            let uid = FILES.lock().unwrap_or_else(|e| e.into_inner()).guest_uid();
            use crate::core::contracts::guest_files::at_or_above_app_uid;
            super::signals::kill(args, at_or_above_app_uid(uid))
        }
        // getuid, geteuid, getgid and getegid: the primary group of an app and
        // of the system is its uid.
        174..=177 => {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            Ok(i64::from(files.guest_uid()))
        }
        198 => sockets::create(args),
        199 => sockets::pair(args),
        200 => sockets::bind(args),
        201 => sockets::listen(args),
        203 => sockets::connect(args),
        204 => sockets::get_own_name(args),
        205 => sockets::get_peer_name(args),
        206 => sockets::send_to(args),
        207 => sockets::receive_from(args),
        208 => sockets::set_option(args),
        209 => sockets::get_option(args),
        210 => sockets::shutdown(args),
        211 | 212 => sockets::message(args, number == 212),
        242 => sockets::accept(args),
        PRCTL => memory(AddressSpace::name),
        _ => Err(Pending("syscall fora do contrato")),
    }
}

fn is_stream(fd: u64) -> bool {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.is_stream(fd as i32) || files.log_socket(fd as i32).is_some()
}

/// `write` to anything but an inherited stream or logd.
pub(super) fn write_one(fd: i32, address: usize, count: u64) -> Result<i64, Pending> {
    super::binder_policy::try_write(fd, address, count)
        .or_else(|| super::creation_label::try_write(fd, address, count))
        .or_else(|| super::eventfd::try_write(fd, address, count))
        .or_else(|| super::fd_events::try_write_pipe(fd, address, count))
        .or_else(|| sockets::packets::try_write(fd, address, count))
        .or_else(|| sockets::pair_io(fd, address, count, 0, true))
        .or_else(|| sockets::inet::buffer([fd as u64, address as u64, count, 0, 0, 0], true))
        .unwrap_or_else(|| super::file_syscalls::private_write(fd, address, count, None))
}

/// Snapshot an explicit offset before entering FILES. Revalidate the
/// pointer after a positive transfer because SPACE was unlocked during I/O.
/// An EFAULT here cannot undo bytes already transferred by the descriptor.
fn sendfile(args: [u64; 6]) -> Result<i64, Pending> {
    let offset_ptr = args[2] as usize;
    let explicit = if offset_ptr == 0 {
        None
    } else {
        let mut raw = [0u8; 8];
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(offset_ptr, 8, true)? || !copy::read(offset_ptr, &mut raw) {
            return Ok(-EFAULT);
        }
        let at = i64::from_ne_bytes(raw);
        if at < 0 {
            return Ok(-22); // EINVAL
        }
        Some(at as u64)
    };
    let n = FILES.lock().unwrap_or_else(|e| e.into_inner()).sendfile(
        args[0] as i32,
        args[1] as i32,
        explicit,
        args[3],
    )?;
    if let Some(at) = explicit
        && n > 0
    {
        let next = at.saturating_add(n as u64).min(i64::MAX as u64) as i64;
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(offset_ptr, 8, true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: eight RW guest bytes, kept mapped by the lock during the copy.
        if !unsafe { copy::write(offset_ptr, &next.to_ne_bytes()) } {
            return Ok(-EFAULT);
        }
    }
    Ok(n)
}

/// `fadvise64`. The advice changes only when the pages of a file are read,
/// and macOS reads ahead on its own. A descriptor with no position is a pipe.
fn advise(args: [u64; 6]) -> i64 {
    if args[2] as i64 & i64::MIN != 0 || args[3] as i32 > 5 || (args[3] as i32) < 0 {
        return -22;
    }
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let position = files.seek(args[0] as i32, 0, 1).unwrap_or(0);
    if matches!(position, -9 | -29) {
        position
    } else {
        0
    }
}
