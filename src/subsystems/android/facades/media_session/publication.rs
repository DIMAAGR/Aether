//! Notify controllers and release their handles in session order.
use super::*;

impl Session {
    /// Serialize one body for all current subscribers, none for an idle queue.
    pub(super) fn tell_queue<A: App>(&self, app: &A) {
        if !self.controllers.is_empty() {
            let mut w = Writer::default();
            write_queue(&mut w, self.queue.as_deref());
            self.tell(app, ON_QUEUE_CHANGED, &w.bytes);
        }
    }

    pub(super) fn node(&self, part: u64) -> u64 {
        FIRST_NODE + self.number * PER_SESSION + part
    }

    /// Every controller hears the same bytes, each in a parcel of its own.
    pub(super) fn tell<A: App>(&self, app: &A, code: u32, body: &[u8]) {
        if self.controllers.is_empty() {
            return;
        }
        let mut frame = Writer::default();
        (frame.interface(CONTROLLER_CALLBACK).bytes).extend_from_slice(body);
        for &handle in &self.controllers {
            let parcel = Parcel::new(frame.bytes.clone(), Vec::new());
            if let Err(error) = app.send(handle, code, parcel) {
                note(format_args!("media-session: controller not told: {error}"));
            }
        }
    }

    /// Ask the player for something in the name of the caller.
    pub(super) fn ask<A: App>(
        &self,
        app: &A,
        call: &Call<'_>,
        package: &str,
        code: u32,
        write: impl FnOnce(&mut Writer, &mut Vec<u64>),
    ) {
        if self.ended {
            return;
        }
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(SESSION_CALLBACK)
            .string(package)
            .i32(call.pid as i32)
            .i32(call.uid as i32);
        write(&mut w, &mut objects);
        if let Err(error) = app.send(self.callback, code, Parcel::new(w.bytes, objects)) {
            note(format_args!("media-session: player not asked: {error}"));
        }
    }

    pub(super) fn end<A: App>(&mut self, app: &A, died: bool) -> io::Result<()> {
        if std::mem::replace(&mut self.ended, true) {
            return Ok(());
        }
        self.tell(app, ON_SESSION_DESTROYED, &[]);
        let mut result = app.forget(self.callback, died);
        for handle in self.controllers.drain(..) {
            result = result.and(app.forget(handle, false));
        }
        (self.state, self.metadata) = Default::default();
        (self.queue, self.coming) = Default::default();
        result
    }
}
