//! Schedule GPU work without waiting for a device on the first frame.
use super::*;
use crate::core::constants::android::memory::MIXER_TEXTURE_BYTES;

impl Mixing {
    pub(in super::super) fn new(hub: Arc<IosurfaceHub>) -> Self {
        Self {
            hub,
            policy: Compositor::default(),
            opening: None,
            prepared: None,
            mixer: None,
            leaving: Vec::new(),
        }
    }

    /// The opener is no longer responsible for this attempt when spawning
    /// or joining it fails. Restore the policy before propagating the error.
    fn opening_result<T>(&mut self, outcome: io::Result<T>) -> io::Result<T> {
        if outcome.is_err() {
            self.policy.opening_failed()?;
        }
        outcome
    }

    /// The items as one picture, or nothing if the CPU has to mix this frame.
    pub(in super::super) fn mix(
        &mut self,
        items: &[Item<'_>],
        size: [i32; 2],
    ) -> io::Result<Option<Arc<Slot>>> {
        if self.opening.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(opening) = self.opening.take()
        {
            let result = opening
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("opening panicked")));
            let (prepared, took) = self.opening_result(result)?;
            self.policy.opened(took)?;
            self.prepared = Some(prepared);
        }
        let start = Instant::now();
        match self.policy.choose(start, current_pressure())? {
            Path::Memory => {
                self.suspend();
                Ok(None)
            }
            Path::Open => {
                let open = thread::Builder::new().name("zephyr-open".into());
                let worker = open.spawn(|| {
                    let start = Instant::now();
                    Ok((Gpu::prepare()?, start.elapsed()))
                });
                self.opening = Some(self.opening_result(worker)?);
                Ok(None)
            }
            Path::Gpu => {
                let mixer = match &mut self.mixer {
                    Some(mixer) => mixer,
                    None => {
                        let prepared = self.prepared.clone().ok_or(io::ErrorKind::NotConnected)?;
                        let gpu = prepared.gpu(MIXER_TEXTURE_BYTES)?;
                        self.mixer.insert(Mixer::new(Arc::clone(&self.hub), gpu))
                    }
                };
                let slot = mixer.mix(items, size)?;
                self.policy.mixed_on_gpu(start.elapsed());
                Ok(Some(slot))
            }
        }
    }

    pub(super) fn suspend(&mut self) {
        if let Some(mixer) = self.mixer.take() {
            self.leaving = mixer.canvases.into_iter().map(|(_, slot)| slot).collect();
        }
    }

    pub(in super::super) fn mixed_in_memory(&mut self, took: Duration) {
        self.policy.mixed_in_memory(took);
    }

    pub(in super::super) fn rest_at(&self) -> Option<Instant> {
        self.policy.rest_at()
    }

    /// Lets the queue, the frames and the canvases go after a while without a
    /// frame. The window has its own hold on the one that it shows.
    pub(in super::super) fn rest(&mut self, now: Instant) -> io::Result<()> {
        if self.policy.rest(now)? {
            self.mixer = None;
            self.leaving.clear();
        }
        Ok(())
    }
}
