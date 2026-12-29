//! Peer rendezvous. Sending a name does not authorize a peer. The receiver
//! resolves it through the same discovery path as an outgoing connection.
use super::*;

impl Shared {
    /// Put the other app in the domain of this session.
    pub(super) fn enter(&self, other: &Known) -> io::Result<(u64, Domain, u32)> {
        let role = FixturePrincipal::OtherApp(PeerIdentity::new(&other.package, other.uid)?);
        let (server, client) = UnixStream::pair()?;
        let FixturePrincipal::OtherApp(identity) = role else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let entry = {
            let mut state = self.state();
            let arrivals = (state.arrivals.as_ref()).ok_or_else(|| unavailable("session ended"))?;
            (arrivals.send(Arrival::Neighbor(server, identity)))
                .map_err(|_| unavailable("the domain ended"))?;
            state.issued += 1;
            let entry = state.issued;
            state.channels.push((entry, client.try_clone()?));
            entry
        };
        let entered = Domain::remote(client, role)
            .and_then(|domain| HostClient::new(domain).into_service("activity"));
        match entered {
            Ok((domain, activity)) => Ok((entry, domain, activity)),
            Err(error) => {
                self.leave(entry);
                Err(error)
            }
        }
    }

    pub(super) fn leave(&self, entry: u64) {
        let mut state = self.state();
        if let Some(at) = state.channels.iter().position(|(known, _)| *known == entry) {
            let _ = state.channels.swap_remove(at).1.shutdown(Shutdown::Both);
        }
    }

    /// Bring `other` here, and stay until its bridge ends.
    pub(super) fn call(&self, other: &Known) -> io::Result<()> {
        let directory =
            package_cache::directory(&runtime(&other.package)?.ok_or(io::ErrorKind::NotFound)?)?;
        let limit = Instant::now() + OPENING;
        let (mut child, mut ended) = (None, 0);
        let streams = loop {
            if self.state().arrivals.is_none() {
                return Ok(());
            }
            let answer = match session_meeting::connect(&directory)? {
                Some(session) => greet(session, self.own.package()),
                None => {
                    if child.is_none() {
                        child = Some(open_without_window(&other.package, self.trace)?);
                    }
                    Err(io::ErrorKind::NotConnected.into())
                }
            };
            match answer {
                Ok(streams) => break streams,
                // It was ending. The next one takes its place.
                Err(error) if Instant::now() > limit => return Err(error),
                Err(_) => std::thread::sleep(POLL),
            }
            if let Some(session) = &mut child
                && session.try_wait()?.is_some()
            {
                child = None;
                ended += 1;
                if ended == OPENINGS {
                    return Err(unavailable("it ends while it opens"));
                }
                // Never faster than an app can open and end.
                std::thread::sleep(Duration::from_secs(1));
            }
        };
        let (entry, domain, activity) = self.enter(other)?;
        let result = bridge::offer(&domain, activity, LINK, ARRIVED)
            .and_then(|()| Bridge::new(domain, None, streams, true));
        let result = result.map(|bridge| bridge.run());
        self.leave(entry);
        // It ends by itself when nobody uses it. Only then is it collected.
        if let Some(mut session) = child {
            session.wait()?;
        }
        result
    }

    /// Serve one app that called, until its bridge ends.
    fn receive(&self, mut session: UnixStream) -> io::Result<()> {
        let (package, streams) = greeting(&mut session)?;
        let other = (self
            .app(&package)?
            .filter(|other| other.package != self.own.package()))
        .ok_or_else(|| unavailable("the app that called is not installed"))?;
        self.state().callers.insert(other.package.clone());
        let (entry, domain, activity) = self.enter(&other)?;
        let result = (session.write_all(&[WELCOME]))
            .and_then(|()| Bridge::new(domain, Some(activity), streams, false))
            .map(|bridge| bridge.run());
        self.leave(entry);
        result
    }
}

/// Say who calls and give one end of each stream. The other session attends
/// once the process of its app is ready, and nothing is sent before: macOS
/// empties a socket that travels to a connection that nobody accepted yet.
pub(super) fn greet(mut session: UnixStream, own: &str) -> io::Result<Vec<UnixStream>> {
    let length = u8::try_from(own.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    session.set_read_timeout(Some(OPENING))?;
    expect(&mut session, ATTENDED)?;
    session.write_all(&[length])?;
    session.write_all(own.as_bytes())?;
    let mut streams = Vec::new();
    for _ in 0..bridge::STREAMS {
        let (mine, theirs) = UnixStream::pair()?;
        unix_rights::send_marked_file(session.as_fd(), &File::from(OwnedFd::from(theirs)))?;
        streams.push(mine);
    }
    expect(&mut session, WELCOME)?;
    Ok(streams)
}

pub(super) fn expect(session: &mut UnixStream, byte: u8) -> io::Result<()> {
    let mut answer = [0];
    session.read_exact(&mut answer)?;
    if answer != [byte] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(super) fn greeting(session: &mut UnixStream) -> io::Result<(String, Vec<UnixStream>)> {
    session.write_all(&[ATTENDED])?;
    let mut length = [0];
    session.read_exact(&mut length)?;
    let mut name = vec![0; usize::from(length[0])];
    session.read_exact(&mut name)?;
    let name = String::from_utf8(name)
        .ok()
        .filter(|name| !name.is_empty() && name.len() <= NAME_LIMIT)
        .ok_or(io::ErrorKind::InvalidData)?;
    let streams = (0..bridge::STREAMS)
        .map(|_| {
            let file = unix_rights::receive_marked_descriptor(session.as_fd())?;
            let stream = UnixStream::from(OwnedFd::from(file));
            // Anything that is not a connected socket ends here.
            stream.peer_addr()?;
            Ok(stream)
        })
        .collect::<io::Result<_>>()?;
    Ok((name, streams))
}

/// It does not belong to the caller: others may be using it when this ends.
fn open_without_window(package: &str, trace: bool) -> io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    let mut command = crate::platforms::process::sealed(std::env::current_exe()?);
    command
        .args(["__hosted", "background-session", package])
        .args(trace.then_some("--trace"))
        .env_remove("AETHER_LAUNCHER_PACKAGE")
        .env_remove("AETHER_LAUNCHER_CONTROL")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // Detached shared neighbors write structured logs under target/differential
        // when --trace is set; never keep the caller's stderr pipe open.
        .stderr(Stdio::null());
    command.spawn()
}

/// Entry of the process above.
pub fn open_in_background(package: &str, trace: bool) -> io::Result<bool> {
    if runtime(package)?.is_none() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let logs = if trace {
        LaunchLogs::Full
    } else {
        LaunchLogs::Off
    };
    launch(
        package,
        Environment::Installed,
        Environment::Installed.mode(false),
        Window::Background,
        logs,
        Regime::QuickCore,
    )
}

pub(super) fn attend(meeting: &session_meeting::Meeting, shared: &Arc<Shared>, stopped: &UnixStream) {
    loop {
        match meeting.next(stopped) {
            Ok(None) => return,
            Ok(Some(session)) => {
                let shared = shared.clone();
                let served = std::thread::Builder::new()
                    .name("neighbor".into())
                    .spawn(move || {
                        if let Err(error) = shared.receive(session) {
                            eprintln!("neighbors: a call from another app: {error}");
                        }
                    });
                if let Err(error) = served {
                    eprintln!("neighbors: {error}");
                }
            }
            Err(error) => {
                eprintln!("neighbors: {error}");
                // One that left early costs nothing. Any other error repeats.
                std::thread::sleep(POLL);
            }
        }
    }
}
