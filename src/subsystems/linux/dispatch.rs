use super::clock::{clock_gettime, gettimeofday, nanosleep};
use super::file_syscalls::{
    available, faccessat, fstat, fstatat, fstatfs, openat, read, readlinkat,
    readonly_system_directory, statfs,
};
use super::{
    AddressSpace, FILES, GETPID, GETTID, MMAP, MPROTECT, MREMAP, MUNMAP, PRCTL, Pending,
    SET_TID_ADDRESS, SPACE, runtime, signals, sockets, streams, threads,
};
use crate::platforms::{memory::copy, process};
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

fn scheduler(tid: i32) -> Result<i64, Pending> {
    if tid < 0 {
        return Ok(-22);
    }
    if tid != 0 && i64::from(tid) != threads::tid()? {
        return Err(Pending("sched_getscheduler para outra thread"));
    }
    Ok(
        match process::scheduling().map_err(|_| Pending("classe de escalonamento indisponível"))? {
            process::Scheduling::Other => 0,
            process::Scheduling::Fifo => 1,
            process::Scheduling::RoundRobin => 2,
        },
    )
}

fn affinity(args: [u64; 6]) -> Result<i64, Pending> {
    let [tid, size, address, ..] = args;
    if tid as i32 != 0 && i64::from(tid as i32) != threads::tid()? {
        return Err(Pending("afinidade de outra thread fora do perfil"));
    }
    let cpus = std::thread::available_parallelism()
        .map_err(|_| Pending("CPUs do hospedeiro indisponíveis"))?
        .get();
    let length = cpus.div_ceil(64) * 8;
    if size < length as u64 || size % 8 != 0 {
        return Ok(-22);
    }
    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, length, true)? {
        return Ok(-EFAULT);
    }
    let mut mask = vec![0; length];
    for cpu in 0..cpus {
        mask[cpu / 8] |= 1 << (cpu % 8);
    }
    // SAFETY: buffer RW do convidado, protegido pelo lock.
    Ok(if unsafe { copy::write(address, &mask) } {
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
        29 => super::binder::ioctl(args),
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
        38 => super::file_syscalls::private_rename(args, 0),
        276 => super::file_syscalls::private_rename(args, args[4] as u32),
        34 => readonly_system_directory(args, true),
        53 => readonly_system_directory(args, false),
        26 => super::inotify::create(args),
        27 => super::inotify::add(args),
        28 => super::inotify::remove(args),
        19 => super::eventfd::create(args),
        20 => super::epoll::create(args),
        21 => super::epoll::control(args),
        22 => super::epoll::wait(args),
        17 => runtime::getcwd(args[0] as usize, args[1]),
        98 => threads::futex(args),
        101 => nanosleep(args),
        113 => clock_gettime(args),
        131 => signals::tgkill(args),
        132 => signals::sigaltstack(args),
        134 => signals::sigaction(args),
        135 => signals::sigprocmask(args),
        137 => signals::sigtimedwait(args),
        140 if args[0] == 0 => threads::priority(args[1] as i32, Some(args[2] as i32)),
        141 if args[0] == 0 => threads::priority(args[1] as i32, None),
        120 => scheduler(args[0] as i32),
        123 => affinity(args),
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
        71 if args[2] == 0 => FILES.lock().unwrap_or_else(|e| e.into_inner()).sendfile(
            args[0] as i32,
            args[1] as i32,
            args[3],
        ),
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
            Ok(if descriptor.is_some() {
                0
            } else {
                -super::errno::EBADF
            })
        }
        64 if !matches!(args[0] as i32, 1 | 2) => {
            let [fd, address, count, ..] = args;
            super::binder_policy::try_write(fd as i32, address as usize, count)
                .or_else(|| super::creation_label::try_write(fd as i32, address as usize, count))
                .or_else(|| super::eventfd::try_write(fd as i32, address as usize, count))
                .or_else(|| super::fd_events::try_write_pipe(fd as i32, address as usize, count))
                .or_else(|| sockets::packets::try_write(fd as i32, address as usize, count))
                .or_else(|| sockets::pair_io(fd as i32, address as usize, count, 0, true))
                .unwrap_or_else(|| {
                    super::file_syscalls::private_write(fd as i32, address as usize, count, None)
                })
        }
        68 => super::file_syscalls::private_write(
            args[0] as i32,
            args[1] as usize,
            args[2],
            Some(args[3]),
        ),
        64 | 66 => streams::write(args, number == 66),
        62 => FILES.lock().unwrap_or_else(|e| e.into_inner()).seek(
            args[0] as i32,
            args[1] as i64,
            args[2] as u32,
        ),
        61 => super::descriptors::getdents(args),
        63 | 67 => read(args, number == 67),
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
            } else if args[3] <= 1024 * 1024 {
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
        // The worker's host parent launched it, as Zygote launches an app.
        173 => Ok(i64::from(std::os::unix::process::parent_id())),
        129 => {
            let uid = FILES.lock().unwrap_or_else(|e| e.into_inner()).guest_uid();
            super::signals::kill(args, uid % 100_000 >= 10_000)
        }
        174 | 175 => {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            Ok(i64::from(files.guest_uid()))
        }
        198 => sockets::create(args),
        199 => sockets::pair(args),
        200 => sockets::bind(args),
        203 => sockets::connect(args),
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
