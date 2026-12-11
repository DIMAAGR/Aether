//! A process-owned IOKit assertion for automatic idle system sleep.
use super::core_foundation::Text;
use std::{
    ffi::{CStr, c_void},
    io,
};

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        kind: *const c_void,
        level: u32,
        name: *const c_void,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

pub(crate) struct IdleSleepAssertion(Option<u32>);

impl IdleSleepAssertion {
    pub(crate) fn acquire() -> io::Result<Self> {
        // IOPMLib.h defines kIOPMAssertionTypePreventUserIdleSystemSleep as this CFString.
        Self::create(c"PreventUserIdleSystemSleep")
    }

    fn create(assertion_type: &CStr) -> io::Result<Self> {
        let kind = Text::new(assertion_type)?;
        let name = Text::new(c"Aether SystemServer partial wake lock")?;
        let mut id = 0;
        // SAFETY: both strings live through the call and the output is writable.
        // kIOPMAssertionLevelOn = 255. IOKit transfers one assertion on success.
        let code =
            unsafe { IOPMAssertionCreateWithName(kind.as_ptr(), 255, name.as_ptr(), &mut id) };
        if code != 0 {
            return Err(io::Error::other(format!(
                "IOPMAssertionCreateWithName returned {code:#x}"
            )));
        }
        Ok(Self(Some(id)))
    }

    pub(crate) fn release(&mut self) -> io::Result<()> {
        if let Some(id) = self.0 {
            // SAFETY: this owner has not released id. Retain ownership on failure.
            let code = unsafe { IOPMAssertionRelease(id) };
            if code != 0 {
                return Err(io::Error::other(format!(
                    "IOPMAssertionRelease returned {code:#x}"
                )));
            }
            self.0 = None;
        }
        Ok(())
    }
}

impl Drop for IdleSleepAssertion {
    fn drop(&mut self) {
        if let Err(error) = self.release() {
            // Each disposable authority serves a single session. Process death
            // revokes its remaining IOKit ownership even when release fails.
            eprintln!("failed to revoke idle sleep assertion: {error}");
            std::process::abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_rejection_does_not_create_an_owner() {
        let result = IdleSleepAssertion::create(c"AetherFixtureUnsupportedAssertionType");
        assert!(result.is_err_and(|error| {
            error
                .to_string()
                .starts_with("IOPMAssertionCreateWithName returned")
        }));
    }
}
