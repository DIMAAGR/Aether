//! Mixes the window and its layers on the GPU (AET-213), when all of them are
//! pictures there. The result is one more picture that the window shows.
use super::{BLACK, Item, Source};
use crate::platforms::{
    iosurface_hub::{IosurfaceHub, Slot},
    metal::{Gpu, Load, Prepared, Rect, Source as Paint, Texture},
};
use crate::subsystems::zephyr::{
    compositor::{Compositor, Path},
    current_pressure,
};
use std::{
    io,
    sync::{Arc, Weak},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// All that the mixer may keep in textures. They are the surfaces of the apps
/// and two canvases, of at most 4096 by 4096 pixels.
const BUDGET: u64 = 512 << 20;
/// A frame of layers takes a few milliseconds. The GPU gives up on one before
/// this ends.
const LIMIT: Duration = Duration::from_secs(5);

/// The GPU side of the layers of one session. Nothing of it exists before the
/// policy asks, and a frame never waits for it to open.
pub(super) struct Mixing {
    hub: Arc<IosurfaceHub>,
    policy: Compositor,
    opening: Option<JoinHandle<io::Result<(Prepared, Duration)>>>,
    prepared: Option<Prepared>,
    mixer: Option<Mixer>,
    /// The last canvases of a mixer that had to go at once. The window may not
    /// have taken the frame that names them yet.
    leaving: Vec<Arc<Slot>>,
}

impl Mixing {
    pub(super) fn new(hub: Arc<IosurfaceHub>) -> Self {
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
    pub(super) fn mix(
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
                        let gpu = prepared.gpu(BUDGET)?;
                        self.mixer.insert(Mixer::new(Arc::clone(&self.hub), gpu))
                    }
                };
                let slot = mixer.mix(items, size)?;
                self.policy.mixed_on_gpu(start.elapsed());
                Ok(Some(slot))
            }
        }
    }

    /// Open from the first frame on.
    #[cfg(test)]
    fn opened(hub: Arc<IosurfaceHub>) -> Self {
        let mut this = Self::new(hub);
        this.policy.mixed_in_memory(Duration::from_secs(1));
        let normal = crate::core::contracts::graphics::MemoryPressure::Normal;
        assert_eq!(
            this.policy.choose(Instant::now(), normal).unwrap(),
            Path::Open
        );
        this.prepared = Some(Gpu::prepare().unwrap());
        this.policy.opened(Duration::ZERO).unwrap();
        this
    }

    fn suspend(&mut self) {
        if let Some(mixer) = self.mixer.take() {
            self.leaving = mixer.canvases.into_iter().map(|(_, slot)| slot).collect();
        }
    }

    pub(super) fn mixed_in_memory(&mut self, took: Duration) {
        self.policy.mixed_in_memory(took);
    }

    pub(super) fn rest_at(&self) -> Option<Instant> {
        self.policy.rest_at()
    }

    /// Lets the queue, the frames and the canvases go after a while without a
    /// frame. The window has its own hold on the one that it shows.
    pub(super) fn rest(&mut self, now: Instant) -> io::Result<()> {
        if self.policy.rest(now)? {
            self.mixer = None;
            self.leaving.clear();
        }
        Ok(())
    }
}

struct Mixer {
    hub: Arc<IosurfaceHub>,
    gpu: Gpu,
    /// One is on screen while the next is drawn.
    canvases: Vec<(Texture, Arc<Slot>)>,
    /// The pictures seen lately, for as long as their producer keeps them.
    known: Vec<(Weak<Slot>, Texture)>,
}

/// Whether nothing has to be read from memory.
pub(super) fn on_gpu(items: &[Item<'_>]) -> bool {
    items.iter().all(|item| match &item.source {
        Source::Color(_) => true,
        Source::Image { image, .. } => image.slot.is_some(),
    })
}

impl Mixer {
    fn new(hub: Arc<IosurfaceHub>, gpu: Gpu) -> Self {
        Self {
            hub,
            gpu,
            canvases: Vec::new(),
            known: Vec::new(),
        }
    }

    fn texture(&mut self, slot: &Arc<Slot>) -> io::Result<Texture> {
        let known = (self.known.iter()).find(|(seen, _)| seen.as_ptr() == Arc::as_ptr(slot));
        if let Some((_, texture)) = known {
            return Ok(texture.clone());
        }
        let texture = self.gpu.import(slot.surface(), true)?;
        self.known.push((Arc::downgrade(slot), texture.clone()));
        Ok(texture)
    }

    /// Draws `items` over black. The picture is complete when this returns,
    /// since the window is another process and reads it at once.
    fn mix(&mut self, items: &[Item<'_>], [w, h]: [i32; 2]) -> io::Result<Arc<Slot>> {
        self.known.retain(|(slot, _)| slot.strong_count() > 0);
        let size = [w, h].map(|side| side as usize);
        self.canvases.retain(|(canvas, _)| canvas.size() == size);
        let mut textures = Vec::with_capacity(items.len());
        for item in items {
            textures.push(match &item.source {
                Source::Color(_) => None,
                Source::Image { image, .. } => {
                    let slot = image.slot.as_ref().ok_or(io::ErrorKind::InvalidInput)?;
                    Some(self.texture(slot)?)
                }
            });
        }
        let rects: Vec<_> = (items.iter().zip(&textures))
            .map(|(item, texture)| Rect {
                frame: item.frame.map(|edge| edge.clamp(-1e6, 1e6)),
                clip: item.clip.map(|edge| edge as f32),
                alpha: item.alpha.min(1.),
                source: match (&item.source, texture) {
                    (Source::Image { image, crop, .. }, Some(texture)) => Paint::Texture {
                        texture,
                        crop: crop.map(|edge| edge as f32),
                        opaque: item.opaque
                            || (image.slot.as_ref()).is_some_and(|slot| slot.meta().opaque != 0),
                    },
                    (Source::Color(color), _) => {
                        let [r, g, b, a] = (color | BLACK).to_le_bytes();
                        Paint::Color([r, g, b, a].map(|channel| f32::from(channel) / 255.))
                    }
                    (Source::Image { .. }, None) => unreachable!("an image has its texture"),
                },
            })
            .collect();
        // Nothing is taken from the list until the frame is done, so a failure
        // leaves both canvases where they were.
        if self.canvases.len() < 2 {
            let slot = self.hub.publish([w, h])?;
            let canvas = self.gpu.import(slot.surface(), true)?;
            self.canvases.insert(0, (canvas, slot));
        }
        let ticket = (self.gpu).draw(&self.canvases[0].0, Load::Clear([0., 0., 0., 1.]), &rects)?;
        self.gpu.wait(ticket, LIMIT)?;
        self.canvases.rotate_left(1);
        Ok(Arc::clone(&self.canvases[self.canvases.len() - 1].1))
    }
}

#[cfg(test)]
mod tests;
