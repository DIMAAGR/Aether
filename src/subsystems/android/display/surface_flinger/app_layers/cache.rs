//! Keep buffer credit and completion tied to the producer and queue.
use super::*;

impl AppLayers {
    pub(in super::super) fn cached(
        &self,
        id: LayerId,
        buffer: u64,
    ) -> Option<(i32, [i32; 2], i32)> {
        let layer = self.layers.get(&id)?;
        let (image, _) = layer.cache.get(&buffer)?;
        Some((layer.producer?.0, image.size, image.format))
    }

    /// Whether the app told if this window is opaque. One that is not, as a
    /// player before its video layer exists, is over the black of the display:
    /// its premultiplied RGB is already the result.
    pub(in super::super) fn declared_opacity(&self, id: LayerId) -> bool {
        self.windows.contains_key(&id)
    }

    pub(in super::super) fn window_opacity(&mut self, id: LayerId, opaque: bool) {
        if self.windows.insert(id, opaque) != Some(opaque) {
            self.base = None;
            self.dirty = true;
        }
    }

    /// Something changed since the last composition.
    pub(in super::super) fn dirty(&self) -> bool {
        self.dirty
    }

    pub(in super::super) fn touch(&mut self) {
        self.dirty |= !self.layers.is_empty();
    }

    pub(in super::super) fn waiting(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers
            .iter()
            .filter(|(_, layer)| !layer.queued.is_empty())
            .map(|(&id, _)| id)
    }

    /// Whether every frame in the transaction can be taken, before any is.
    pub(in super::super) fn check(
        &self,
        id: LayerId,
        kind: AppLayer,
        frame: &Frame,
    ) -> io::Result<()> {
        if !kind.buffered {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !SDR.contains(&frame.dataspace) {
            eprintln!(
                "surfaceflinger: unsupported dataspace {:#x} layer={}",
                frame.dataspace,
                id.sequence()
            );
            return Err(io::ErrorKind::Unsupported.into());
        }
        let Some(layer) = self.layers.get(&id) else {
            return Ok(());
        };
        let held = |image: &Image| image.buffer == frame.buffer;
        if layer.listener.is_some_and(|l| l != frame.listener)
            || layer.queued.iter().any(|(_, image, _)| held(image))
            || layer.shown.as_ref().is_some_and(|(image, _)| held(image))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // r1 numbers each producer. A new one starts over, and what an old
        // one still sends is late.
        if let Some((_, producer)) = layer.producer
            && (frame.producer_id, frame.number) <= (producer, layer.last)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if layer.queued.len() >= MAX_QUEUED {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(())
    }

    pub(super) fn layer(&mut self, id: LayerId, kind: AppLayer) -> &mut Layer {
        self.layers.entry(id).or_insert_with(|| Layer {
            kind,
            listener: None,
            producer: None,
            content: Content::default(),
            cache: BTreeMap::new(),
            queued: VecDeque::new(),
            shown: None,
            last: 0,
        })
    }

    /// What the app says of its layer. Only another value asks for an image.
    /// A layer that moved does too, which the scene tells: see [`Self::touch`].
    pub(in super::super) fn change(&mut self, id: LayerId, kind: AppLayer, change: Content) {
        fn set<T: PartialEq>(held: &mut Option<T>, next: Option<T>) -> bool {
            let other = next.is_some() && *held != next;
            if other {
                *held = next;
            }
            other
        }
        let new = !self.layers.contains_key(&id);
        let content = &mut self.layer(id, kind).content;
        let changed = [
            set(&mut content.opaque, change.opaque),
            set(&mut content.backpressure, change.backpressure),
            set(&mut content.ignore_destination, change.ignore_destination),
            set(&mut content.color, change.color),
            set(&mut content.crop, change.crop),
            set(&mut content.destination, change.destination),
        ];
        self.dirty |= new || changed.contains(&true);
    }

    /// Queues a checked frame. Returns the listener to watch the first time.
    pub(in super::super) fn enqueue(
        &mut self,
        id: LayerId,
        kind: AppLayer,
        frame: Frame,
        reader: Option<&File>,
        credit: Credit,
        resolve: impl FnOnce(&Frame, &File) -> io::Result<Option<Arc<super::super::SharedSlot>>>,
    ) -> io::Result<Option<u32>> {
        let layer = self.layer(id, kind);
        let (image, credit) = match reader {
            Some(reader) => {
                let image = Image::new(&frame, &Arc::new(reader.try_clone()?));
                if layer.cache.len() >= MAX_CACHED {
                    layer.cache.retain(|_, (old, _)| old.size == image.size);
                }
                if layer.cache.len() >= MAX_CACHED {
                    return Err(io::ErrorKind::OutOfMemory.into());
                }
                layer
                    .cache
                    .insert(frame.buffer, (image.clone(), credit.clone()));
                (image, credit)
            }
            None => {
                let (image, credit) = layer
                    .cache
                    .get(&frame.buffer)
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                let mut image = image.clone();
                image.number = frame.number;
                (image, credit.clone())
            }
        };
        layer.last = frame.number;
        layer.producer = Some((frame.generation, frame.producer_id));
        let first = layer.listener.replace(frame.listener).is_none();
        let listener = frame.listener;
        // The cache keeps the buffer, whose next frame may be anywhere.
        let mut image = image;
        if matches!(frame.format, 1 | 2) {
            image.slot = resolve(&frame, &image.file)?;
        }
        // A picture in GPU memory stays there until something has to be mixed
        // with it.
        layer.queued.push_back((frame, image.widened()?, credit));
        self.dirty = true;
        Ok(first.then_some(listener))
    }

    pub(in super::super) fn evict(&mut self, listener: u32, buffer: u64) -> bool {
        self.layers
            .values_mut()
            .filter(|layer| layer.listener == Some(listener))
            .any(|layer| layer.cache.remove(&buffer).is_some())
    }

    /// The layer's handle is gone, and with it every right over its buffers.
    pub(in super::super) fn remove(&mut self, id: LayerId) -> Option<u32> {
        self.windows.remove(&id);
        let layer = self.layers.remove(&id)?;
        self.dirty = true;
        layer.listener
    }

    /// Takes the next frame of these layers, as r1 latchBuffer does. The
    /// messages go out once the image that uses the frames has been offered.
    pub(in super::super) fn latch(&mut self, ids: &[LayerId], latch: i64) -> Vec<Message> {
        let mut now = Vec::new();
        for &id in ids {
            let Some(layer) = self.layers.get_mut(&id) else {
                continue;
            };
            // Without backpressure a newer frame replaces those that were
            // never shown, and answers their callbacks.
            if layer.content.backpressure != Some(true) {
                while layer.queued.len() > 1 {
                    let Some((mut old, ..)) = layer.queued.pop_front() else {
                        break;
                    };
                    now.push((old.listener, 2, release_id(old.buffer, old.number)));
                    if let Some((next, ..)) = layer.queued.front_mut() {
                        next.callbacks.append(&mut old.callbacks);
                    }
                }
            }
            let Some((frame, image, credit)) = layer.queued.pop_front() else {
                continue;
            };
            let old = layer.shown.replace((image, credit));
            // The window still draws from a picture in GPU memory until it
            // confirms the image that takes its place.
            let in_use = old.as_ref().is_some_and(|(old, _)| old.slot.is_some());
            let previous = old.map(|(old, _)| (old.buffer, old.number));
            if let Some(parcel) = stats(id, &frame, previous, false, latch, true) {
                now.push((frame.listener, 1, parcel));
            }
            if let Some((buffer, number)) = previous {
                let sent = if in_use {
                    &mut self.left.returned
                } else {
                    &mut now
                };
                sent.push((frame.listener, 2, release_id(buffer, number)));
            }
            if let Some(parcel) = stats(id, &frame, previous, false, latch, false) {
                self.left.complete.push((frame.listener, 1, parcel));
            }
            self.dirty = true;
        }
        now
    }

    /// The image just composed went to the window as `serial`.
    pub(in super::super) fn offer(&mut self, serial: u32) {
        self.offered
            .push_back((serial, std::mem::take(&mut self.left)));
    }

    /// The GPU is done with the image `serial`, so with those before it too.
    pub(in super::super) fn read(&mut self, serial: u32) -> Vec<Message> {
        let Some(at) = self.offered.iter().position(|(s, _)| *s == serial) else {
            return Vec::new();
        };
        (self.offered.iter_mut().take(at + 1))
            .flat_map(|(_, answers)| std::mem::take(&mut answers.returned))
            .collect()
    }

    /// The image `serial` is on the screen, in the place of those before it.
    pub(in super::super) fn displayed(&mut self, serial: u32) -> Vec<Message> {
        let Some(at) = self.offered.iter().position(|(s, _)| *s == serial) else {
            return Vec::new();
        };
        (self.offered.drain(..=at))
            .flat_map(|(_, answers)| answers.returned.into_iter().chain(answers.complete))
            .collect()
    }

    /// Everything that waited, once no image is on its way any more.
    pub(in super::super) fn finish(&mut self) -> Vec<Message> {
        // Asked on every turn, mostly with nothing to say.
        (std::mem::take(&mut self.offered).into_iter())
            .map(|(_, answers)| answers)
            .chain([std::mem::take(&mut self.left)])
            .flat_map(|answers| answers.returned.into_iter().chain(answers.complete))
            .collect()
    }
}
