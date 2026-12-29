use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// Hand the request to the Mac. The Activity stays on screen, and the
    /// answer of a panel arrives later as its result.
    pub(in super::super) fn ask_host(
        &mut self,
        asked: HostRequest,
        wanted: Option<i32>,
    ) -> Result<i32, Refusal> {
        let token = self.token();
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        let failed = |error| {
            eprintln!("documents: the window did not answer: {error}");
            START_INTENT_NOT_RESOLVED
        };
        let (panel, kind) = match &asked {
            HostRequest::Share(text, files) => {
                let shared = if files.is_empty() {
                    actions.share(text.as_deref().unwrap_or_default())
                } else {
                    self.share_files(text.as_deref(), files)
                };
                return Ok(match shared {
                    Ok(true) => {
                        if let Some(request) = wanted {
                            // ChooserActivity ends without a result.
                            self.deliver(token, request, 0, None)?;
                        }
                        0
                    }
                    Ok(false) => START_ABORTED,
                    Err(error) => failed(error),
                });
            }
            HostRequest::View(uri, kind, choose) => {
                return Ok(match self.view_file(uri, kind, *choose) {
                    Ok(0) => {
                        if let Some(request) = wanted {
                            self.deliver(token, request, 0, None)?;
                        }
                        0
                    }
                    Ok(code) => code,
                    Err(error) => failed(error),
                });
            }
            HostRequest::Open(types) => (Panel::Open(types), Asked::Open),
            HostRequest::Content(types) => (Panel::Open(types), Asked::Content),
            HostRequest::Create(kind, name) => (Panel::Save(kind, name), Asked::Create),
        };
        let Some(request) = wanted else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if self.picker.is_some() || self.documents.asking.is_some() {
            return Ok(START_ABORTED);
        }
        Ok(match actions.choose_document(panel) {
            Ok(true) => {
                self.documents.asking = Some((token, request, kind));
                0
            }
            Ok(false) => START_ABORTED,
            Err(error) => failed(error),
        })
    }

    /// The window claims the click before anything is copied.
    fn share_files(&mut self, text: Option<&str>, files: &[String]) -> io::Result<bool> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(false);
        };
        if !actions.claim_share(files.len())? {
            return Ok(false);
        }
        let folder = self.receive_files(files)?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(false);
        };
        let shown = actions.share_files(text, folder.path())?;
        if shown {
            folder.keep();
        }
        Ok(shown)
    }

    /// A program of the Mac shows a copy of the file, after a click.
    fn view_file(&mut self, uri: &str, kind: &str, choose: bool) -> io::Result<i32> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.claim_share(1)? {
            return Ok(START_ABORTED);
        }
        let folder = self.receive_files(&[uri.to_owned()])?;
        folder.read_only()?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.view_file(folder.path(), kind, choose)? {
            return Ok(START_INTENT_NOT_RESOLVED);
        }
        folder.keep();
        Ok(0)
    }

    /// Stage one APK from a granted `content://` URI and hand it to Aether
    /// Installer for explicit user review and confirmation.
    pub(in super::super) fn install_apk(&mut self, uri: &str) -> io::Result<i32> {
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.claim_share(1)? {
            return Ok(START_ABORTED);
        }
        let folder = self.receive_apk(uri)?;
        let caller = self.start.bind.package_name.clone();
        let _ = super::super::package_installer::write_source_metadata(folder.path(), &caller, 1);
        folder.read_only()?;
        let Some(actions) = &mut self.start.actions else {
            return Ok(START_INTENT_NOT_RESOLVED);
        };
        if !actions.open_installer(folder.path())? {
            return Ok(START_INTENT_NOT_RESOLVED);
        }
        folder.keep();
        Ok(0)
    }

    /// The panel closed. `path` is what the user chose.
    pub(in super::super) fn document_chosen(&mut self, path: Option<PathBuf>) -> io::Result<()> {
        let (token, request, asked) =
            (self.documents.asking.take()).ok_or(io::ErrorKind::InvalidData)?;
        if !self.accepts_host_result(token) {
            return Ok(());
        }
        let answer = path.and_then(|path| match self.hand_over(&path, asked) {
            Ok(intent) => Some(intent),
            Err(error) => {
                eprintln!("documents: chosen file not granted: {error}");
                None
            }
        });
        let code = if answer.is_some() { RESULT_OK } else { 0 };
        if let Err(Refusal::Exception(_, reason)) = self.deliver(token, request, code, answer) {
            eprintln!("documents: result not delivered: {reason}");
        }
        Ok(())
    }

    // The panel can return during a handoff or after the host requested
    // shutdown. Check before creating a file or granting its URI. A covered
    // Activity still owns its result until it starts finishing.
    pub(in super::super) fn accepts_host_result(&self, token: Token) -> bool {
        let Token::Node(node) = token else {
            return false;
        };
        !matches!(self.state, State::Destroying | State::Destroyed | State::Lost)
            && self.drain.as_ref().is_none_or(|drain| drain.deadline.is_none())
            && self.lives(token)
            && !self.leaves(node)
    }

    fn hand_over(&mut self, path: &Path, asked: Asked) -> io::Result<Intent> {
        if asked == Asked::Create {
            // DocumentsUI creates the document before it answers. The panel
            // already asked before replacing one.
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(path)?;
        }
        let modes = if asked == Asked::Content {
            READ
        } else {
            READ | WRITE
        };
        let persistable = asked != Asked::Content;
        let uri = self.documents.grant(path, modes, persistable)?;
        Ok(Intent {
            uri: Some((1, uri)),
            flags: modes | if persistable { PERSISTABLE } else { 0 },
            content_user_hint: -2,
            ..Default::default()
        })
    }

    pub(in super::super) fn deliver(
        &mut self,
        token: Token,
        request: i32,
        code: i32,
        data: Option<Intent>,
    ) -> Result<(), Refusal> {
        let result = ActivityResult {
            who: None,
            request,
            code,
            data: data.map(Box::new),
        };
        self.deliver_result(token, result)
    }

    pub(in super::super) fn deliver_result(
        &mut self,
        token: Token,
        result: ActivityResult,
    ) -> Result<(), Refusal> {
        if self.token() == token && self.state == State::Resumed {
            return self.schedule(&[Item::Result { token, result }]);
        }
        let Token::Node(node) = token else {
            return Err(unanswered("result for another process"));
        };
        // r1 keeps the result of an Activity that is not on top.
        self.task.results.push((node, result));
        Ok(())
    }
}
