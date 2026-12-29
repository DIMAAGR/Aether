//! Install descriptor and footprint limits before guest code can run.
use std::io;

#[cfg(feature = "keystore")]
pub(crate) fn ensure_descriptor_capacity(requested: libc::rlim_t) -> io::Result<(u64, u64)> {
    let mut limits = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: Darwin writes one initialized rlimit into this exclusive local.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limits) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let inherited = limits.rlim_cur;
    let target = requested.min(limits.rlim_max);
    if limits.rlim_cur >= target {
        return Ok((inherited, inherited));
    }
    limits.rlim_cur = target;
    // SAFETY: the worker is still single-threaded. Darwin copies the live
    // structure synchronously and the inherited hard limit is preserved.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limits) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((inherited, target))
}

#[cfg(feature = "keystore")]
unsafe extern "C" {
    // libsystem_kernel, declared in spawn_private.h of the public XNU source.
    fn posix_spawnattr_setjetsam_ext(
        attributes: *mut libc::posix_spawnattr_t,
        flags: libc::c_short,
        priority: libc::c_int,
        active: libc::c_int,
        inactive: libc::c_int,
    ) -> libc::c_int;
}

/// macOS ends the process when its footprint passes `megabytes`, before it
/// starves the Mac. The kernel applies this at exec, so nothing of the program
/// runs without it, and a refusal fails the spawn.
///
/// Call it last: the command must be complete and start from an empty
/// environment, because the program is started here and not by `Command`.
#[cfg(feature = "keystore")]
pub(crate) fn limit_memory(command: &mut std::process::Command, megabytes: u32) -> io::Result<()> {
    use std::{
        ffi::{CString, OsStr},
        os::unix::{ffi::OsStrExt, process::CommandExt},
    };
    struct Attributes(libc::posix_spawnattr_t);
    // SAFETY: an opaque heap object, used by one thread of the child only.
    unsafe impl Send for Attributes {}
    // SAFETY: as above. The closure takes no other reference to it.
    unsafe impl Sync for Attributes {}
    impl Drop for Attributes {
        fn drop(&mut self) {
            // SAFETY: initialized below and destroyed once.
            unsafe { libc::posix_spawnattr_destroy(&mut self.0) };
        }
    }
    struct Pointers(Vec<*mut libc::c_char>);
    // SAFETY: they point into the strings the same closure owns.
    unsafe impl Send for Pointers {}
    // SAFETY: as above, and nothing writes through them.
    unsafe impl Sync for Pointers {}

    let limit = libc::c_int::try_from(megabytes).map_err(|_| io::ErrorKind::InvalidInput)?;
    let failed = |code: libc::c_int| match code {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code)),
    };
    let mut raw = std::ptr::null_mut();
    // SAFETY: init receives writable storage for one opaque handle.
    unsafe { failed(libc::posix_spawnattr_init(&mut raw))? };
    // Only successful initialization transfers the obligation to destroy.
    let mut attributes = Attributes(raw);
    // SAFETY: attributes is initialized and outlives each call.
    unsafe {
        failed(libc::posix_spawnattr_setflags(
            &mut attributes.0,
            libc::POSIX_SPAWN_SETEXEC as libc::c_short,
        ))?;
        // Fatal when active and inactive. Priority -1 is the default one.
        failed(posix_spawnattr_setjetsam_ext(
            &mut attributes.0,
            0x04 | 0x08,
            -1,
            limit,
            limit,
        ))?;
    }
    let text = |value: &OsStr| CString::new(value.as_bytes()).map_err(io::Error::from);
    let program = text(command.get_program())?;
    let arguments: Vec<_> = command.get_args().map(text).collect::<io::Result<_>>()?;
    let mut variables = Vec::new();
    for (name, value) in command.get_envs() {
        if let Some(value) = value {
            // Include the separator and CString terminator. No growth or shrink
            // is needed for a variable retained by the pre-exec callback.
            let mut entry = Vec::with_capacity(name.len() + value.len() + 2);
            entry.extend_from_slice(name.as_bytes());
            entry.push(b'=');
            entry.extend_from_slice(value.as_bytes());
            variables.push(CString::new(entry)?);
        }
    }
    let pointers = |first: Option<&CString>, list: &[CString]| {
        Pointers(
            first
                .into_iter()
                .chain(list)
                .map(|s| s.as_ptr().cast_mut())
                .chain([std::ptr::null_mut()])
                .collect(),
        )
    };
    // argv[0] and the executable path share the same read-only buffer.
    // Moving program into the callback keeps both pointers valid.
    let argv = pointers(Some(&program), &arguments);
    let envp = pointers(None, &variables);
    // SAFETY: after fork the closure makes one system call with memory that was
    // built before it. POSIX_SPAWN_SETEXEC replaces the child in place, with
    // the descriptors and directory Command has already set.
    unsafe {
        command.pre_exec(move || {
            let (attributes, argv, envp) = (&attributes, &argv, &envp);
            let (_arguments, _variables) = (&arguments, &variables);
            let mut pid = 0;
            let code = libc::posix_spawn(
                &mut pid,
                program.as_ptr(),
                std::ptr::null(),
                &attributes.0,
                argv.0.as_ptr(),
                envp.0.as_ptr(),
            );
            Err(io::Error::from_raw_os_error(code))
        });
    }
    Ok(())
}
