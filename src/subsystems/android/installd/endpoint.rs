//! One service loop handles Binder calls and private opening requests.
//! Only the private descriptor can consume an installed-app receipt.
use super::*;

impl Service for Installed<'_> {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        // No Binder transaction can produce the private opening receipt.
        Parcel::new(answer(&mut None, &self.data, call), Vec::new())
    }

    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        let Some(stream) = &mut self.pending else {
            return Ok(None);
        };
        let mut request = [0];
        loop {
            match stream.read(&mut request) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    return Ok(self
                        .pending
                        .as_ref()
                        .map(|s| HostEvent::Readable(s.as_fd())));
                }
                Ok(1) if request[0] == b'O' => break,
                Ok(_) => return Err(io::ErrorKind::PermissionDenied.into()),
                Err(error) => return Err(error),
            }
        }
        let mut stream = self.pending.take().ok_or(io::ErrorKind::NotConnected)?;
        let (ce, de) = self.data.installed_inodes(self.app)?;
        let record = receipt(
            b"OPN1",
            FixturePrincipal::VisualProbe(self.app).uid(),
            i32::from(self.app.target_sdk()),
            ce,
            de,
            self.app.package(),
        );
        stream.write_all(&record)?;
        Ok(None)
    }
}

/// Register with the original Service Manager and answer until the session
/// ends. `storage` becomes the session's `/data`; `seapp_contexts` is the file
/// of the same image as the session policy.
#[doc(hidden)]
pub fn serve(
    channel: UnixStream,
    storage: File,
    seapp_contexts: &str,
    reopen: bool,
    proof: Option<(String, UnixStream)>,
) -> io::Result<()> {
    serve_with_receipt(
        channel,
        storage,
        seapp_contexts,
        reopen,
        proof.map(|(package, stream)| (Receipt::Creation(package), stream)),
    )
}

#[doc(hidden)]
pub fn serve_with_receipt(
    channel: UnixStream,
    storage: File,
    seapp_contexts: &str,
    reopen: bool,
    mut proof: Option<(Receipt, UnixStream)>,
) -> io::Result<()> {
    let volume = if proof.is_some() {
        if !reopen {
            return Err(io::Error::other("receipt requires reopened volume"));
        }
        Some(storage.metadata()?)
    } else {
        None
    };
    if matches!(proof, Some((Receipt::Installed(_), _))) {
        verify_contexts(seapp_contexts.as_bytes())?;
    }
    let contexts = SeappContexts::parse(seapp_contexts)?;
    let (data, prepared) = if reopen {
        let data = layout::reopen(storage)?;
        let prepared = layout::reopened_ce(&data)?;
        (data, prepared)
    } else {
        let data = layout::prepare(storage)?;
        let prepared = layout::prepared_ce(&data)?;
        (data, prepared)
    };
    if prepared {
        println!("installd: internal CE layout verified for user 0");
    }
    let domain = Domain::remote(channel, FixturePrincipal::Installd)?;
    let service = HostService::register(domain, "installd", Stability::System)?;
    if let (Some(meta), Some((_, stream))) = (volume, proof.as_mut()) {
        if !prepared {
            return Err(io::Error::other("missing internal CE layout"));
        }
        stream.write_all(b"ICE1")?;
        stream.write_all(&meta.dev().to_le_bytes())?;
        stream.write_all(&meta.ino().to_le_bytes())?;
    }
    println!("installd: registered");
    let app_data = AppData {
        data,
        contexts,
        authorize: Box::new(|label, class, permissions| {
            service
                .domain()
                .require_initial_access(label, class, permissions)
        }),
    };
    let mut creation = match proof {
        Some((Receipt::Installed(app), stream)) => {
            // Stay on the existing Binder loop until the owner asks to open.
            stream.set_nonblocking(true)?;
            return service.run(&mut Installed {
                data: app_data,
                app,
                pending: Some(stream),
            });
        }
        Some((Receipt::Creation(package), stream)) => Some((package, stream)),
        None => None,
    };
    service.run(&mut |call: &Call<'_>| answer(&mut creation, &app_data, call))
}

/// Observe the service as one participant of the session sees it: None when the
/// Service Manager hides it, or the status `invalidateMounts` answered.
#[doc(hidden)]
pub fn observe(channel: UnixStream, principal: FixturePrincipal) -> io::Result<Option<i32>> {
    let client = HostClient::new(Domain::remote(channel, principal)?);
    client
        .call_by_name("installd", DESCRIPTOR, transaction("invalidateMounts"))?
        .map(|reply| Reader::new(&reply).i32())
        .transpose()
}
