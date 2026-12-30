//! A worker is ready only after a complete matching record. Watch its exit
//! independently so that a partial last line cannot satisfy the contract.

use crate::core::constants::units::MIB;

use super::*;
use crate::platforms::trace::Watch;
use std::time::Instant;

const MAX_LINE: usize = MIB as usize;

pub(super) fn wait(
    log: &mut File,
    pid: u32,
    marker: &[u8],
    suffix: bool,
    fail_main: bool,
    deadline: Instant,
) -> io::Result<()> {
    wait_for(
        log,
        pid,
        marker,
        if suffix {
            Match::Suffix
        } else {
            Match::Contains
        },
        fail_main,
        deadline,
    )
}

enum Match {
    Contains,
    Suffix,
    Exact,
}

pub(super) fn resolved(log: &mut File, pid: u32, marker: &[u8]) -> io::Result<()> {
    wait_for(
        log,
        pid,
        marker,
        Match::Exact,
        true,
        Instant::now() + Duration::from_secs(12),
    )
}

fn wait_for(
    log: &mut File,
    pid: u32,
    marker: &[u8],
    mode: Match,
    fail_main: bool,
    deadline: Instant,
) -> io::Result<()> {
    if marker.is_empty() || marker.contains(&b'\n') || pid == 0 || !log.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // The installer needs exact records. Only substring waits with a
    // long enough candidate pay to prepare the 256 Horspool shifts.
    let mut search = None;
    observe(log, pid, None, deadline, |line, _| {
        let ready = match mode {
            Match::Exact => line == marker,
            Match::Suffix => line.trim_ascii_end().ends_with(marker),
            Match::Contains => {
                line.len() >= marker.len()
                    && search
                        .get_or_insert_with(|| trace_match::Marker::new(marker))
                        .found(line)
            }
        };
        if !ready && fail_main && line.starts_with(b"Exception in thread \"main\" ") {
            return Err(io::Error::other("main terminated before readiness"));
        }
        Ok(ready)
    })
}

// Consume every complete record, including multiple milestones in one read.
// The caller may reset the deadline only on a proved transition.
pub(super) fn observe(
    log: &mut File,
    pid: u32,
    cancel: Option<&UnixStream>,
    mut deadline: Instant,
    mut receive: impl FnMut(&[u8], &mut Instant) -> io::Result<bool>,
) -> io::Result<()> {
    use std::io::Seek;
    let mut line = Vec::new();
    let mut buffer = [0u8; 65536];
    let mut watch: Option<Watch> = None;
    let mut exited = false;
    let mut offset = log.stream_position()?;
    while Instant::now() < deadline {
        let n = log.read(&mut buffer)?;
        if n == 0 {
            if exited {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            if let Some(queue) = &watch {
                exited = queue.producer_exited(deadline)?;
                if log.metadata()?.len() < offset {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            } else {
                match Watch::new(log, pid, cancel.map(AsFd::as_fd)) {
                    Ok(queue) => watch = Some(queue),
                    Err(e) if e.raw_os_error() == Some(libc::ESRCH) => exited = true,
                    Err(e) => return Err(e),
                }
            }
            // Reread after registration and once more after exit to close
            // both races with an append following the preceding EOF.
            continue;
        }
        offset += n as u64;
        for part in buffer[..n].split_inclusive(|b| *b == b'\n') {
            let bytes = part.strip_suffix(b"\n").unwrap_or(part);
            if line.len() + bytes.len() > MAX_LINE {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // A complete line borrows this read buffer only for receive.
            // Keep the scratch vector for records that cross read boundaries.
            let complete = part.len() != bytes.len();
            let record = if complete && line.is_empty() {
                bytes
            } else {
                line.extend_from_slice(bytes);
                if !complete {
                    continue;
                }
                line.as_slice()
            };
            if receive(record, &mut deadline)? {
                return Ok(());
            }
            line.clear();
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

// Temporary transport for the remaining adapter. No ambient filenames, policy
// or launch authority cross this channel. Each concurrent wait owns its reply.
use crate::platforms::unix_rights;
use std::os::fd::AsFd;

fn request(reply: &mut UnixStream, mut file: File) -> io::Result<Vec<u8>> {
    let mut kind = [0];
    reply.read_exact(&mut kind)?;
    match kind[0] {
        b'I' => {
            let meta = file.metadata()?;
            if !(meta.is_dir() || meta.is_file()) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let bytes = private_files::attribute(
                &file,
                crate::core::constants::android::storage::INODE_ATTRIBUTE,
            )?
            .filter(|v| !v.is_empty())
            .ok_or(io::ErrorKind::InvalidData)?;
            Ok(bytes)
        }
        b'W' => {
            let mut header = [0; 11];
            reply.read_exact(&mut header)?;
            let pid = u32::from_le_bytes(header[..4].try_into().unwrap());
            let ms = u32::from_le_bytes(header[4..8].try_into().unwrap());
            let len = u16::from_le_bytes(header[9..].try_into().unwrap());
            if !(1..=180000).contains(&ms)
                || header[8] > 3
                || len > 4096
                || !unix_rights::read_only_regular(&file)?
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let mut marker = vec![0; len as usize];
            reply.read_exact(&mut marker)?;
            let deadline = Instant::now() + Duration::from_millis(u64::from(ms));
            match wait(
                &mut file,
                pid,
                &marker,
                header[8] & 1 != 0,
                header[8] & 2 != 0,
                deadline,
            ) {
                Ok(()) => Ok(b"ok".to_vec()),
                Err(e) => Ok(e.to_string().into_bytes()),
            }
        }
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

pub(super) fn serve(mut channel: UnixStream) -> io::Result<()> {
    // One request in flight per stream. Only unprivileged read handles
    // cross this boundary. A broken frame retires the stream.
    while let Ok(file) = unix_rights::receive_marked_descriptor(channel.as_fd()) {
        channel.set_read_timeout(Some(Duration::from_secs(5)))?;
        let bytes = request(&mut channel, file)?;
        let len = u16::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidData)?;
        channel.write_all(&len.to_le_bytes())?;
        channel.write_all(&bytes)?;
        channel.set_read_timeout(None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drains_complete_lines_and_observes_producer_exit() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let path = std::env::temp_dir().join(format!("trace-{:x}", u128::from_ne_bytes(id)));
        let writer = File::create_new(&path)?;
        let mut child = crate::platforms::process::sealed("/bin/sh")
            .args(["-c", "sleep 0.03; printf 'ready later\\nend\\nready'"])
            .stdout(writer)
            .spawn()?;
        let check = |marker: &[u8], pid| {
            wait(
                &mut File::open(&path)?,
                pid,
                marker,
                true,
                true,
                Instant::now() + Duration::from_secs(2),
            )
        };
        let received = check(b"end", child.id());
        let exited = check(b"ready", child.id());
        child.wait()?;
        received?;
        assert_eq!(exited.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        fs::write(&path, b"Exception in thread \"main\" failed\nready\n")?;
        assert!(check(b"ready", child.id()).is_err());
        fs::write(&path, vec![b'a'; MAX_LINE + 1])?;
        assert_eq!(
            check(b"ready", child.id()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let mut split = vec![b'x'; 65534];
        split.extend_from_slice(b"ready later\n");
        fs::write(&path, split)?;
        wait(
            &mut File::open(&path)?,
            child.id(),
            b"ready",
            false,
            true,
            Instant::now() + Duration::from_secs(2),
        )?;
        fs::remove_file(path)
    }
}
