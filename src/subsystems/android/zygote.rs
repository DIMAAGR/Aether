//! Android 15 ZygoteProcess wire format. No guest argument is a host command.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    thread::{self, JoinHandle},
};

const MAX_BYTES: usize = 32768; // ZygoteCommandBuffer
const ABI: &[u8] = b"arm64-v8a"; // The only ABI admitted by the ARM64 worker.

fn command(input: &mut impl BufRead) -> io::Result<Option<Vec<String>>> {
    let mut input = input.take(MAX_BYTES as u64);
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let count = line
        .strip_suffix('\n')
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (1..MAX_BYTES / 2).contains(n))
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut args = Vec::new();
    for _ in 0..count {
        let mut arg = String::new();
        input.read_line(&mut arg)?;
        if arg.pop() != Some('\n') || arg.contains(['\r', '\0']) || input.limit() == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        args.push(arg);
    }
    Ok(Some(args))
}

// A single launch profile. No wrapper, custom class, child zygote,
// additional groups, debugging flags or host path can be requested.
const SYSTEM_UI: &[&str] = &[
    "--runtime-args",
    "--setuid=1000",
    "--setgid=1000",
    "--runtime-flags=21039104",
    "--mount-external-installer",
    "--target-sdk-version=35",
    "--setgroups=1000,9997,1079,1077",
    "--nice-name=android:ui",
    "--seinfo=platform:privapp:targetSdkVersion=35:partition=system:complete",
    "--app-data-dir=/data/system",
    "--package-name=android",
    "--is-top-app",
];

fn system_ui(args: &[String]) -> Option<[u64; 4]> {
    let [head @ .., data, class, seq] = args else {
        return None;
    };
    if head != SYSTEM_UI || class != "android.app.ActivityThread" {
        return None;
    }
    let mut request = [0; 4];
    let sequence = seq.strip_prefix("seq=")?.parse::<i64>().ok()?;
    if sequence <= 0 || *seq != format!("seq={sequence}") {
        return None;
    }
    request[0] = sequence as u64;
    let mut fields = data.strip_prefix("--pkg-data-info-map=")?.split(',');
    for (slot, name) in request[1..].iter_mut().zip([
        "android",
        "com.android.providers.settings",
        "com.android.location.fused",
    ]) {
        if fields.next()? != name || fields.next()? != "null" {
            return None;
        }
        *slot = fields.next()?.parse().ok()?;
        if *slot == 0 {
            return None;
        }
    }
    fields.next().is_none().then_some(request)
}

fn serve(mut socket: &UnixStream, mut control: UnixStream) -> io::Result<()> {
    let mut input = BufReader::new(socket);
    while let Some(args) = command(&mut input)? {
        match args.as_slice() {
            [arg] if arg == "--query-abi-list" => {
                socket.write_all(&(ABI.len() as u32).to_be_bytes())?;
                socket.write_all(ABI)?;
            }
            [arg]
                if arg.starts_with("--hidden-api-log-sampling-rate=")
                    || arg.starts_with("--hidden-api-statslog-sampling-rate=") =>
            {
                // No resident VM to configure. ZygoteProcess checks this status.
                socket.write_all(&(-1i32).to_be_bytes())?;
            }
            [first, ..] if first == "--runtime-args" => {
                let pid = if let Some(request) = system_ui(&args) {
                    let mut result = [0; 4];
                    if let Err(error) = control
                        .write_all(&request.map(u64::to_le_bytes).concat())
                        .and_then(|()| control.read_exact(&mut result))
                    {
                        // A late PID or partial frame must never be consumed by a
                        // later connection to this supervisor endpoint.
                        // Darwin can reject SHUT_RDWR after the peer sent EOF.
                        let _ = control.shutdown(Shutdown::Write);
                        let _ = control.shutdown(Shutdown::Read);
                        return Err(error);
                    }
                    let pid = i32::from_le_bytes(result);
                    if pid <= 0 { -1 } else { pid }
                } else {
                    -1
                };
                socket.write_all(&pid.to_be_bytes())?;
                socket.write_all(&[0])?; // no wrapper
            }
            _ => return Err(io::ErrorKind::Unsupported.into()),
        }
    }
    Ok(())
}

// One connection per authenticated system_server. Shutdown interrupts even
// an incomplete frame when its Binder endpoint is revoked.
pub(crate) struct Connection {
    cancel: UnixStream,
    worker: Option<JoinHandle<()>>,
}

impl Connection {
    pub(crate) fn open(slot: &mut Option<Self>, control: &UnixStream) -> io::Result<UnixStream> {
        if slot
            .as_ref()
            .and_then(|s| s.worker.as_ref())
            .is_some_and(|w| !w.is_finished())
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let (server, client) = UnixStream::pair()?;
        let cancel = server.try_clone()?;
        let control = control.try_clone()?;
        let timeout = Some(std::time::Duration::from_secs(5));
        control.set_read_timeout(timeout)?;
        control.set_write_timeout(timeout)?;
        let worker = thread::Builder::new()
            .name("zygote-protocol".into())
            .spawn(move || {
                if let Err(error) = serve(&server, control) {
                    eprintln!("zygote: {error}");
                }
                let _ = server.shutdown(Shutdown::Both);
            })?;
        *slot = Some(Self {
            cancel,
            worker: Some(worker),
        });
        Ok(client)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.cancel.shutdown(Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_is_bounded_even_with_fragmented_and_coalesced_writes() {
        let mut bytes = BufReader::with_capacity(1, &b"1\n--query-abi-list\n2\na\nb\n"[..]);
        assert_eq!(command(&mut bytes).unwrap().unwrap(), ["--query-abi-list"]);
        assert_eq!(command(&mut bytes).unwrap().unwrap(), ["a", "b"]);
        assert!(command(&mut bytes).unwrap().is_none());
        for malformed in [
            "0\n",
            "-1\n",
            "16384\n",
            "2\na\n",
            "1\nx",
            "1\nx\0y\n",
            "1\nx\ry\n",
        ] {
            assert!(command(&mut malformed.as_bytes()).is_err());
        }
        assert!(command(&mut format!("1\n{}\n", "x".repeat(MAX_BYTES)).as_bytes()).is_err());
    }
    #[test]
    fn query_and_revoke_incomplete_request() {
        let mut slot = None;
        let (control, _peer) = UnixStream::pair().unwrap();
        let mut client = Connection::open(&mut slot, &control).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        assert!(Connection::open(&mut slot, &control).is_err());
        client
            .write_all(b"1\n--query-abi-list\n2\npartial")
            .unwrap();
        let mut reply = [0; 13];
        client.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"\0\0\0\x09arm64-v8a");
        drop(slot);
        assert_eq!(client.read(&mut reply).unwrap(), 0);
    }
}

#[cfg(test)]
mod admission {
    use super::*;
    fn request() -> Vec<String> {
        SYSTEM_UI.iter().copied().chain([
            "--pkg-data-info-map=android,null,44,com.android.providers.settings,null,47,com.android.location.fused,null,60",
            "android.app.ActivityThread", "seq=6"
        ]).map(str::to_owned).collect()
    }
    #[test]
    fn exact_system_ui_identity_and_sequence_only() {
        assert_eq!(system_ui(&request()), Some([6, 44, 47, 60]));
        for (index, value) in [
            (1, "--setuid=0"),
            (2, "--setgid=2000"),
            (3, "--runtime-flags=0"),
            (7, "--nice-name=system_server"),
            (9, "--app-data-dir=/"),
            (12, "--pkg-data-info-map=android,null,1"),
            (13, "other.Main"),
            (14, "seq=0"),
            (14, "seq=-1"),
        ] {
            let mut args = request();
            args[index] = value.into();
            assert!(system_ui(&args).is_none());
        }
        let mut args = request();
        args.insert(3, "--invoke-with".into());
        assert!(system_ui(&args).is_none());
    }

    #[test]
    fn truncated_pid_retires_the_activation_channel() {
        let (control, mut peer) = UnixStream::pair().unwrap();
        let mut slot = None;
        let mut guest = Connection::open(&mut slot, &control).unwrap();
        let args = request();
        writeln!(guest, "{}", args.len()).unwrap();
        for arg in args {
            writeln!(guest, "{arg}").unwrap();
        }
        peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let mut frame = [0; 32];
        peer.read_exact(&mut frame).unwrap();
        assert_eq!(
            frame.as_slice(),
            [6u64, 44, 47, 60].map(u64::to_le_bytes).concat()
        );
        peer.write_all(&[1, 2]).unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
        // The original control descriptor is still held by the authority.
        assert_eq!(peer.read(&mut frame).unwrap(), 0);
        drop(slot);
        assert_eq!(guest.read(&mut frame).unwrap(), 0);
    }

    #[test]
    fn denied_requests_never_reach_activation() {
        let (control, mut peer) = UnixStream::pair().unwrap();
        let mut slot = None;
        let mut guest = Connection::open(&mut slot, &control).unwrap();
        guest
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        guest.write_all(b"2\n--runtime-args\n--setuid=0\n").unwrap();
        let mut response = [0; 5];
        guest.read_exact(&mut response).unwrap();
        assert_eq!(response, [255, 255, 255, 255, 0]);
        peer.set_nonblocking(true).unwrap();
        assert_eq!(
            peer.read(&mut response).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }
}
