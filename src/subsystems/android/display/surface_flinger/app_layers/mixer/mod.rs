//! Mixes the window and its layers on the GPU (AET-213), when all of them are
//! pictures there. The result is one more picture that the window shows.

use crate::core::constants::units::MIB;

mod composition;
mod gpu;
pub(super) use gpu::on_gpu;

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

const BUDGET: u64 = 512 * MIB;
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
}

struct Mixer {
    hub: Arc<IosurfaceHub>,
    gpu: Gpu,
    /// One is on screen while the next is drawn.
    canvases: Vec<(Texture, Arc<Slot>)>,
    /// The pictures seen lately, for as long as their producer keeps them.
    known: Vec<(Weak<Slot>, Texture)>,
}

#[cfg(test)]
mod tests;
