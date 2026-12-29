//! What the Mac can show of an `android.app.Notification`, read as r1
//! `Notification.writeToParcelImpl` lays it out. Titles and texts live in the
//! extras. A form without a known length, such as a `RemoteViews`, ends the
//! read: what came before it is still shown.
use super::*;
use crate::android::binder::bundle;

pub(super) const AUTO_CANCEL: i32 = 0x10;
pub(super) const FOREGROUND_SERVICE: i32 = 0x40;
const ONGOING: i32 = 0x2;
const ONLY_ALERT_ONCE: i32 = 0x8;
/// Longer texts are cut. The Mac shows a few lines.
const MAX_TITLE: usize = 256;
const MAX_TEXT: usize = 2048;
/// `Notification.MAX_ACTION_BUTTONS`.
const MAX_ACTIONS: usize = 3;

/// A notification on its way to the Mac.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) title: String,
    pub(crate) text: String,
    pub(super) flags: i32,
    pub(super) channel: Option<String>,
    /// The senders of a tap, of a dismissal and of each button.
    pub(crate) content: Option<u64>,
    pub(crate) delete: Option<u64>,
    pub(crate) actions: Vec<(String, u64)>,
}

impl Notice {
    /// It leaves with the app that keeps it up.
    pub(crate) fn sticky(&self) -> bool {
        self.flags & (ONGOING | FOREGROUND_SERVICE) != 0
    }

    pub(super) fn of_service(&self) -> bool {
        self.flags & FOREGROUND_SERVICE != 0
    }

    pub(super) fn alerts_once(&self) -> bool {
        self.sticky() || self.flags & ONLY_ALERT_ONCE != 0
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn unsupported() -> io::Error {
    io::ErrorKind::Unsupported.into()
}

/// Whether a nullable field was written.
fn present(request: &mut Reader<'_>) -> io::Result<bool> {
    match request.i32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid()),
    }
}

/// `count` words, or none when the array is null.
fn words(request: &mut Reader<'_>, width: usize) -> io::Result<()> {
    let count = request.i32()?;
    if count == -1 {
        return Ok(());
    }
    let bytes = usize::try_from(count)
        .ok()
        .and_then(|count| count.checked_mul(width))
        .ok_or_else(invalid)?;
    request.take(bytes).map(drop)
}

/// `Icon.writeToParcel`. The Mac shows the icon of the app instead.
fn icon(request: &mut Reader<'_>) -> io::Result<()> {
    if !present(request)? {
        return Ok(());
    }
    match request.i32()? {
        // Package, id, monochrome and inset.
        2 => {
            request.string()?;
            request.take(12)?;
        }
        4 | 6 => {
            request.string()?;
        }
        // A bitmap or a blob, which may be behind a descriptor.
        _ => return Err(unsupported()),
    }
    if present(request)? {
        request.list(|states| words(states, 4))?;
        words(request, 4)?;
    }
    request.i32().map(drop) // blend mode
}

fn sender(request: &mut Reader<'_>) -> io::Result<Option<u64>> {
    if present(request)? {
        request.nullable_local_binder()
    } else {
        Ok(None)
    }
}

fn no_views(request: &mut Reader<'_>) -> io::Result<()> {
    if present(request)? {
        return Err(unsupported());
    }
    Ok(())
}

/// One line for a title, and no control characters in either.
fn plain(text: &str, limit: usize, lines: bool) -> String {
    // Replacing a control never expands the input. Only truncation can
    // require extra space, since the ellipsis follows the byte limit.
    let extra = if text.len() > limit {
        '…'.len_utf8()
    } else {
        0
    };
    let mut plain = String::with_capacity(text.len().min(limit) + extra);
    for c in text.chars() {
        let c = match c {
            '\n' if lines => c,
            c if c.is_control() => ' ',
            c => c,
        };
        if plain.len() + c.len_utf8() > limit {
            plain.push('…');
            break;
        }
        plain.push(c);
    }
    plain.truncate(plain.trim_end().len());
    plain.drain(..plain.len() - plain.trim_start().len());
    plain
}

fn action(request: &mut Reader<'_>, keep: bool) -> io::Result<Option<(String, u64)>> {
    if !present(request)? {
        return Ok(None);
    }
    icon(request)?;
    let title = bundle::text(request)?;
    let intent = sender(request)?;
    bundle::envelope(request)?;
    // An answer typed into the notification is not offered on the Mac.
    let typed = request.i32()?;
    if typed > 0 {
        return Err(unsupported());
    }
    request.take(16)?;
    // The wire still has to be valid even after filling the host buttons.
    if !keep {
        return Ok(None);
    }
    let Some((title, intent)) = title.zip(intent) else {
        return Ok(None);
    };
    let title = plain(&title, MAX_TITLE, false);
    Ok((!title.is_empty()).then_some((title, intent)))
}

/// The notification and, when a part of it was not read, why.
pub(super) fn read(request: &mut Reader<'_>) -> io::Result<(Notice, Option<io::Error>)> {
    let mut notice = Notice::default();
    head(request, &mut notice)?;
    let rest = tail(request, &mut notice, false).err();
    Ok((notice, rest))
}

fn head(request: &mut Reader<'_>, notice: &mut Notice) -> io::Result<()> {
    if request.i32()? != 1 {
        return Err(unsupported());
    }
    request.nullable_binder_token()?;
    request.take(16)?; // when and creation time
    icon(request)?;
    request.i32()?; // number
    notice.content = sender(request)?;
    notice.delete = sender(request)?;
    if present(request)? {
        bundle::text(request)?; // ticker
    }
    no_views(request)?;
    no_views(request)?;
    icon(request)?;
    request.i32()?; // defaults
    notice.flags = request.i32()?;
    channels::skip_sound(request)?;
    request.i32()?; // stream
    channels::skip_attributes(request)?;
    words(request, 8)?; // vibration
    request.take(16)?; // lights and icon level
    sender(request)?; // full screen
    request.i32()?; // priority
    for _ in 0..3 {
        request.string8()?; // category, group and sort key
    }
    let extras = bundle::envelope(request)?.unwrap_or_default();
    let texts = bundle::legible(extras);
    let find = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| texts.iter().find(|(name, _)| name == key))
            .map(|(_, text)| text.as_str())
            .unwrap_or_default()
    };
    notice.title = plain(
        find(&["android.title", "android.title.big"]),
        MAX_TITLE,
        false,
    );
    notice.text = plain(find(&["android.bigText", "android.text"]), MAX_TEXT, true);
    Ok(())
}

fn tail(request: &mut Reader<'_>, notice: &mut Notice, inner: bool) -> io::Result<()> {
    let count = request.i32()?;
    if count > 64 {
        return Err(invalid());
    }
    let mut actions = Vec::new();
    for _ in 0..count {
        if let Some(item) = action(request, actions.len() < MAX_ACTIONS)? {
            actions.push(item);
        }
    }
    notice.actions = actions;
    no_views(request)?;
    no_views(request)?;
    request.i32()?; // visibility
    if present(request)? {
        // What a locked screen shows instead. The Mac hides texts by itself.
        // It has none of its own, so the depth is fixed.
        if inner {
            return Err(unsupported());
        }
        let mut public = Notice::default();
        head(request, &mut public)?;
        tail(request, &mut public, true)?;
        end(request)?;
    }
    request.i32()?; // color
    if present(request)? {
        notice.channel = request.string8()?;
    }
    Ok(())
}

/// What follows the channel, and the senders that `writeToParcel` lists last.
fn end(request: &mut Reader<'_>) -> io::Result<()> {
    request.take(8)?; // timeout
    if present(request)? {
        request.string8()?; // shortcut
    }
    if present(request)? {
        request.nullable_string()?; // locus
    }
    request.i32()?; // badge
    if present(request)? {
        bundle::text(request)?; // settings
    }
    request.i32()?; // which one of a group alerts
    if present(request)? {
        // A bubble.
        sender(request)?;
        icon(request)?;
        request.take(8)?;
        sender(request)?;
        request.i32()?;
        if present(request)? {
            request.string8()?;
        }
    }
    request.take(8)?; // contextual actions and the delay of a service
    let senders = request.i32()?;
    if senders > 64 {
        return Err(invalid());
    }
    for _ in 0..senders {
        const PARCELABLE: i32 = 4;
        if request.i32()? != PARCELABLE {
            return Err(unsupported());
        }
        let length = usize::try_from(request.i32()?).map_err(|_| invalid())?;
        request.take(length)?;
    }
    Ok(())
}
