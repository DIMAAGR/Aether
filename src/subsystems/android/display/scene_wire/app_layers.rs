//! Android 15 r1 transactions over the layers an app hangs under its window,
//! as a SurfaceView does. Several layers can change together, and one of them
//! may be the window itself with the frame it was merged into.
use super::drawing::{Frame, buffer_data, expect, rect};
use super::*;

const BUFFER_CROP: u64 = 1 << 13;
const COLOR: u64 = 1 << 16;
const BUFFER_TRANSFORM: u64 = 1 << 18;
const INVERSE_TRANSFORM: u64 = 1 << 19;
const BUFFER: u64 = 1 << 21;
const API: u64 = 1 << 26;
use crate::core::constants::android::window::LAYER_DESTINATION as DESTINATION;
const AUTO_REFRESH: u64 = 1 << 44;
/// Hints that change no pixel on one fixed-rate SDR display: transparent
/// region, dataspace, HDR metadata, damage, frame rates, transform hint,
/// HDR headroom and extended brightness.
const HINTS: u64 = 1 << 5
    | FRAME_RATE_CATEGORY
    | 1 << 22
    | 1 << 23
    | 1 << 24
    | 1 << 25
    | FRAME_RATE_SELECTION
    | 1 << 38
    | 1 << 41
    | 1 << 42
    | PRODUCER_DISCONNECT
    | EXTENDED_BRIGHTNESS;
const ALLOWED: u64 = POSITION
    | Z
    | ALPHA
    | MATRIX
    | FLAGS
    | RELATIVE_Z
    | REPARENT
    | CROP
    | CORNER_RADIUS
    | CALLBACKS
    | BUFFER_CROP
    | COLOR
    | BUFFER_TRANSFORM
    | INVERSE_TRANSFORM
    | BUFFER
    | API
    | DESTINATION
    | AUTO_REFRESH
    | HINTS;
/// The changes that a window's own frame may carry.
const WINDOW: u64 = BUFFER
    | CALLBACKS
    | BUFFER_CROP
    | DESTINATION
    | BUFFER_TRANSFORM
    | INVERSE_TRANSFORM
    | API
    | AUTO_REFRESH
    | 1 << 5
    | 1 << 23
    | 1 << 24
    | 1 << 25
    | PRODUCER_DISCONNECT
    | EXTENDED_BRIGHTNESS;

const HIDDEN: u32 = 1;
const OPAQUE: u32 = 2;
const SKIP_SCREENSHOT: u32 = 0x40;
const BACKPRESSURE: u32 = 0x100;
const IGNORE_DESTINATION: u32 = 0x400;
const MAX_STATES: usize = 32;

/// What only an app's layer changes, besides its place in the scene.
#[derive(Debug, Default, PartialEq)]
pub(in crate::subsystems::android::display) struct Content {
    pub(in crate::subsystems::android::display) opaque: Option<bool>,
    pub(in crate::subsystems::android::display) backpressure: Option<bool>,
    pub(in crate::subsystems::android::display) ignore_destination: Option<bool>,
    pub(in crate::subsystems::android::display) color: Option<[f32; 3]>,
    pub(in crate::subsystems::android::display) crop: Option<[i32; 4]>,
    pub(in crate::subsystems::android::display) destination: Option<[i32; 4]>,
}

/// Callback ids with `ON_COMPLETE` 0 or `ON_COMMIT` 1.
pub(in crate::subsystems::android::display) type Callbacks = (u32, Vec<(i64, i32)>);

pub(in crate::subsystems::android::display) struct State {
    pub(in crate::subsystems::android::display) id: LayerId,
    /// The layer is the app's window. It carries a frame and nothing else.
    pub(in crate::subsystems::android::display) window: bool,
    /// The process that `target` named for it.
    pub(in crate::subsystems::android::display) pid: u32,
    pub(in crate::subsystems::android::display) update: Update,
    pub(in crate::subsystems::android::display) content: Content,
    pub(in crate::subsystems::android::display) frame: Option<Frame>,
    /// The frame brought the descriptor of its allocation.
    pub(in crate::subsystems::android::display) inline: bool,
    pub(in crate::subsystems::android::display) callbacks: Option<Callbacks>,
}

pub(in crate::subsystems::android::display) struct AppTransaction {
    pub(in crate::subsystems::android::display) states: Vec<State>,
    /// Buffers the client dropped from its cache, by listener.
    pub(in crate::subsystems::android::display) uncached: Vec<(u32, u64)>,
    /// Callbacks attached to no layer.
    pub(in crate::subsystems::android::display) loose: Vec<Callbacks>,
}

/// Whose layer a transaction names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::subsystems::android::display) enum Target {
    Window(u32),
    App(u32),
}

/// The layers a transaction names, without judging anything else in it. An
/// app's own layer takes the transaction to this parser.
pub(in crate::subsystems::android::display) fn first_target(
    r: &mut Reader<'_>,
) -> io::Result<(usize, Option<LayerId>)> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    let count = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    let first = if count == 0 {
        None
    } else {
        Some(layer_header(r)?.0)
    };
    Ok((count, first))
}

fn callbacks(r: &mut Reader<'_>) -> io::Result<Callbacks> {
    let listener = r.handle()?;
    let ids = r.list(|r| {
        expect(r, 1)?;
        let id = r.i64()?;
        let kind = r.i32()?;
        if id <= 0 || !matches!(kind, 0 | 1) {
            return Err(unsupported());
        }
        Ok((id, kind))
    })?;
    if listener == 0
        || ids.is_empty()
        || ids.len() > 32
        || (1..ids.len()).any(|i| ids[..i].iter().any(|(id, _)| *id == ids[i].0))
    {
        return Err(invalid());
    }
    Ok((listener, ids))
}

/// `shared` is the size of the one region the broker admitted with this call.
fn state(
    r: &mut Reader<'_>,
    shared: &mut Option<u64>,
    target: &impl Fn(LayerId) -> Option<Target>,
    cached: &impl Fn(LayerId, u64) -> Option<(i32, [i32; 2], i32)>,
) -> io::Result<State> {
    let (id, what) = layer_header(r)?;
    let target = target(id).ok_or(ErrorKind::PermissionDenied)?;
    let (window, pid) = match target {
        Target::Window(pid) => (true, pid),
        Target::App(pid) => (false, pid),
    };
    let allowed = if window { WINDOW } else { ALLOWED };
    if what & !allowed != 0
        || what & (Z | RELATIVE_Z) == Z | RELATIVE_Z
        || (window && what & BUFFER == 0)
    {
        eprintln!(
            "surfaceflinger: unsupported app layer changes {what:#x} layer={} window={window}",
            id.sequence()
        );
        return Err(unsupported());
    }
    let position = [float(r)?, float(r)?];
    let z = r.i32()?;
    r.i32()?; // layer stack
    let flags = r.i32()? as u32;
    let mask = r.i32()? as u32;
    let known = HIDDEN
        | OPAQUE
        | SKIP_SCREENSHOT
        | SECURE
        | BACKPRESSURE
        | IGNORE_DESTINATION
        | CAN_OCCLUDE;
    if what & FLAGS != 0 && (mask & !known != 0 || flags & mask & SECURE != 0) {
        eprintln!("surfaceflinger: unsupported app flags={flags:#x} mask={mask:#x}");
        return Err(unsupported());
    }
    let matrix = [float(r)?, float(r)?, float(r)?, float(r)?];
    let layer_crop = rect(r)?;
    let relative = related(r)?;
    let parent = related(r)?;
    let color = [float(r)?, float(r)?, float(r)?];
    let alpha = float(r)?;
    empty(r)?; // input window
    blob(r)?;
    let transform = [r.i32()?, r.i32()?];
    let dataspace = r.i32()?;
    blob(r)?;
    blob(r)?;
    let api = r.i32()?;
    empty(r)?; // sideband
    r.take(64)?;
    let radius = float(r)?;
    r.i32()?;
    expect(r, 1)?;
    empty(r)?; // metadata map
    r.take(24)?;
    let mut listeners = r.list(callbacks)?;
    r.take(8)?; // shadow, frame rate priority
    r.take(28)?; // frame rates
    let hint_and_refresh = [r.i32()?, r.i32()?];
    r.i32()?; // dimming
    empty(r)?;
    r.take(40)?;
    let buffer_crop = rect(r)?;
    let destination = rect(r)?;
    r.take(8)?;
    if what & MATRIX != 0
        && (matrix[1] != 0. || matrix[2] != 0. || matrix[0] <= 0. || matrix[3] <= 0.)
        || what & (BUFFER_TRANSFORM | INVERSE_TRANSFORM) != 0 && transform != [0, 0]
        || what & AUTO_REFRESH != 0 && hint_and_refresh[1] != 0
        || what & API != 0 && !matches!(api, 1 | 2)
        || what & COLOR != 0 && !color.iter().all(|c| (0. ..=1.).contains(c))
        || listeners.len() > 1
        || (what & CALLBACKS == 0) != listeners.is_empty()
    {
        eprintln!(
            "surfaceflinger: unsupported app layer={} matrix={matrix:?} transform={transform:?} api={api} listeners={}",
            id.sequence(),
            listeners.len()
        );
        return Err(unsupported());
    }
    let mut callbacks = listeners.pop();
    let has_buffer = r.i32()?;
    if has_buffer != i32::from(what & BUFFER != 0) {
        return Err(unsupported());
    }
    let mut inline = false;
    let frame = if has_buffer != 0 {
        // A BLAST producer always hears about its own frames.
        let (listener, ids) = callbacks.take().ok_or_else(unsupported)?;
        // The descriptor belongs to the only allocation sent inline.
        let mut peek = r.clone();
        expect(&mut peek, 1)?;
        peek.i32()?;
        inline = peek.i32()? != 0;
        let size = if inline {
            Some(shared.take().ok_or(ErrorKind::PermissionDenied)?)
        } else {
            None
        };
        Some(
            buffer_data(r, pid, size, listener, |buffer| cached(id, buffer))?.frame(
                listener,
                ids,
                dataspace,
                buffer_crop,
                destination,
            ),
        )
    } else {
        None
    };
    expect(r, 1)?;
    if blob_with_size(r)?.len() != 12 {
        return Err(invalid());
    }
    expect(r, 1)?;
    no_binder(r)?;
    r.take(16)?;
    let flag = |bit| (what & FLAGS != 0 && mask & bit != 0).then_some(flags & bit != 0);
    Ok(State {
        id,
        window,
        pid,
        update: Update {
            parent: (what & REPARENT != 0).then_some(parent),
            z: (what & (Z | RELATIVE_Z) != 0)
                .then_some((z, relative.filter(|_| what & RELATIVE_Z != 0))),
            position: (what & POSITION != 0).then_some(position),
            matrix: (what & MATRIX != 0).then_some(matrix),
            crop: (what & CROP != 0).then_some(layer_crop),
            corner_radius: (what & CORNER_RADIUS != 0).then_some(radius),
            alpha: (what & ALPHA != 0).then_some(alpha),
            hidden: flag(HIDDEN),
            ..Update::default()
        },
        content: Content {
            opaque: flag(OPAQUE),
            backpressure: flag(BACKPRESSURE),
            ignore_destination: flag(IGNORE_DESTINATION),
            color: (what & COLOR != 0).then_some(color),
            crop: (what & BUFFER_CROP != 0).then_some(buffer_crop),
            destination: (what & DESTINATION != 0).then_some(destination),
        },
        frame,
        inline,
        callbacks,
    })
}

/// The whole transaction, or nothing. `size` is the one inline allocation the
/// broker matched to its producer.
pub(in crate::subsystems::android::display) fn app_transaction(
    r: &mut Reader<'_>,
    mut size: Option<u64>,
    target: impl Fn(LayerId) -> Option<Target>,
    cached: impl Fn(LayerId, u64) -> Option<(i32, [i32; 2], i32)>,
) -> io::Result<AppTransaction> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    let count = usize::try_from(r.i32()?).map_err(|_| invalid())?;
    if count > MAX_STATES {
        return Err(invalid());
    }
    let mut states: Vec<State> = Vec::with_capacity(count);
    for _ in 0..count {
        let next = state(r, &mut size, &target, &cached)?;
        if states.iter().any(|old| old.id == next.id) {
            return Err(invalid());
        }
        states.push(next);
    }
    if size.is_some() {
        return Err(invalid()); // the descriptor was not used
    }
    empty(r)?; // displays
    fixed_schedule(r.i32()?)?;
    r.binder_token()?;
    empty(r)?; // focus
    empty(r)?; // window info reporting
    if r.i64()? < 0 {
        return Err(invalid());
    }
    r.i32()?; // automatic timestamp
    let uncached = r.list(|r| {
        expect(r, 1)?;
        Ok((r.handle()?, r.i64()? as u64))
    })?;
    if !matches!(r.i32()?, 0 | 1) {
        return Err(invalid());
    }
    let loose = r.list(callbacks)?;
    r.i64()?; // transaction id
    r.list(|r| r.i64())?;
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(AppTransaction {
        states,
        uncached,
        loose,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATTACH: &[u8] = include_bytes!(
        "../../../../../tests/fixtures/surface-transactions/surface-view-attach.parcel"
    );
    const OBJECTS: [u64; 9] = [120, 632, 732, 760, 1360, 1460, 1488, 2088, 2608];

    fn mine(id: LayerId) -> Option<Target> {
        match id.sequence() {
            2 => Some(Target::Window(84)),
            3..=6 => Some(Target::App(84)),
            _ => None,
        }
    }

    fn parse(
        bytes: &[u8],
        size: Option<u64>,
        target: impl Fn(LayerId) -> Option<Target>,
    ) -> io::Result<AppTransaction> {
        let mut r = Reader::with_objects(bytes, &OBJECTS);
        r.interface("android.ui.ISurfaceComposer")?;
        app_transaction(&mut r, size, target, |_, _| None)
    }

    /// Where the 64-bit mask of the state that starts at this binder is.
    fn edit(binder: usize, extra: u64) -> Vec<u8> {
        let mut bytes = ATTACH.to_vec();
        let at = binder + 32; // binder, stability and layer id
        let what = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        bytes[at..at + 8].copy_from_slice(&(what | extra).to_le_bytes());
        bytes
    }

    #[test]
    fn a_surface_view_places_its_layers_below_the_window() {
        let all = parse(ATTACH, None, mine).unwrap();
        let ids: Vec<_> = all.states.iter().map(|s| s.id.sequence()).collect();
        assert_eq!(ids, [5, 4, 6, 3]);
        assert!(all.uncached.is_empty() && all.loose.is_empty());
        let [blast, container, background, bounds] = &all.states[..] else {
            panic!()
        };
        assert_eq!(blast.content.destination, Some([0, 0, 1080, 2400]));
        assert!(blast.frame.is_none() && !blast.window && !blast.inline);
        let below = |state: &State| {
            let (z, relative) = state.update.z.unwrap();
            (z, relative.map(LayerId::sequence))
        };
        assert_eq!(below(container), (-2, Some(2)));
        assert_eq!(below(background), (i32::MIN, Some(2)));
        assert_eq!(container.update.hidden, Some(false));
        assert_eq!(background.content.color, Some([0.; 3]));
        assert_eq!(bounds.update.crop, Some([0, 0, 1080, 2400]));
        let mut r = Reader::with_objects(ATTACH, &OBJECTS);
        r.interface("android.ui.ISurfaceComposer").unwrap();
        let (count, first) = first_target(&mut r).unwrap();
        assert_eq!((count, first.map(LayerId::sequence)), (4, Some(5)));
    }

    #[test]
    fn a_layer_of_someone_else_refuses_the_whole_transaction() {
        for stranger in 3..=6 {
            let target = |id: LayerId| mine(id).filter(|_| id.sequence() != stranger);
            let denied = parse(ATTACH, None, target).err().unwrap();
            assert_eq!(denied.kind(), ErrorKind::PermissionDenied);
        }
    }

    #[test]
    fn an_app_cannot_move_or_hide_its_window_through_this_path() {
        let window = |id: LayerId| {
            Some(if id.sequence() == 4 {
                Target::Window(84)
            } else {
                Target::App(84)
            })
        };
        assert!(parse(ATTACH, None, window).is_err());
    }

    #[test]
    fn unknown_changes_cut_parcels_and_unused_descriptors_are_refused() {
        // Input window, layer stack, sideband, colour transform, blur, trusted
        // overlay, and a buffer or callbacks that the state does not carry.
        for bit in [30, 7, 27, 28, 39, 46, 63, 21, 29] {
            assert!(parse(&edit(120, 1 << bit), None, mine).is_err(), "{bit}");
        }
        assert!(parse(ATTACH, Some(16384), mine).is_err());
        for cut in (0..ATTACH.len()).step_by(4) {
            assert!(parse(&ATTACH[..cut], None, mine).is_err(), "{cut}");
        }
        let mut longer = ATTACH.to_vec();
        longer.extend([0; 4]);
        assert!(parse(&longer, None, mine).is_err());
    }
}
