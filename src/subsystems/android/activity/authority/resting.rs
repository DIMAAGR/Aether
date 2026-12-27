//! A session without a window whose first process is not needed yet.
//!
//! r1 starts a process for a component that something asked for. This session
//! owns the process of the first screen of the app from the start. When that
//! is not the process where the app keeps the rest, it stays stopped before it
//! loads anything, and goes on with the first thing that needs it.
use super::*;

/// What starts the process that waits.
pub(crate) type Wake = Option<Box<dyn FnOnce() -> io::Result<()> + Send>>;

const MAX_HELD: usize = 256;

/// Gone once the process is ready.
#[derive(Default)]
pub(super) struct Rest {
    woken: bool,
    held: Vec<(u32, Parcel)>,
}

impl<A: App> ActivityAuthority<'_, A> {
    /// Start the first process, or leave it until something needs it.
    pub(super) fn wake_or_rest(&mut self) -> io::Result<()> {
        let bind = &self.start.bind;
        let default = (bind.info.process_name.as_ref()).unwrap_or(&bind.package_name);
        // Its own providers are published by it alone, and early.
        let rests = self.start.background
            && self.start.spawn.is_some()
            && bind.process_name != *default
            && bind.providers.is_empty();
        if !rests {
            return self.start.wake.take().map_or(Ok(()), |wake| wake());
        }
        if self.start.wake.is_some() {
            self.rest = Some(Rest::default());
            self.admit_neighbors();
        }
        Ok(())
    }

    /// Whether the first process did not start.
    pub(super) fn asleep(&self) -> bool {
        self.rest.as_ref().is_some_and(|rest| !rest.woken)
    }

    /// Whether the app has a process that may use the services of its session.
    pub(super) fn bound(&self) -> bool {
        self.thread.is_some() || self.rest.is_some()
    }

    pub(super) fn wake(&mut self) -> Result<(), Refusal> {
        let Some(rest) = self.rest.as_mut().filter(|rest| !rest.woken) else {
            return Ok(());
        };
        rest.woken = true;
        let woken = (self.start.wake.take()).map_or(Ok(()), |wake| wake());
        woken.map_err(|error| {
            self.state = State::Lost;
            Refusal::Exception(EX_ILLEGAL_STATE, format!("the first process: {error}"))
        })
    }

    /// Keep what the process receives once it is ready.
    pub(super) fn hold(&mut self, code: u32, parcel: Parcel) -> Result<(), Refusal> {
        let rest = self.rest.as_mut().expect("only a process that rests");
        if rest.held.len() >= MAX_HELD {
            let reason = "too much waits for the process".into();
            return Err(Refusal::Exception(EX_ILLEGAL_STATE, reason));
        }
        rest.held.push((code, parcel));
        self.wake()
    }

    /// The process finished its start. Whether it had been resting.
    pub(super) fn rested(&mut self) -> Result<bool, Refusal> {
        let Some(rest) = self.rest.take() else {
            return Ok(false);
        };
        for (code, parcel) in rest.held {
            self.send(code, parcel)?;
        }
        Ok(true)
    }
}
