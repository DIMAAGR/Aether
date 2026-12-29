//! Textures stay linked to the owning surface across canvas rotations.
use super::*;

/// Whether nothing has to be read from memory.
pub(in super::super) fn on_gpu(items: &[Item<'_>]) -> bool {
    items.iter().all(|item| match &item.source {
        Source::Color(_) => true,
        Source::Image { image, .. } => image.slot.is_some(),
    })
}

impl Mixer {
    pub(super) fn new(hub: Arc<IosurfaceHub>, gpu: Gpu) -> Self {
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
    pub(super) fn mix(&mut self, items: &[Item<'_>], [w, h]: [i32; 2]) -> io::Result<Arc<Slot>> {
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
