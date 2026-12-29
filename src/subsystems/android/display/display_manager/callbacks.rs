//! Listener lifetime, revocation and event fan-out for the active display.
use super::*;

impl<'a, A: App> DisplayManager<'a, A> {
    pub(crate) fn new(app: &'a A, config: DisplayConfiguration) -> Self {
        Self {
            app,
            config,
            app_size: (config.initial_task).unwrap_or([config.width as i32, config.height as i32]),
            info: None,
            callbacks: Vec::new(),
        }
    }

    pub(crate) fn release(&mut self) -> io::Result<()> {
        self.info = None;
        let mut result = Ok(());
        for callback in self.callbacks.drain(..) {
            result = result.and(self.app.forget(callback.handle, false));
        }
        result
    }

    /// The window has another size: r1 tells who listens to the display.
    pub(crate) fn resize(&mut self, size: [i32; 2]) {
        if self.app_size == size {
            return;
        }
        self.app_size = size;
        self.info = None;
        // The event carries no per-listener fields. Each send owns its bytes,
        // so move the original encoding to the last subscribed process.
        let mut listeners = self
            .callbacks
            .iter()
            .filter(|callback| callback.events & EVENT_FLAG_DISPLAY_CHANGED != 0);
        let Some(last) = listeners.next_back() else {
            return;
        };
        let mut event = Writer::default();
        (event.interface(CALLBACK_DESCRIPTOR))
            .i32(DEFAULT_DISPLAY)
            .i32(EVENT_DISPLAY_CHANGED);
        let send = |callback: &Callback, bytes| {
            let parcel = Parcel::new(bytes, Vec::new());
            if let Err(error) = self.app.send(callback.handle, ON_DISPLAY_EVENT, parcel) {
                eprintln!("display-manager: display event not sent: {error}");
            }
        };
        for callback in listeners {
            send(callback, event.bytes.clone());
        }
        send(last, event.bytes);
    }

    pub(super) fn register(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let handle = request.nullable_handle().map_err(malformed)?;
        let events = request.i64().map_err(malformed)?;
        finish(request)?;
        let Some(handle) = handle else {
            return Err(Refusal::Exception(
                EX_ILLEGAL_ARGUMENT,
                "listener must not be null".into(),
            ));
        };
        if events & !UNPRIVILEGED_EVENTS != 0 {
            return Err(unanswered("display events that need MANAGE_DISPLAYS"));
        }
        // A process keeps its first callback; a new mask replaces the old.
        if let Some(callback) = self.callbacks.iter_mut().find(|c| c.pid == call.pid) {
            callback.events = events;
            return Ok(());
        }
        if self.callbacks.len() == MAX_CALLBACKS {
            return Err(unanswered("too many display callbacks"));
        }
        if let Err(error) = self.app.watch(handle) {
            eprintln!("display-manager: callback watch failed: {error}");
            return Err(unanswered("callback not watched"));
        }
        self.callbacks.push(Callback {
            pid: call.pid,
            handle,
            events,
        });
        Ok(())
    }
}
