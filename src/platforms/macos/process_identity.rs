//! A process seen through its audit token, which names one execution of a PID.
//! The kernel refuses the token once that process ends, so a PID Darwin hands
//! to another process later is never mistaken for the first one.
use std::{
    io,
    os::fd::{AsRawFd, BorrowedFd},
};

const WORDS: usize = 8;
// audit_token_t fields, in the order of bsm/audit.h.
const PID: usize = 5;
// sys/un.h: LOCAL_PEERTOKEN at the SOL_LOCAL level.
const SOL_LOCAL: libc::c_int = 0;
const LOCAL_PEERTOKEN: libc::c_int = 6;

unsafe extern "C" {
    // libproc.h, since macOS 11.
    fn proc_signal_with_audittoken(token: *mut [u32; WORDS], signal: libc::c_int) -> libc::c_int;
    fn proc_pidpath_audittoken(
        token: *mut [u32; WORDS],
        buffer: *mut libc::c_void,
        size: u32,
    ) -> libc::c_int;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProcessIdentity([u32; WORDS]);

/// What Darwin accounts to one process. Sizes are in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Usage {
    /// Memory that would be released if the process ended, compressed included.
    pub(crate) footprint: u64,
    pub(crate) resident: u64,
    pub(crate) faults: u64,
    pub(crate) pageins: u64,
    /// Since the host booted.
    pub(crate) start_ns: u64,
}

impl ProcessIdentity {
    pub(crate) const SIZE: usize = WORDS * 4;

    /// The process that last used the other end of a connected Unix socket.
    /// Darwin credits the creator of a socket pair until then, so the caller
    /// reads a message from the peer first.
    pub(crate) fn of_peer(socket: BorrowedFd<'_>) -> io::Result<Self> {
        let mut token = [0u32; WORDS];
        let mut size = size_of_val(&token) as libc::socklen_t;
        // SAFETY: the output and its length are live and sized for the option.
        if unsafe {
            libc::getsockopt(
                socket.as_raw_fd(),
                SOL_LOCAL,
                LOCAL_PEERTOKEN,
                token.as_mut_ptr().cast(),
                &mut size,
            )
        } != 0
        {
            return Err(io::Error::last_os_error());
        }
        if size as usize != Self::SIZE || token[PID] == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self(token))
    }

    pub(crate) fn pid(&self) -> u32 {
        self.0[PID]
    }

    pub(crate) fn to_bytes(self) -> [u8; Self::SIZE] {
        let mut bytes = [0; Self::SIZE];
        for (bytes, word) in bytes.chunks_exact_mut(4).zip(self.0) {
            bytes.copy_from_slice(&word.to_ne_bytes());
        }
        bytes
    }

    pub(crate) fn from_bytes(bytes: [u8; Self::SIZE]) -> Self {
        Self(std::array::from_fn(|index| {
            let at = index * 4;
            u32::from_ne_bytes(bytes[at..at + 4].try_into().expect("token word"))
        }))
    }

    /// End exactly this process. Fails if it already ended.
    pub(crate) fn kill(&self) -> io::Result<()> {
        let mut token = self.0;
        // SAFETY: the call only reads the live token.
        match unsafe { proc_signal_with_audittoken(&mut token, libc::SIGKILL) } {
            0 => Ok(()),
            error => Err(io::Error::from_raw_os_error(error)),
        }
    }

    pub(crate) fn is_alive(&self) -> bool {
        let mut token = self.0;
        let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer is writable for the size given.
        unsafe {
            proc_pidpath_audittoken(&mut token, path.as_mut_ptr().cast(), path.len() as u32) > 0
        }
    }

    pub(crate) fn usage(&self) -> io::Result<Usage> {
        let pid = self.pid() as libc::c_int;
        let mut rusage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
        // SAFETY: the buffer matches the flavor and zero is valid for its fields.
        if unsafe {
            libc::proc_pid_rusage(
                pid,
                libc::RUSAGE_INFO_V4,
                rusage.as_mut_ptr().cast::<libc::rusage_info_t>(),
            )
        } != 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut task = std::mem::MaybeUninit::<libc::proc_taskinfo>::zeroed();
        let size = size_of::<libc::proc_taskinfo>() as libc::c_int;
        // SAFETY: the buffer matches the flavor and the size given.
        if unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTASKINFO,
                0,
                task.as_mut_ptr().cast(),
                size,
            )
        } != size
        {
            return Err(io::Error::last_os_error());
        }
        // Both calls name the process by PID. If the identity is still valid,
        // the PID belonged to it all along.
        if !self.is_alive() {
            return Err(io::Error::from_raw_os_error(libc::ESRCH));
        }
        // SAFETY: both calls succeeded and the buffers started zeroed.
        let (rusage, task) = unsafe { (rusage.assume_init(), task.assume_init()) };
        Ok(Usage {
            footprint: rusage.ri_phys_footprint,
            resident: rusage.ri_resident_size,
            faults: task.pti_faults.max(0) as u64,
            pageins: task.pti_pageins.max(0) as u64,
            start_ns: super::process::absolute_to_nanos(rusage.ri_proc_start_abstime)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        os::{fd::AsFd, unix::net::UnixStream, unix::process::ExitStatusExt},
        process::{Child, Stdio},
    };

    /// A child that identifies itself on the socket it got as standard output.
    fn child() -> (Child, UnixStream) {
        let (mut owner, peer) = UnixStream::pair().unwrap();
        let child = crate::platforms::process::sealed("/bin/sh")
            .args(["-c", "printf x; read line"])
            .stdin(Stdio::piped())
            .stdout(Stdio::from(std::os::fd::OwnedFd::from(peer)))
            .spawn()
            .unwrap();
        owner.read_exact(&mut [0]).unwrap();
        (child, owner)
    }

    #[test]
    fn identity_outlives_neither_the_process_nor_its_version() {
        let (owner, mut peer) = UnixStream::pair().unwrap();
        std::io::Write::write_all(&mut peer, b"x").unwrap();
        let own = ProcessIdentity::of_peer(owner.as_fd()).unwrap();
        assert_eq!(own.pid(), std::process::id());
        assert!(own.is_alive());
        assert_eq!(ProcessIdentity::from_bytes(own.to_bytes()), own);
        let usage = own.usage().unwrap();
        assert!(usage.footprint > 0 && usage.resident > 0 && usage.start_ns > 0);

        let mut reused = own;
        reused.0[7] = reused.0[7].wrapping_add(1);
        assert!(!reused.is_alive());
        assert_eq!(reused.kill().unwrap_err().raw_os_error(), Some(libc::ESRCH));
        assert!(reused.usage().is_err());
    }

    #[test]
    fn kills_only_the_identified_process() {
        let (owner, mut peer) = UnixStream::pair().unwrap();
        std::io::Write::write_all(&mut peer, b"x").unwrap();
        let mut spawned = crate::platforms::process::sealed("/bin/sleep")
            .arg("30")
            .spawn()
            .unwrap();
        // Take the version of another process with the PID of the child.
        let mut forged = ProcessIdentity::of_peer(owner.as_fd()).unwrap();
        forged.0[PID] = spawned.id();
        assert!(forged.kill().is_err());
        assert!(spawned.try_wait().unwrap().is_none());
        spawned.kill().unwrap();
        spawned.wait().unwrap();

        let (mut child, owner) = child();
        let identity = ProcessIdentity::of_peer(owner.as_fd()).unwrap();
        assert_eq!(identity.pid(), child.id());
        assert!(identity.usage().unwrap().footprint > 0);
        identity.kill().unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
        assert!(!identity.is_alive());
        assert!(identity.usage().is_err());
        assert!(identity.kill().is_err());
    }
}
