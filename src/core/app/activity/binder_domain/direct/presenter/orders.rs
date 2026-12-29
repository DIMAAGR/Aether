//! Frame complete launcher requests before relaying them to the window.
use super::*;

pub(super) fn control(packet: &[u8; 13], pid: u32, presented: bool) -> io::Result<Control> {
    if pid == 0 || packet[1..5] != pid.to_be_bytes() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let empty = packet[5..] == [0; 8];
    match packet[0] {
        7 if !presented && empty => Ok(Control::Presented),
        // The compositor already bounds both dimensions by this producer's
        // complete extent. No second display profile in the controller.
        8 if presented && packet[5..9] != [0; 4] && packet[9..] != [0; 4] => Ok(Control::Resize),
        // The compositor also ends a window that nobody could see.
        9 if empty => Ok(Control::Close),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

impl Orders {
    pub(super) const SESSION: usize = 8;
    pub(super) const LAUNCHER: usize = 9;

    pub(super) fn new(
        session: SessionControl,
        launcher: Option<File>,
        notices: Option<UnixDatagram>,
        announce: bool,
    ) -> io::Result<(Self, File)> {
        let [read, write] = fd_events::pipe(true).map_err(io::Error::from)?;
        fd_events::set_nonblocking(read.as_fd(), false)?;
        let orders = Self {
            session,
            launcher,
            partial: Vec::new(),
            notices,
            window: Some(write.into()),
            announce,
            presented: false,
            closing: false,
        };
        Ok((orders, read.into()))
    }

    pub(super) fn watch(&self, queue: &fd_events::ReadQueue) -> io::Result<()> {
        queue.change(self.session.as_fd(), Some(Self::SESSION))?;
        match &self.launcher {
            Some(launcher) => queue.change(launcher.as_fd(), Some(Self::LAUNCHER)),
            None => Ok(()),
        }
    }

    /// Whether the window was asked to close.
    pub(super) fn relay(&mut self, queue: &fd_events::ReadQueue, token: usize) -> io::Result<bool> {
        let request = if token == Self::SESSION {
            self.session.request()?
        } else if let Some(launcher) = &mut self.launcher {
            let mut bytes = [0; 64];
            let shows = match launcher.read(&mut bytes) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(false),
                Ok(count) if count > 0 => {
                    self.partial.extend_from_slice(&bytes[..count]);
                    answers(&mut self.partial, self.notices.as_ref())
                }
                _ => None,
            };
            match shows {
                Some(show) => show.then_some(Request::Show),
                None => {
                    queue.forget(launcher.as_fd());
                    self.launcher = None;
                    Some(Request::Close)
                }
            }
        } else {
            None
        };
        match request {
            Some(Request::Close) => {
                self.window = None;
                return Ok(true);
            }
            Some(Request::Show) => {
                if let Some(window) = &mut self.window {
                    // A full pipe already holds this request, and a window
                    // that has left is reported by its own channel.
                    let _ = window.write(&[1]);
                }
            }
            None => (),
        }
        Ok(false)
    }
}

/// Take the whole requests of the launcher out of `bytes`: 1 asks for the
/// window, 2 comes before the answer to a notification. Tells whether the
/// window was asked for, or `None` for anything else.
pub(super) fn answers(bytes: &mut Vec<u8>, notices: Option<&UnixDatagram>) -> Option<bool> {
    use crate::platforms::window_actions::Reply;
    let (mut show, mut at) = (false, 0);
    while let Some(kind) = bytes.get(at) {
        at += match kind {
            1 => {
                show = true;
                1
            }
            2 => {
                let Some(answer) = bytes.get(at + 1..at + 1 + Reply::SIZE) else {
                    break;
                };
                Reply::decode(answer)?;
                // The activity may be leaving. Nothing waits for this.
                if let Some(notices) = notices {
                    let _ = notices.send(answer);
                }
                1 + Reply::SIZE
            }
            _ => return None,
        };
    }
    bytes.drain(..at);
    Some(show)
}
