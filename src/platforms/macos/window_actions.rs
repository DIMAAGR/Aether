//! Private datagrams between the foreground authority and its AppKit window.
//! Neither endpoint enters the Android process. One request is outstanding.
#[cfg(any(test, feature = "keystore"))]
use std::time::Duration;
use std::{
    ffi::OsStr,
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::{
            ffi::OsStrExt,
            net::{UnixDatagram, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// The panel that is up. Its answer is the only thing left to read.
#[derive(Clone, Copy, PartialEq)]
enum Sheet {
    Language,
    Document,
    Permission,
    Account,
    /// Aether Settings, in front of the window until the user is back.
    Settings,
}

/// What a file panel offers.
pub(crate) enum Panel<'a> {
    /// Choose an existing file of one of these MIME types.
    Open(&'a [String]),
    /// Choose where a file of this type goes, with a suggested name.
    Save(&'a str, &'a str),
}

pub(crate) enum Choice {
    /// `u16::MAX` when the user cancelled.
    Language(u16),
    Document(Option<PathBuf>),
    /// `None` when the window went away without an answer.
    Permission(Option<bool>),
    /// The place in the list, or `u16::MAX` when the user cancelled.
    Account(u16),
    /// The user is back at the window.
    Settings,
}

/// Where the answer to a question stays, which the sheet tells the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kept {
    WhileOpen = 0,
    InSettings = 1,
    /// With an account, until the user takes it back or the account goes.
    ForAccount = 2,
}

pub(crate) struct WindowActions {
    socket: Option<UnixDatagram>,
    sheet: Option<Sheet>,
    /// The launcher of the app reads the standard output of the Core. What
    /// the user did with a notification comes back here.
    launcher: Option<UnixDatagram>,
    /// The window only opens with its first picture.
    later: Option<Later>,
}

/// How to tell whether there is a window to talk to. The first picture stays
/// unread in `pictures` until the window opens, and `opened` is set before.
pub(crate) struct Later {
    pub(crate) pictures: UnixStream,
    pub(crate) opened: Arc<AtomicBool>,
}

/// What the user did with the notification of this number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reply {
    Tapped(u64),
    Dismissed(u64),
    Button(u64, u8),
}

impl Reply {
    /// The number, most significant byte first, and the kind.
    pub(crate) const SIZE: usize = 9;

    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let (number, [kind]) = bytes.split_first_chunk::<8>()? else {
            return None;
        };
        let number = u64::from_be_bytes(*number);
        match kind {
            0 => Some(Self::Tapped(number)),
            1 => Some(Self::Dismissed(number)),
            2..=4 => Some(Self::Button(number, kind - 2)),
            _ => None,
        }
    }
}

const MAX_TEXT: usize = 4095;
/// A piece of a share: `net.local.dgram.maxdgram` is 2048.
const MAX_PIECE: usize = 2000;
/// What fits in a share, sent in pieces.
const MAX_SHARE: usize = 256 * 1024;

impl WindowActions {
    #[cfg(any(test, feature = "keystore"))]
    pub(crate) fn pair() -> io::Result<(Self, UnixDatagram)> {
        let (owner, window) = UnixDatagram::pair()?;
        owner.set_write_timeout(Some(Duration::from_secs(1)))?;
        owner.set_read_timeout(Some(Duration::from_secs(3)))?;
        Ok((
            Self {
                socket: Some(owner),
                sheet: None,
                launcher: None,
                later: None,
            },
            window,
        ))
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn opens_later(&mut self, later: Later) {
        self.later = Some(later);
    }

    /// Whether a window is there, or on its way to show a picture.
    pub(crate) fn is_open(&mut self) -> bool {
        let Some(later) = &self.later else {
            return true;
        };
        // In this order. The window reads the picture only after `opened`.
        let open = super::fd_events::pipe_has_data(later.pictures.as_fd()).unwrap_or(false)
            || later.opened.load(Ordering::SeqCst);
        if open {
            self.later = None;
        }
        open
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn launched(&mut self) -> io::Result<UnixDatagram> {
        let (owner, launcher) = UnixDatagram::pair()?;
        owner.set_nonblocking(true)?;
        launcher.set_nonblocking(true)?;
        self.launcher = Some(owner);
        Ok(launcher)
    }

    pub(crate) fn notices(&self) -> Option<BorrowedFd<'_>> {
        self.launcher.as_ref().map(AsFd::as_fd)
    }

    /// The next answer to a notification, if there is one.
    pub(crate) fn reply(&mut self) -> io::Result<Option<Reply>> {
        if let Some(launcher) = &self.launcher {
            let mut bytes = [0; Reply::SIZE + 1];
            return match launcher.recv(&mut bytes) {
                Ok(size) => (Reply::decode(&bytes[..size]).map(Some))
                    .ok_or(io::ErrorKind::InvalidData.into()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
                Err(e) => Err(e),
            };
        }
        Ok(None)
    }

    /// Hand a notification to the launcher, which owns the name and the icon
    /// that the Mac shows. `false` without one.
    pub(crate) fn notify<'a>(
        &mut self,
        id: u64,
        alert: bool,
        sticky: bool,
        texts: [&'a String; 2],
        buttons: impl Iterator<Item = &'a String>,
    ) -> io::Result<bool> {
        self.tell(|| notice_line(id, alert, sticky, texts, buttons))
    }

    pub(crate) fn withdraw(&mut self, id: u64) -> io::Result<bool> {
        self.tell(|| format!("AETHER_NOTICE_END {id}\n"))
    }

    fn tell(&self, make_line: impl FnOnce() -> String) -> io::Result<bool> {
        use io::Write;
        if self.launcher.is_none() {
            return Ok(false);
        }
        // Encode only for a live destination, before taking the stdout lock.
        let line = make_line();
        let mut pipe = io::stdout().lock();
        pipe.write_all(line.as_bytes())?;
        pipe.flush()?;
        Ok(true)
    }

    pub(crate) fn open_web(&mut self, url: &str) -> io::Result<bool> {
        self.request(1, url)
    }

    pub(crate) fn toast(&mut self, text: &str, long: bool) -> io::Result<bool> {
        self.request(if long { 3 } else { 2 }, text)
    }

    pub(crate) fn hide_toast(&mut self) -> io::Result<bool> {
        self.request(4, "")
    }

    /// Ask the window to close as if the user had closed it.
    pub(crate) fn close(&mut self) -> io::Result<bool> {
        // An app may leave while the user is still in the settings.
        if self.sheet == Some(Sheet::Settings) {
            self.sheet = None;
        }
        self.request(6, "")
    }

    pub(crate) fn choose_language(
        &mut self,
        selected: usize,
        languages: &[String],
    ) -> io::Result<bool> {
        if languages.is_empty()
            || selected > languages.len()
            || languages
                .iter()
                .any(|tag| tag.is_empty() || tag.contains('\n'))
        {
            return Ok(false);
        }
        let text = format!("{selected}\n{}", languages.join("\n"));
        self.request_sheet(Sheet::Language, 5, &text)
    }

    /// Offer `text` to the applications of the Mac. The user picks one, or none.
    pub(crate) fn share(&mut self, text: &str) -> io::Result<bool> {
        if text.is_empty() || text.len() > MAX_SHARE || text.contains('\0') {
            return Ok(false);
        }
        let Some(rest) = self.send_pieces(text)? else {
            return Ok(false);
        };
        self.request(7, rest)
    }

    /// Take the click that the share of this many files needs. The files are
    /// copied only after it.
    pub(crate) fn claim_share(&mut self, files: usize) -> io::Result<bool> {
        self.request(13, &files.to_string())
    }

    /// Offer the files of `folder`, and the text beside them, to the Mac.
    pub(crate) fn share_files(&mut self, text: Option<&str>, folder: &Path) -> io::Result<bool> {
        let folder = folder.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        let text = text.unwrap_or_default();
        if text.len() > MAX_SHARE || text.contains('\0') {
            return Ok(false);
        }
        let last = match self.send_pieces(text)? {
            None => return Ok(false),
            Some(last) => last,
        };
        if !last.is_empty() && !self.request(10, last)? {
            return Ok(false);
        }
        self.request(14, folder)
    }

    /// Show the only file of `folder` in a program of the Mac: the usual one,
    /// or the one that the user chooses. `false` when none can show it.
    pub(crate) fn view_file(
        &mut self,
        folder: &Path,
        kind: &str,
        choose: bool,
    ) -> io::Result<bool> {
        let folder = folder.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        self.request(15, &format!("{}\n{kind}\n{folder}", u8::from(choose)))
    }

    /// Open the staged APK inside `folder` with Aether Installer for explicit
    /// user review and confirmation. Never installs silently.
    pub(crate) fn open_installer(&mut self, folder: &Path) -> io::Result<bool> {
        let folder = folder.to_str().ok_or(io::ErrorKind::InvalidInput)?;
        self.request(16, folder)
    }

    /// All but the last piece, which is returned.
    fn send_pieces<'a>(&mut self, text: &'a str) -> io::Result<Option<&'a str>> {
        let mut rest = text;
        while rest.len() > MAX_PIECE {
            let at = (0..=MAX_PIECE)
                .rev()
                .find(|at| rest.is_char_boundary(*at))
                .unwrap_or(0);
            if !self.request(10, &rest[..at])? {
                return Ok(None);
            }
            rest = &rest[at..];
        }
        Ok(Some(rest))
    }

    /// Put a file panel over the window. The answer comes as a selection.
    pub(crate) fn choose_document(&mut self, panel: Panel<'_>) -> io::Result<bool> {
        let (kind, text) = match panel {
            Panel::Open(types) => (8, types.join("\n")),
            Panel::Save(kind, name) => (9, format!("{kind}\n{}", name.replace(['\n', '/'], " "))),
        };
        self.request_sheet(Sheet::Document, kind, &text)
    }

    /// Ask whether the app may do what `purpose` says.
    pub(crate) fn ask_permission(
        &mut self,
        kept: Kept,
        app: &str,
        purpose: &str,
        delivered: bool,
    ) -> io::Result<bool> {
        // The app chose its name. It stays one short line.
        let app: String = (app.chars().filter(|c| !c.is_control()).take(80)).collect();
        let text = format!(
            "{}\n{app}\n{purpose}\n{}",
            kept as u8,
            u8::from(delivered)
        );
        self.request_sheet(Sheet::Permission, 11, &text)
    }

    /// Ask which of the accounts `app` gets. Each label is one line.
    pub(crate) fn choose_account(&mut self, app: &str, labels: &[String]) -> io::Result<bool> {
        if labels.is_empty() || labels.iter().any(|label| label.contains('\n')) {
            return Ok(false);
        }
        let app: String = (app.chars().filter(|c| !c.is_control()).take(80)).collect();
        let text = format!("{app}\n{}", labels.join("\n"));
        self.request_sheet(Sheet::Account, 17, &text)
    }

    /// Open the page of this installed app in Aether Settings.
    pub(crate) fn open_settings(&mut self, package: &str) -> io::Result<bool> {
        self.open_settings_for(package, None)
    }

    /// Open the page of this installed app in Aether Settings with an optional
    /// reason tag (for consent sheet text when requested without a click).
    pub(crate) fn open_settings_for(
        &mut self,
        package: &str,
        reason: Option<&str>,
    ) -> io::Result<bool> {
        let payload = match reason {
            Some(tag) if !tag.is_empty() => format!("{package}\n{tag}"),
            _ => package.to_owned(),
        };
        self.request_sheet(Sheet::Settings, 12, &payload)
    }

    // A refused request may be competing with a sheet whose answer is
    // already queued. Only an accepted request owns the next selection.
    fn request_sheet(&mut self, sheet: Sheet, kind: u8, text: &str) -> io::Result<bool> {
        let shown = self.request(kind, text)?;
        if shown {
            self.sheet = Some(sheet);
        }
        Ok(shown)
    }

    pub(crate) fn pending(&self) -> Option<BorrowedFd<'_>> {
        self.socket
            .as_ref()
            .filter(|_| self.sheet.is_some())
            .map(AsFd::as_fd)
    }

    // Only the sheet completion writes this answer: a two-byte index, a
    // byte 1 before the path of the file, or one byte for a permission. No second synchronous action can
    // consume it while the sheet is up.
    pub(crate) fn selection(&mut self) -> io::Result<Option<Choice>> {
        let Some(sheet) = self.sheet.take() else {
            return Ok(None);
        };
        let socket = self.socket.take().ok_or(io::ErrorKind::BrokenPipe)?;
        socket.set_nonblocking(true)?;
        let mut bytes = [0; 1026];
        let choice = match socket.recv(&mut bytes) {
            Ok(2) if sheet == Sheet::Language => {
                Some(Choice::Language(u16::from_be_bytes([bytes[0], bytes[1]])))
            }
            Ok(2) if sheet == Sheet::Account => {
                Some(Choice::Account(u16::from_be_bytes([bytes[0], bytes[1]])))
            }
            Ok(1) if sheet == Sheet::Document && bytes[0] == 0 => Some(Choice::Document(None)),
            Ok(size @ 3..=1025) if sheet == Sheet::Document && bytes[..2] == [1, b'/'] => {
                let path = OsStr::from_bytes(&bytes[1..size]);
                Some(Choice::Document(Some(path.into())))
            }
            Ok(1) if sheet == Sheet::Permission && bytes[0] <= 2 => {
                Some(Choice::Permission(match bytes[0] {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                }))
            }
            Ok(1) if sheet == Sheet::Settings && bytes[0] == 3 => Some(Choice::Settings),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
            Err(e) => return Err(e),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        socket.set_nonblocking(false)?;
        self.sheet = choice.is_none().then_some(sheet);
        self.socket = Some(socket);
        Ok(choice)
    }

    fn request(&mut self, kind: u8, text: &str) -> io::Result<bool> {
        if (!matches!(kind, 4 | 6) && text.is_empty())
            || text.len() > MAX_TEXT
            || text.contains('\0')
        {
            return Ok(false);
        }
        if self.sheet.is_some() {
            return Ok(false);
        }
        // Nobody would answer.
        if !self.is_open() {
            return Ok(false);
        }
        // Revoke on timeout or malformed reply. Never reuse a late receipt.
        let Some(socket) = self.socket.take() else {
            return Ok(false);
        };
        let mut message = Vec::with_capacity(text.len() + 1);
        message.push(kind);
        message.extend_from_slice(text.as_bytes());
        if socket.send(&message)? != message.len() {
            return Err(io::ErrorKind::WriteZero.into());
        }
        let mut receipt = [0; 2];
        if socket.recv(&mut receipt)? != 1 || receipt[0] > 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.socket = Some(socket);
        Ok(receipt[0] == 1)
    }
}

/// The app wrote the texts. In hexadecimal none can end the line or start
/// another one.
fn notice_line<'a>(
    id: u64,
    alert: bool,
    sticky: bool,
    texts: [&'a String; 2],
    buttons: impl Iterator<Item = &'a String>,
) -> String {
    use std::fmt::Write;
    let (alert, sticky) = (u8::from(alert), u8::from(sticky));
    let mut line = format!("AETHER_NOTICE {id} {alert} {sticky}");
    for text in texts.into_iter().chain(buttons) {
        line.push_str(" -");
        for byte in text.bytes() {
            let _ = write!(line, "{byte:02x}");
        }
    }
    line.push('\n');
    line
}

#[cfg(all(test, feature = "keystore"))]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_did_not_open_is_not_waited_for() {
        use std::io::{Read, Write};
        let start = std::time::Instant::now();
        let (mut actions, window) = WindowActions::pair().unwrap();
        let (mut display, mut frames) = UnixStream::pair().unwrap();
        let opened = Arc::new(AtomicBool::new(false));
        actions.opens_later(Later {
            pictures: frames.try_clone().unwrap(),
            opened: opened.clone(),
        });
        assert!(!actions.close().unwrap() && !actions.toast("a", false).unwrap());
        assert!(start.elapsed() < Duration::from_secs(1));
        window.set_nonblocking(true).unwrap();
        assert!(window.recv(&mut [0; 8]).is_err(), "nothing was asked");
        // The picture is there, or a window already took it.
        display.write_all(b"picture").unwrap();
        frames.read_exact(&mut [0; 7]).unwrap();
        assert!(!actions.is_open());
        opened.store(true, Ordering::SeqCst);
        assert!(actions.is_open());
        window.send(&[1]).unwrap();
        assert!(actions.close().unwrap(), "the channel was not lost");

        let (mut actions, _window) = WindowActions::pair().unwrap();
        actions.opens_later(Later {
            pictures: frames,
            opened: Arc::default(),
        });
        display.write_all(b"picture").unwrap();
        assert!(actions.is_open());
    }

    #[test]
    fn a_notice_is_one_line_whatever_the_app_wrote() {
        let texts = [&"a\nAETHER_NOTICE_END 1".to_owned(), &String::new()];
        let line = notice_line(7, true, false, texts, ["é".to_owned()].iter());
        assert_eq!(line.matches('\n').count(), 1);
        assert!(line.starts_with("AETHER_NOTICE 7 1 0 -610a4145"));
        assert!(line.ends_with(" - -c3a9\n"));
        assert!(!WindowActions::pair().unwrap().0.withdraw(1).unwrap());
    }

    #[test]
    fn an_answer_to_a_notice_is_nine_known_bytes() -> io::Result<()> {
        let (mut actions, _window) = WindowActions::pair()?;
        assert!(actions.reply()?.is_none() && actions.notices().is_none());
        let launcher = actions.launched()?;
        assert!(actions.reply()?.is_none() && actions.notices().is_some());
        for (kind, expected) in [
            (0, Reply::Tapped(258)),
            (1, Reply::Dismissed(258)),
            (4, Reply::Button(258, 2)),
        ] {
            launcher.send(&[0, 0, 0, 0, 0, 0, 1, 2, kind])?;
            assert_eq!(actions.reply()?, Some(expected));
        }
        for wrong in [&[0; 8][..], &[0; 10], &[0, 0, 0, 0, 0, 0, 1, 2, 5]] {
            launcher.send(wrong)?;
            assert!(actions.reply().is_err(), "{wrong:?}");
        }
        Ok(())
    }

    #[test]
    fn sheet_receipts_are_exclusive_and_cancellation_releases_the_channel() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        let tags = ["pt-BR".into(), "en".into()];
        for choice in [u16::MAX, 0, 2] {
            window.send(&[1])?;
            assert!(actions.choose_language(1, &tags)?);
            let mut buf = [0; 32];
            let size = window.recv(&mut buf)?;
            assert_eq!(&buf[..size], b"\x051\npt-BR\nen");
            assert!(actions.pending().is_some());
            assert!(!actions.open_web("test")?);
            assert!(actions.selection()?.is_none());
            window.send(&choice.to_be_bytes())?;
            assert!(matches!(actions.selection()?, Some(Choice::Language(n)) if n == choice));
            assert!(actions.pending().is_none());
        }
        Ok(())
    }

    #[test]
    fn the_settings_hold_the_channel_until_the_user_is_back() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        window.send(&[0])?;
        assert!(!actions.open_settings("dev.app")?);
        assert!(actions.pending().is_none());
        window.send(&[1])?;
        assert!(actions.open_settings("dev.app")?);
        assert!(!actions.toast("behind", false)?);
        assert!(actions.selection()?.is_none());
        window.send(&[3])?;
        assert!(matches!(actions.selection()?, Some(Choice::Settings)));
        assert!(actions.pending().is_none());
        // An app may still leave before that.
        window.send(&[1])?;
        assert!(actions.open_settings("dev.app")?);
        window.send(&[1])?;
        assert!(actions.close()?);
        assert!(actions.pending().is_none());
        // Any other answer revokes the channel.
        window.send(&[1])?;
        assert!(actions.open_settings("dev.app")?);
        window.send(&[1])?;
        assert!(actions.selection().is_err() && !actions.close()?);
        Ok(())
    }

    #[test]
    fn open_settings_for_carries_optional_reason_tag() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        window.send(&[1])?;
        assert!(actions.open_settings_for("dev.app", Some("all_files"))?);
        let mut buf = [0; 64];
        let size = window.recv(&mut buf)?;
        assert_eq!(&buf[..size], b"\x0cdev.app\nall_files");
        assert!(actions.pending().is_some());
        window.send(&[3])?;
        assert!(matches!(actions.selection()?, Some(Choice::Settings)));
        assert!(actions.pending().is_none());
        Ok(())
    }

    #[test]
    fn open_installer_sends_staged_folder_on_opcode_16() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        window.send(&[1])?;
        assert!(actions.open_installer(Path::new("/tmp/aether-share-test"))?);
        let mut buf = [0; 64];
        let size = window.recv(&mut buf)?;
        assert_eq!(&buf[..size], b"\x10/tmp/aether-share-test");
        Ok(())
    }

    #[test]
    fn a_file_panel_answers_once_with_an_absolute_path_or_nothing() -> io::Result<()> {
        let types = ["text/plain".into(), "image/*".into()];
        for (answer, expected) in [
            (&b"\x00"[..], Some(None)),
            (b"\x01/tmp/a b.txt", Some(Some("/tmp/a b.txt"))),
            (b"\x01relative", None),
            (b"\x00\x01", None),
        ] {
            let (mut actions, window) = WindowActions::pair()?;
            window.send(&[1])?;
            assert!(actions.choose_document(Panel::Open(&types))?);
            let mut buf = [0; 64];
            let size = window.recv(&mut buf)?;
            assert_eq!(&buf[..size], b"\x08text/plain\nimage/*");
            window.send(answer)?;
            match (actions.selection(), expected) {
                (Ok(Some(Choice::Document(path))), Some(expected)) => {
                    assert_eq!(path, expected.map(PathBuf::from));
                    assert!(actions.pending().is_none());
                }
                (Err(_), None) => assert!(!actions.toast("revoked", false)?),
                _ => panic!("{answer:?}"),
            }
        }
        Ok(())
    }

    #[test]
    fn a_permission_prompt_answers_once_with_one_known_byte() -> io::Result<()> {
        for (answer, expected) in [
            (&b"\x00"[..], Some(None)),
            (b"\x01", Some(Some(true))),
            (b"\x02", Some(Some(false))),
            (b"\x03", None),
            (b"\x01\x01", None),
        ] {
            let (mut actions, window) = WindowActions::pair()?;
            window.send(&[1])?;
            assert!(actions.ask_permission(Kept::InSettings, "Relógio\nfalso", "envie notificações", true)?);
            let mut buf = [0; 64];
            let size = window.recv(&mut buf)?;
            assert_eq!(
                &buf[..size],
                "\x0b1\nRelógiofalso\nenvie notificações\n1".as_bytes()
            );
            assert!(!actions.toast("behind the sheet", false)?);
            window.send(answer)?;
            match (actions.selection(), expected) {
                (Ok(Some(Choice::Permission(allow))), Some(expected)) => {
                    assert_eq!(allow, expected);
                    assert!(actions.pending().is_none());
                }
                (Err(_), None) => assert!(!actions.toast("revoked", false)?),
                _ => panic!("{answer:?}"),
            }
        }
        Ok(())
    }

    #[test]
    fn a_list_of_accounts_answers_with_a_place() -> io::Result<()> {
        for (answer, expected) in [
            (&b"\x00\x01"[..], Some(1)),
            (b"\xff\xff", Some(u16::MAX)),
            (b"\x01", None),
        ] {
            let (mut actions, window) = WindowActions::pair()?;
            assert!(!actions.choose_account("App", &[])?);
            assert!(!actions.choose_account("App", &["a\nb".into()])?);
            window.send(&[1])?;
            assert!(actions.choose_account("A\npp", &["a".into(), "b".into()])?);
            let mut buf = [0; 64];
            let size = window.recv(&mut buf)?;
            assert_eq!(&buf[..size], b"\x11App\na\nb");
            window.send(answer)?;
            match (actions.selection(), expected) {
                (Ok(Some(Choice::Account(place))), Some(expected)) => assert_eq!(place, expected),
                (Err(_), None) => {}
                _ => panic!("{answer:?}"),
            }
        }
        Ok(())
    }

    #[test]
    fn a_long_share_arrives_whole_and_in_order() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        let text = "ação ".repeat(1500);
        let mut whole = Vec::new();
        std::thread::scope(|scope| -> io::Result<()> {
            let peer = scope.spawn(|| -> io::Result<Vec<u8>> {
                let mut bytes = [0; 4097];
                loop {
                    let size = window.recv(&mut bytes)?;
                    whole.extend_from_slice(&bytes[1..size]);
                    window.send(&[1])?;
                    if bytes[0] == 7 {
                        return Ok(whole);
                    }
                    assert_eq!(bytes[0], 10);
                }
            });
            assert!(actions.share(&text)?);
            assert_eq!(peer.join().unwrap()?, text.as_bytes());
            Ok(())
        })?;
        assert!(!actions.share(&"x".repeat(MAX_SHARE + 1))?);
        assert!(!actions.share("")?);
        Ok(())
    }

    #[test]
    fn one_receipt_per_action_and_bad_reply_revokes_the_channel() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        window.set_read_timeout(Some(Duration::from_secs(2)))?;
        std::thread::scope(|scope| -> io::Result<()> {
            let peer = scope.spawn(|| -> io::Result<()> {
                let mut bytes = [0; 32];
                for (expected, reply) in [
                    (&b"\x01web"[..], &b"\x00"[..]),
                    (b"\x02short", b"\x01"),
                    (b"\x04", b"\x01"),
                    (b"\x03long", b"\x01\x01"),
                ] {
                    let n = window.recv(&mut bytes)?;
                    assert_eq!(&bytes[..n], expected);
                    window.send(reply)?;
                }
                Ok(())
            });
            assert!(!actions.open_web(&"x".repeat(4096))?);
            assert!(!actions.toast("embedded\0null", true)?);
            assert!(!actions.open_web("web")?);
            assert!(actions.toast("short", false)?);
            assert!(actions.hide_toast()?);
            assert!(actions.toast("long", true).is_err());
            assert!(!actions.open_web("revoked")?);
            peer.join().unwrap()
        })
    }
}
