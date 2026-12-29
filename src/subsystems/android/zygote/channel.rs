//! One connection owns the worker and retires a partially exchanged control frame.
use super::{
    Connection,
    profile::{command, probe, system_ui, without_disabled_changes},
};
use std::{
    io::{self, BufReader, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    thread,
};

const ABI: &[u8] = b"arm64-v8a"; // The only ABI admitted by the ARM64 worker.

/// Darwin may reject SHUT_RDWR when a client has already sent EOF.
/// Close the write direction first so the peer can drain the reply even
/// while the worker slot or supervisor retains a duplicate descriptor.
fn retire(socket: &UnixStream) {
    let _ = socket.shutdown(Shutdown::Write);
    let _ = socket.shutdown(Shutdown::Read);
}

fn exchange(control: &mut UnixStream, request: [u64; 4]) -> io::Result<i32> {
    let mut result = [0; 4];
    let mut frame = [0; 32];
    for (slot, word) in frame.chunks_exact_mut(8).zip(request) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
    if let Err(error) = control
        .write_all(&frame)
        .and_then(|()| control.read_exact(&mut result))
    {
        // A partial frame must never leak into the next connection.
        retire(control);
        return Err(error);
    }
    Ok(i32::from_le_bytes(result))
}

fn serve(mut socket: &UnixStream, mut control: UnixStream) -> io::Result<()> {
    let mut input = BufReader::new(crate::platforms::unix_stream::Interruptible(socket));
    while let Some(args) = command(&mut input)? {
        match args.as_slice() {
            [arg] if arg == "--boot-completed" => {
                // Android 15 ZygoteConnection.handleBootCompleted acknowledges
                // before notifying its resident VM. This session has no fork
                // parent VM. Retire the boot-only launch grant instead.
                if exchange(&mut control, [0; 4])? != 0 {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                socket.write_all(&0i32.to_be_bytes())?;
            }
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
                let admitted = without_disabled_changes(args);
                let pid = if let Some(request) = admitted
                    .as_deref()
                    .and_then(|args| system_ui(args).or_else(|| probe(args)))
                {
                    let pid = exchange(&mut control, request)?;
                    if pid <= 0 { -1 } else { pid }
                } else {
                    // Arguments may carry private data. A closed diagnostic
                    // sink must not prevent the negative PID reaching the client.
                    let _ = writeln!(io::stderr(), "level=WARN event=zygote.refused");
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
                    let _ = writeln!(
                        io::stderr(),
                        "level=WARN event=zygote.channel kind={:?}",
                        error.kind()
                    );
                }
                retire(&server);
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
