//! Decode the complete transaction before the compositor can apply it.
use super::*;

impl Focus {
    pub(in super::super) fn parcel(&self) -> crate::subsystems::android::binder::Parcel {
        let mut w = Writer::default();
        let mut offsets = Vec::new();
        w.interface("android.os.IInputFlinger").parcelable(|w| {
            match self.token {
                Some(token) => w.handle(&mut offsets, token),
                None => w.null_binder(),
            }
            w.string(&self.name).i64(self.timestamp).i32(0);
        });
        crate::subsystems::android::binder::Parcel::new(w.bytes, offsets)
    }
}

pub(super) fn focus_request(r: &mut Reader<'_>) -> io::Result<Option<Focus>> {
    match r.i32()? {
        0 => return Ok(None),
        1 if r.i32()? == 1 => {}
        _ => return Err(unsupported()),
    }
    let start = r.position();
    let size = r.i32()?;
    let token = r.nullable_handle()?;
    let name = r.string()?;
    let timestamp = r.i64()?;
    if r.i32()? != 0
        || name.len() > 512
        || timestamp < 0
        || token == Some(0)
        || r.position() - start != size as u64
    {
        return Err(invalid());
    }
    Ok(Some(Focus {
        token,
        name,
        timestamp,
    }))
}

// Android 15 ISurfaceComposer.h, called only after the UID and SELinux
// domain checks in apply_transaction. Both early and late schedules use
// the same zero advance on this fixed-cadence display. Never request a
// pulse for a scheduling hint. Animation and unknown bits stay unsupported.
pub(super) fn fixed_schedule(flags: i32) -> io::Result<()> {
    const EARLY_START: i32 = 0x08;
    const EARLY_END: i32 = 0x10;
    const ONE_WAY: i32 = 0x20;
    if flags & !(EARLY_START | EARLY_END | ONE_WAY) != 0 {
        eprintln!("surfaceflinger: schedule flags={flags:#x}");
        return Err(unsupported());
    }
    Ok(())
}

pub(in super::super) fn transaction(
    r: &mut Reader<'_>,
    display: super::super::DisplayConfiguration,
    interactive: bool,
    headless: bool,
) -> io::Result<Transaction> {
    if blob_with_size(r)?.len() != 40 {
        return Err(invalid());
    }
    let mut completion = None;
    let layers = r.list(|r| layer(r, &mut completion, display, headless))?;
    match r.i32()? {
        0 => {}
        1 => display_state(r, display)?,
        _ => return Err(unsupported()),
    }
    let schedule = r.i32()?;
    // eAnimation is attached to WMS leash updates, not to a new producer.
    // Only an admitted interactive display can accept this schedule.
    if !interactive || schedule != 2 {
        fixed_schedule(schedule)?;
    }
    r.binder_token()?;
    let focus = focus_request(r)?;
    empty(r)?; // window info reporting
    let desired = r.i64()?;
    let automatic = r.i32()?;
    if desired != 0 || automatic != 1 {
        eprintln!("surfaceflinger: desired={desired} auto={automatic}");
        return Err(unsupported());
    }
    empty(r)?; // uncache buffer commands
    let listeners = r.i32()?;
    if !matches!(listeners, 0 | 1) || (completion.is_some() && listeners == 0) {
        return Err(invalid());
    }
    empty(r)?; // transaction callbacks
    r.i64()?; // transaction id
    // Consume and validate every merged transaction ID. The compositor
    // doesn't retain the IDs, so the list only collects zero-sized values.
    r.list(|reader| reader.i64().map(drop))?;
    if !r.is_empty() {
        return Err(invalid());
    }
    Ok(Transaction {
        layers,
        focus,
        completion,
    })
}
