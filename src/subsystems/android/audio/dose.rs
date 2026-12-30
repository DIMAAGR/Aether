//! Android 15 r1 SoundDoseManager control, without HALs or active processors.
//! An unlisted child Binder belongs to the audioserver and its callback owner.
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use super::{
    Call, EX_BAD_PARCELABLE, EX_ILLEGAL_STATE, EX_SECURITY, EX_UNSUPPORTED_OPERATION, Reader,
    Writer, note, parameters, system_server,
};

pub(super) const GET: u32 = 71;
pub(super) const DESCRIPTOR: &str = "android.media.ISoundDose";
const SET_ENABLED: u32 = 4;
const HAL_SUPPORTED: u32 = 9;

pub(super) fn callback(call: &Call<'_>) -> Result<u32, i32> {
    if !system_server(call) {
        return Err(EX_SECURITY);
    }
    let mut reader = Reader::with_objects(call.parcel, call.objects);
    reader
        .interface(parameters::DESCRIPTOR)
        .map_err(|_| EX_SECURITY)?;
    let handle = reader.handle().map_err(|_| EX_BAD_PARCELABLE)?;
    if call.objects.len() != 1 || handle == 0 || !reader.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(handle)
}

#[derive(Default)]
pub(super) struct Dose {
    generation: u64,
    pub(super) owner: Option<(u32, u32)>,
    enabled: Option<bool>,
}

impl Dose {
    pub(super) fn attach(&mut self, pid: u32, handle: u32) -> Result<u64, i32> {
        if let Some(owner) = self.owner {
            if owner != (pid, handle) {
                return Err(EX_SECURITY);
            }
        } else {
            // Never grant a stale proxy access to a subsequent consumer.
            self.generation = self.generation.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
            self.owner = Some((pid, handle));
        }
        Ok(self.node())
    }

    fn node(&self) -> u64 {
        parameters::NODE + self.generation
    }

    pub(super) fn died(&mut self, handle: u32) {
        if self.owner.is_some_and(|(_, h)| h == handle) {
            self.owner = None;
            self.enabled = None;
        }
    }

    pub(super) fn transact(&mut self, call: &Call<'_>) -> Result<Writer, i32> {
        let (pid, _) = self.owner.ok_or(EX_ILLEGAL_STATE)?;
        // The broker suppresses PID on TF_ONE_WAY but preserves UID, SID and
        // the capability for this exact node in the current Binder domain.
        if call.node != self.node()
            || call.uid != SYSTEM_UID
            || call.security_context != SYSTEM_SERVER_CONTEXT
            || call.pid != if call.code == SET_ENABLED { 0 } else { pid }
        {
            return Err(EX_SECURITY);
        }
        let mut input = Reader::new(call.parcel);
        input.interface(DESCRIPTOR).map_err(|_| EX_SECURITY)?;
        if !call.objects.is_empty() {
            return Err(EX_BAD_PARCELABLE);
        }
        let mut out = Writer::default();
        match call.code {
            SET_ENABLED => {
                let enabled = match input.i32() {
                    Ok(0) => false,
                    Ok(1) => true,
                    _ => return Err(EX_BAD_PARCELABLE),
                };
                if !input.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                // setCsdEnabled updates the gate and pauses/resumes active MEL
                // processors. There are none without an admitted output.
                self.enabled = Some(enabled);
                note(format_args!("audio: dose enabled={enabled}"));
            }
            HAL_SUPPORTED if input.is_empty() => {
                // isSoundDoseHalSupported requires both enabled CSD and a HAL.
                // This audioserver has no device grants.
                out.i32(0).i32(0);
            }
            _ => return Err(EX_UNSUPPORTED_OPERATION),
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dose_is_bound_to_one_authorized_generation() {
        let mut dose = Dose::default();
        let node = dose.attach(7, 4).unwrap();
        assert_eq!(dose.attach(7, 4), Ok(node));
        assert_eq!(dose.attach(8, 5), Err(EX_SECURITY));
        let mut w = Writer::default();
        w.interface(DESCRIPTOR).i32(1);
        let mut tx = Call {
            node,
            code: SET_ENABLED,
            pid: 0,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            parcel: &w.bytes,
            objects: &[],
        };
        dose.transact(&tx).unwrap();
        assert_eq!(dose.enabled, Some(true));
        tx.uid = 2000;
        assert!(matches!(dose.transact(&tx), Err(EX_SECURITY)));
        tx.uid = 1000;
        tx.security_context = b"u:r:shell:s0\0";
        assert!(matches!(dose.transact(&tx), Err(EX_SECURITY)));
        tx.security_context = b"u:r:system_server:s0\0";
        tx.parcel = &w.bytes[..w.bytes.len() - 4];
        assert!(matches!(dose.transact(&tx), Err(EX_BAD_PARCELABLE)));
        tx.code = HAL_SUPPORTED;
        tx.pid = 7;
        assert_eq!(dose.transact(&tx).unwrap().bytes, [0; 8]);
        dose.died(4);
        assert_eq!(dose.enabled, None);
        assert!(matches!(dose.transact(&tx), Err(EX_ILLEGAL_STATE)));
        assert_ne!(dose.attach(7, 4).unwrap(), node);
        assert!(matches!(dose.transact(&tx), Err(EX_SECURITY)));
    }
}
