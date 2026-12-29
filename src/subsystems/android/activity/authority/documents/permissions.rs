use super::*;

fn millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as i64)
}

impl Documents {
    /// `records` as [`Self::persist`] wrote them. A damaged line is dropped.
    pub(crate) fn new(records: &[u8], save: SaveGrants) -> Self {
        let entries = String::from_utf8_lossy(records)
            .lines()
            .filter_map(|line| {
                let mut fields = line.splitn(4, '\t');
                let id = fields
                    .next()
                    .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))?;
                let persisted: i32 = fields.next()?.parse().ok()?;
                let since = fields.next()?.parse().ok()?;
                let path = PathBuf::from(fields.next()?);
                (matches!(persisted, 1..=3) && path.is_absolute()).then(|| Document {
                    id: id.into(),
                    path,
                    modes: persisted,
                    persistable: true,
                    persisted,
                    since,
                })
            })
            .take(MAX_DOCUMENTS)
            .collect();
        Self {
            entries,
            save: Some(save),
            asking: None,
        }
    }

    fn persist(&self) -> io::Result<()> {
        let Some(save) = &self.save else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        use std::fmt::Write as _;
        let mut records = String::new();
        for entry in self.entries.iter().filter(|entry| entry.persisted != 0) {
            let path = entry.path.to_str().ok_or(io::ErrorKind::InvalidData)?;
            writeln!(
                records,
                "{}\t{}\t{}\t{path}",
                entry.id, entry.persisted, entry.since
            )
            .expect("writing to a String cannot fail");
        }
        save(records.as_bytes())
    }

    /// The URI of a file the user chose, the same while it stays granted.
    pub(super) fn grant(
        &mut self,
        path: &Path,
        modes: i32,
        persistable: bool,
    ) -> io::Result<String> {
        let path = std::fs::canonicalize(path)?;
        if !std::fs::symlink_metadata(&path)?.is_file()
            || path.to_str().is_none_or(|path| path.contains(['\n', '\t']))
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == path) {
            entry.modes |= modes;
            entry.persistable |= persistable;
            return Ok(format!("{PREFIX}{}", entry.id));
        }
        // Refuse a full persisted table before requesting an id, but keep
        // the transient grant until its replacement can actually be added.
        let evict = if self.entries.len() == MAX_DOCUMENTS {
            let old = (self.entries.iter())
                .position(|entry| entry.persisted == 0)
                .ok_or(io::ErrorKind::QuotaExceeded)?;
            Some(old)
        } else {
            None
        };
        let mut id = [0; 16];
        crate::platforms::process::entropy(&mut id)?;
        let id = format!("{:032x}", u128::from_ne_bytes(id));
        let uri = format!("{PREFIX}{id}");
        if let Some(old) = evict {
            self.entries.remove(old);
        }
        self.entries.push(Document {
            id,
            path,
            modes,
            persistable,
            persisted: 0,
            since: millis(),
        });
        Ok(uri)
    }

    fn index_of(&self, uri: &str) -> Option<usize> {
        let id = uri.strip_prefix(PREFIX)?;
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub(super) fn find(&mut self, uri: &str) -> Option<&mut Document> {
        let at = self.index_of(uri)?;
        Some(&mut self.entries[at])
    }

    pub(super) fn granted(&mut self, uri: &str, modes: i32) -> Result<&mut Document, Refusal> {
        self.find(uri)
            .filter(|entry| entry.modes & modes == modes)
            .ok_or_else(|| {
                Refusal::Exception(
                    EX_SECURITY,
                    "Permission Denial: document not granted".into(),
                )
            })
    }

    /// A document of this session that the app shares again.
    pub(in super::super) fn shared(&mut self, uri: &str) -> io::Result<File> {
        self.open(uri, "r")
            .map_err(|_| io::ErrorKind::PermissionDenied.into())
    }

    pub(super) fn open(&mut self, uri: &str, mode: &str) -> Result<File, Refusal> {
        let (needs, flags) =
            open_mode(mode).ok_or_else(|| Refusal::Exception(2, format!("Bad mode: {mode}")))?;
        let entry = self.granted(uri, needs)?;
        let missing = |_| Refusal::Exception(DB_FILE_NOT_FOUND, "document unavailable".into());
        let file = OpenOptions::new()
            // Even when the guest writes alone. See `Parcel::write_only`.
            .read(true)
            .write(needs & WRITE != 0)
            .custom_flags((flags & !libc::O_ACCMODE) | libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&entry.path)
            .map_err(missing)?;
        if !file.metadata().map_err(missing)?.is_file() {
            return Err(missing(io::ErrorKind::InvalidData.into()));
        }
        Ok(file)
    }

    /// `UriGrantsManagerService` for the documents of this session.
    fn grants(&mut self, call: &Call<'_>, package: &str) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(GRANTS).map_err(malformed)?;
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            TAKE_PERSISTABLE | RELEASE_PERSISTABLE => {
                if request.i32().map_err(malformed)? != 1 {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                let uri = read_uri(&mut request)?;
                let modes = request.i32().map_err(malformed)?;
                let to = request.nullable_string().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if to.is_some_and(|to| to != package) || user != 0 {
                    return Err(denied_grant());
                }
                if modes & !(READ | WRITE) != 0 || modes == 0 {
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_ARGUMENT,
                        format!("Requested flags 0x{modes:x}, but only 0x3 are allowed"),
                    ));
                }
                let at = self.index_of(&uri).ok_or_else(denied_grant)?;
                let entry = &mut self.entries[at];
                let before = (entry.persisted, entry.since);
                if call.code == TAKE_PERSISTABLE {
                    // UriGrantsManagerService requires the entire request
                    // to be covered by one eligible grant before persisting.
                    if !entry.persistable || entry.modes & modes != modes {
                        return Err(denied_grant());
                    }
                    entry.persisted |= modes;
                    entry.since = millis();
                } else {
                    if entry.persisted & modes == 0 {
                        return Err(denied_grant());
                    }
                    entry.persisted &= !modes;
                }
                if let Err(error) = self.persist() {
                    eprintln!("documents: grant not saved: {error}");
                    // persist only borrows the table. Restore both fields
                    // reported by GET_PERMISSIONS at the same position.
                    let entry = &mut self.entries[at];
                    (entry.persisted, entry.since) = before;
                    return Err(Refusal::Exception(
                        EX_ILLEGAL_STATE,
                        "grant not saved".into(),
                    ));
                }
            }
            GET_PERMISSIONS => {
                let name = request.nullable_string().map_err(malformed)?;
                let incoming = request.i32().map_err(malformed)? != 0;
                let persisted = request.i32().map_err(malformed)? != 0;
                finish(&request)?;
                if name.as_deref() != Some(package) {
                    return Err(denied_grant());
                }
                let granted: Vec<_> = (self.entries.iter())
                    .filter(|entry| incoming && (entry.persisted != 0 || !persisted))
                    .collect();
                reply.i32(1).i32(granted.len() as i32);
                if !granted.is_empty() {
                    reply.string("android.content.UriPermission");
                }
                for entry in granted {
                    // writeParcelable names the concrete class of the Uri.
                    reply.i32(1).string("android.net.Uri$StringUri").i32(1);
                    reply.string8(Some(&format!("{PREFIX}{}", entry.id)));
                    let modes = if persisted {
                        entry.persisted
                    } else {
                        entry.modes
                    };
                    reply.i32(modes);
                    // UriPermission.INVALID_TIME.
                    reply.i64(if entry.persisted != 0 {
                        entry.since
                    } else {
                        i64::MIN
                    });
                }
            }
            code => return Err(unanswered(format!("uri grants code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }

    pub(in super::super) fn answer_grants(&mut self, call: &Call<'_>, package: &str) -> Parcel {
        self.grants(call, package)
            .unwrap_or_else(|Refusal::Exception(code, reason)| {
                eprintln!(
                    "documents: refused grant code={} reason={reason:?}",
                    call.code
                );
                let mut reply = Writer::default();
                reply.i32(code).string(&reason).i32(0);
                Parcel::new(reply.bytes, Vec::new())
            })
    }
}

fn denied_grant() -> Refusal {
    Refusal::Exception(
        EX_SECURITY,
        "No persistable permission grants found for the document".into(),
    )
}
