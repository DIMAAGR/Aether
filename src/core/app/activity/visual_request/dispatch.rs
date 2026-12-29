//! The activity coordinator hands over a pinned request and a single adapter
//! channel. Only authorize can start the managed worker. The smaller checks
//! stay inside visual_request so its inline tests can exercise each boundary.
use super::*;

impl VisualRequest {
    pub(super) fn selector(&self, request: &[u8; 81]) -> io::Result<u8> {
        if request[..16] != self.generation
            || &request[16..80] != self.code.app.digest().as_bytes()
            || request[80] != u8::from(self.interactive)
        {
            return Err(DENIED.into());
        }
        // HeadlessServer's private selector 5, or 9 with interactive input.
        // The package and launcher follow from the pinned catalog record.
        Ok(5 + 4 * u8::from(self.interactive))
    }

    // Always consume a fresh frame and recheck the installed link. Ownership
    // is checked by the caller at the specific transitions that require it.
    fn read_dispatch(&self, channel: &mut UnixStream, expected: u8) -> io::Result<()> {
        let mut receipt = [0; 17];
        channel.read_exact(&mut receipt)?;
        self.check_dispatch(&receipt, expected)
    }

    // Separate dispatch to AMS from admission of the actual Zygote worker.
    // The latter must still present matching installed code and CE/DE scope.
    pub(super) fn check_dispatch(&self, receipt: &[u8; 17], selector: u8) -> io::Result<()> {
        if receipt[..16] != self.generation
            || receipt[16] != selector
            || self.code.installed.metadata()?.nlink() != 1
        {
            return Err(DENIED.into());
        }
        Ok(())
    }

    pub(super) fn check_storage(&self, volume: &File, proof: [u8; 56]) -> io::Result<(u64, u64)> {
        let mut fields = proof[16..]
            .chunks_exact(8)
            .map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        let [seq, tag, apk, ce, de] = std::array::from_fn(|_| fields.next().unwrap());
        let pinned = self.code.installed.metadata()?;
        if proof[..16] != self.generation
            || !(1..1 << 63).contains(&seq)
            || tag != self.code.app.tag()
            || apk != pinned.ino()
            || pinned.nlink() != 1
            || ce == de
        {
            return Err(DENIED.into());
        }
        if self.code.data_inodes(volume, &pinned)? != (ce, de) {
            return Err(DENIED.into());
        }
        Ok((ce, de))
    }

    // One owner for the admitted window. The adapter supplies observations,
    // never a different target. No per-input or per-frame traffic.
    pub(super) fn supervise_finish(
        self,
        channel: &mut UnixStream,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
        expected_pid: Option<i32>,
        record: Option<&Record>,
    ) -> io::Result<VisualOutcome> {
        let read = |channel: &mut UnixStream, expected| -> io::Result<(u8, i32)> {
            let mut frame = [0; 21];
            channel.read_exact(&mut frame)?;
            let pid = i32::from_le_bytes(frame[17..].try_into().unwrap());
            if frame[..16] != self.generation
                || !(frame[16] == expected || (expected != b'A' && frame[16] == b'L'))
                || pid <= 0
                || expected_pid.is_some_and(|expected| pid != expected)
                || self.code.installed.metadata()?.nlink() != 1
            {
                return Err(DENIED.into());
            }
            verify_owner(root, volume, owner)?;
            Ok((frame[16], pid))
        };
        let (_, pid) = read(channel, b'A')?;
        channel.write_all(b"A")?;
        // An interactive window can stay open indefinitely. The supervisor
        // closes its only endpoint on cancellation, owner loss or failure.
        channel.set_read_timeout(None)?;
        for stage in *b"FD" {
            let (observed, current) = read(channel, stage)?;
            if current != pid {
                return Err(DENIED.into());
            }
            // Loss consumes this generation and can only report child failure.
            // EOF or a partial message remains a protocol error.
            if observed == b'L' {
                channel.write_all(b"L")?;
                return Ok(VisualOutcome::OwnerLost);
            }
            if stage == b'F'
                && let Some(record) = record
            {
                record.idle();
            }
            channel.set_read_timeout(Some(Duration::from_secs(15)))?;
            channel.write_all(&[stage])?;
        }
        Ok(VisualOutcome::Complete)
    }

    pub(in super::super) fn authorize(
        self,
        channel: &mut UnixStream,
        root: &Path,
        volume: &File,
        owner: &[u8; 16],
        hosted: Option<Hosted<'_>>,
    ) -> io::Result<VisualOutcome> {
        // Planning is not admission. Only the final reply allows the app worker.
        channel.write_all(&self.generation)?;
        let mut request = [0; 81];
        channel.read_exact(&mut request)?;
        let selector = self.selector(&request)?;
        verify_owner(root, volume, owner)?;
        channel.write_all(&[selector])?;
        let witness = if let Some(Hosted {
            logs, decisions, ..
        }) = &hosted
        {
            // The Core holds the volume lock here. Accept no paths, hashes
            // or time values from it. This receipt never authorizes a launch.
            self.read_dispatch(channel, b'C')?;
            verify_owner(root, volume, owner)?;
            let decision = decisions.cache_decision(volume, *owner, logs, Some(&self.code))?;
            channel.write_all(&decision)?;
            self.read_dispatch(channel, b'I')?;
            verify_owner(root, volume, owner)?;
            let witness = decisions.receipt.register(volume)?;
            channel.write_all(b"I")?;
            Some(witness)
        } else {
            None
        };
        self.read_dispatch(channel, selector)?;
        verify_owner(root, volume, owner)?;
        let finished = hosted
            .as_ref()
            .map(|host| {
                host.decisions
                    .dispatch
                    .send(|| self.code.verify_dispatch_target(root, volume, owner))
            })
            .transpose()?;
        channel.write_all(&[3])?;
        let mut proof = [0; 56];
        channel.read_exact(&mut proof)?;
        let (ce, de) = self.check_storage(volume, proof)?;
        if let Some(witness) = witness {
            witness.consume(volume, self.code.app, ce, de)?;
        }
        admit(channel, root, volume, owner)?;
        if let Some(host) = hosted {
            self.read_dispatch(channel, b'J')?;
            reuse::measure(host.decisions.trace, host.logs, "app", || {
                app_snapshot::create(
                    host.logs,
                    &self.code.installed,
                    self.code.splits(),
                    &installed_libraries(volume, self.code.app.package())?,
                    host.projection,
                )
            })?;
            // AMS can ask for a worker while the shell is still returning
            // from Binder. Overlap projection only. Require a successful exit
            // from this generation before publishing the worker.
            finished
                .ok_or(DENIED)?
                .recv_timeout(Duration::from_secs(4))
                .map_err(|error| match error {
                    std::sync::mpsc::RecvTimeoutError::Timeout => io::ErrorKind::TimedOut,
                    std::sync::mpsc::RecvTimeoutError::Disconnected => io::ErrorKind::BrokenPipe,
                })?;
            channel.write_all(b"+")?;
            let seq = u64::from_le_bytes(proof[16..24].try_into().unwrap());
            self.check_storage(volume, proof)?;
            verify_owner(root, volume, owner)?;
            let app = app_worker::ManagedWorker::start(
                channel,
                &host,
                root,
                &self.code.installed,
                self.code.app,
                seq,
                self.interactive,
            )?;
            let pid = app.id();
            return std::thread::scope(|scope| {
                let worker = scope.spawn(move || app.supervise());
                let result = if self.interactive {
                    self.supervise_finish(channel, root, volume, owner, Some(pid), host.record)
                } else {
                    Ok(VisualOutcome::Complete)
                };
                if result.is_err() {
                    // The adapter may have closed only its own direction, and
                    // still waits to end the app that this scope joins.
                    crate::platforms::unix_stream::retire(channel);
                }
                let collected = worker
                    .join()
                    .map_err(|_| io::Error::other("visual worker monitor failed"))?;
                let outcome = result?;
                collected?;
                Ok(outcome)
            });
        }
        if self.interactive {
            return self.supervise_finish(channel, root, volume, owner, None, None);
        }
        Ok(VisualOutcome::Complete)
    }
}
