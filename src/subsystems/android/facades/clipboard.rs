//! The clipboard of one session (r1 `ClipboardService`). The clip stays in
//! memory, belongs to the app that set it and never reaches the host pasteboard.

use crate::core::constants::units::MIB;

use super::*;
use crate::android::binder::FixturePrincipal;

pub(super) const DESCRIPTOR: &str = "android.content.IClipboard";
const LISTENER: &str = "android.content.IOnPrimaryClipChangedListener";
// IClipboard.aidl, Android 15 r1.
const SET: u32 = 1;
const CLEAR: u32 = 3;
pub(super) const GET: u32 = 4;
pub(super) const DESCRIPTION: u32 = 5;
const HAS: u32 = 6;
const ADD_LISTENER: u32 = 7;
const REMOVE_LISTENER: u32 = 8;
const HAS_TEXT: u32 = 9;
const DISPATCH_CHANGED: u32 = 1;
/// A Binder transaction holds less than this.

const MAX_CLIP: usize = MIB as usize;
const MAX_LISTENERS: usize = 32;

/// `SET_CLIP_SOURCE` and access notifications belong to system callers.
pub(super) fn known(code: u32) -> bool {
    matches!(code, SET | CLEAR..=HAS_TEXT)
}

struct Clip {
    /// `ClipData.writeToParcel`, without objects.
    data: Vec<u8>,
    /// Where its `ClipDescription` ends.
    description: usize,
    has_text: bool,
}

#[derive(Default)]
pub(super) struct Clipboard {
    clip: Option<Clip>,
    listeners: Vec<u32>,
}

/// `TextUtils.writeToParcel`: a plain string, or one whose spans end at 0.
/// Returns whether it has characters and whether spans follow.
fn text(reader: &mut Reader<'_>) -> io::Result<(bool, bool)> {
    let kind = reader.i32()?;
    if !matches!(kind, 0 | 1) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let present = reader.string8()?.is_some_and(|value| !value.is_empty());
    let spanned = kind == 0 && reader.i32()? != 0;
    Ok((present, spanned))
}

/// `BaseBundle.writeToParcelInner`: null and empty have no body.
fn bundle(reader: &mut Reader<'_>) -> io::Result<()> {
    let length = reader.i32()?;
    if length > 0 {
        reader.i32()?;
        reader.take(length as usize)?;
    }
    Ok(())
}

/// Keep validation ahead of the context check, but retain no caller bytes
/// until the context has been admitted.
struct ClipFields<'a> {
    bytes: &'a [u8],
    timestamp: usize,
    description: usize,
    has_text: bool,
}

impl<'a> ClipFields<'a> {
    fn read(bytes: &'a [u8]) -> io::Result<Self> {
        let unsupported = || io::Error::from(io::ErrorKind::Unsupported);
        let mut reader = Reader::new(bytes);
        if text(&mut reader)?.1 {
            return Err(unsupported());
        }
        for _ in 0..reader.i32()? {
            reader.nullable_string()?;
        }
        bundle(&mut reader)?;
        let timestamp = reader.position() as usize;
        reader.i64()?;
        reader.i32()?; // styled
        reader.i32()?; // classification status
        bundle(&mut reader)?;
        let description = reader.position() as usize;
        if reader.i32()? != 0 {
            return Err(unsupported()); // icon
        }
        if reader.i32()? <= 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let has_text = text(&mut reader)?.0;
        Ok(Self {
            bytes,
            timestamp,
            description,
            has_text,
        })
    }

    fn store(self) -> Clip {
        // setPrimaryClipInternalLocked stamps the accepted description.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_millis() as i64);
        let mut data = self.bytes.to_vec();
        data[self.timestamp..self.timestamp + 8].copy_from_slice(&now.to_le_bytes());
        Clip {
            data,
            description: self.description,
            has_text: self.has_text,
        }
    }
}

impl Clipboard {
    pub(super) fn answer<A: App>(
        &mut self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let invalid = || malformed(io::ErrorKind::InvalidData.into());
        let mut clip = None;
        let mut listener = None;
        if call.code == SET {
            // The caller fields have one accepted encoding, so they also
            // delimit the opaque ClipData before them.
            let mut tail = Writer::default();
            tail.string(package).i32(-1).i32(0).i32(0);
            let present = request.i32().map_err(malformed)?;
            let rest = request.take(request.remaining()).map_err(malformed)?;
            let data = rest
                .strip_suffix(tail.bytes.as_slice())
                .ok_or_else(outside)?;
            let empty = || Refusal::Exception(EX_ILLEGAL_ARGUMENT, "No items".into());
            if !call.objects.is_empty() || data.len() > MAX_CLIP {
                return Err(unanswered("clip with objects or too large"));
            }
            match present {
                0 if data.is_empty() => return Err(empty()),
                1 => (),
                _ => return Err(invalid()),
            }
            let fields = ClipFields::read(data).map_err(|error| match error.kind() {
                io::ErrorKind::InvalidInput => empty(),
                io::ErrorKind::Unsupported => unanswered("clip with an icon or a styled label"),
                _ => malformed(error),
            })?;
            clip = Some(fields);
        } else {
            if matches!(call.code, ADD_LISTENER | REMOVE_LISTENER) {
                let offset = request.position();
                let handle = request.nullable_handle().map_err(malformed)?;
                listener = Some(handle.filter(|h| *h != 0).ok_or_else(invalid)?);
                if call.objects != [offset] {
                    return Err(invalid());
                }
            } else if !call.objects.is_empty() {
                return Err(invalid());
            }
            let caller = request.nullable_string().map_err(malformed)?;
            let attribution = request.nullable_string().map_err(malformed)?;
            let user = request.i32().map_err(malformed)?;
            let device = request.i32().map_err(malformed)?;
            finish(request)?;
            if caller.as_deref() != Some(package)
                || attribution.is_some()
                || (user, device) != (0, 0)
            {
                return Err(outside());
            }
        }
        if !FixturePrincipal::matches_visual_context(call.security_context) {
            return Err(outside());
        }
        let current = self.clip.as_ref();
        match call.code {
            SET | CLEAR => {
                // r1 leaves an empty clipboard alone when it is cleared.
                if clip.is_some() || current.is_some() {
                    self.clip = clip.map(ClipFields::store);
                    self.changed(app);
                }
            }
            GET | DESCRIPTION => match current {
                Some(clip) => {
                    let end = if call.code == GET {
                        clip.data.len()
                    } else {
                        clip.description
                    };
                    reply.i32(1).bytes.extend_from_slice(&clip.data[..end]);
                }
                None => {
                    reply.i32(0);
                }
            },
            HAS => {
                reply.i32(i32::from(current.is_some()));
            }
            HAS_TEXT => {
                reply.i32(i32::from(current.is_some_and(|clip| clip.has_text)));
            }
            ADD_LISTENER => {
                let handle = listener.ok_or_else(invalid)?;
                if !self.listeners.contains(&handle) {
                    if self.listeners.len() == MAX_LISTENERS {
                        return Err(unanswered("too many clipboard listeners"));
                    }
                    app.watch(handle)
                        .map_err(|_| unanswered("clipboard listener not watched"))?;
                    self.listeners.push(handle);
                }
            }
            REMOVE_LISTENER => {
                let handle = listener.ok_or_else(invalid)?;
                if let Some(at) = self.listeners.iter().position(|h| *h == handle) {
                    self.listeners.remove(at);
                    app.forget(handle, false)
                        .map_err(|_| unanswered("clipboard listener release failed"))?;
                }
            }
            code => return Err(unanswered(format!("clipboard code {code}"))),
        }
        Ok(())
    }

    fn changed<A: App>(&self, app: &A) {
        let Some((&last, first)) = self.listeners.split_last() else {
            return;
        };
        let mut request = Writer::default();
        request.interface(LISTENER);
        let send = |handle, bytes| {
            let parcel = Parcel::new(bytes, Vec::new());
            if let Err(error) = app.send(handle, DISPATCH_CHANGED, parcel) {
                note(format_args!("facades: clipboard listener failed: {error}"));
            }
        };
        // Each send owns its bytes. Move the template into the final delivery.
        for &handle in first {
            send(handle, request.bytes.clone());
        }
        send(last, request.bytes);
    }

    /// Whether the dead binder was one of the listeners.
    pub(super) fn died(&mut self, cookie: u64) -> Option<u32> {
        let at = self
            .listeners
            .iter()
            .position(|h| u64::from(*h) == cookie)?;
        Some(self.listeners.remove(at))
    }

    pub(super) fn release<A: App>(&mut self, app: &A) -> io::Result<()> {
        self.clip = None;
        let mut result = Ok(());
        for handle in self.listeners.drain(..) {
            result = result.and(app.forget(handle, false));
        }
        result
    }
}

fn outside() -> Refusal {
    Refusal::Exception(EX_SECURITY, "clipboard outside session".into())
}
