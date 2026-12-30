//! Choose direct, remote, GPU or memory composition for the latched tree.
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use super::*;

impl AppLayers {
    /// What the uppermost image of the app shows in the middle of its window,
    /// without the black around it.
    pub(in super::super) fn picture(
        &self,
        window: LayerId,
        tree: &[Drawn],
        [w, h]: [i32; 2],
    ) -> io::Result<Seen> {
        let images = tree.iter().rev().filter(|drawn| drawn.id != window);
        let Some((frame, clip, image, crop)) = images
            .filter_map(|drawn| {
                let layer = self.layers.get(&drawn.id)?;
                layer.item(layer.latched(), drawn, [w, h])
            })
            .find_map(|item| match item.source {
                // Subtitles may have a clear layer of their own above it.
                Source::Image { image, crop, .. } if item.opaque => {
                    Some((item.frame, item.clip, image, crop))
                }
                _ => None,
            })
        else {
            return Ok(Seen::Elsewhere);
        };
        let middle = |[left, top, right, bottom]: [i32; 4]| {
            (left - (w - right)).abs() <= 3 && (top - (h - bottom)).abs() <= 3
        };
        if !middle(clip) || crop[0] >= crop[2] || crop[1] >= crop[3] {
            return Ok(Seen::Elsewhere);
        }
        // Layer::item clips to the image. Check those bounds before computing
        // a narrower read, keeping the coordinates of lit pixels image-relative.
        if crop[0] < 0
            || crop[1] < 0
            || crop[2] > image.size[0]
            || crop[3] > image.size[1]
            || image.stride < image.size[0]
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let pixels = Pixels::source(&*image.rows()?, image.bytes())?;
        let mut row = vec![0; (crop[2] - crop[0]) as usize];
        let mut lit: Option<[i32; 4]> = None;
        for y in crop[1]..crop[3] {
            let start = y as usize * image.stride as usize + crop[0] as usize;
            pixels.read(start, &mut row);
            let shown = |pixel: &u32| pixel & 0x00ff_ffff != 0;
            let Some(first) = row.iter().position(shown) else {
                continue;
            };
            let last = row.iter().rposition(shown).unwrap_or(first);
            let [first, last] = [first, last + 1].map(|x| x as i32 + crop[0]);
            let area = lit.get_or_insert([first, y, last, y]);
            *area = [area[0].min(first), area[1], area[2].max(last), y + 1];
        }
        // Nothing but black says nothing about the shape.
        let Some(lit) = lit else {
            return Ok(Seen::Centered([w, h]));
        };
        let scale =
            |axis: usize| (frame[axis + 2] - frame[axis]) / (crop[axis + 2] - crop[axis]) as f32;
        let edge = |at: usize| {
            let axis = at % 2;
            (frame[axis] + (lit[at] - crop[axis]) as f32 * scale(axis) + 0.5) as i32
        };
        let area = [edge(0), edge(1), edge(2), edge(3)];
        Ok(match area {
            _ if !middle(area) => Seen::Centered([w, h]),
            [left, top, right, bottom] => Seen::Centered([right - left, bottom - top]),
        })
    }

    /// What is seen of the window and its layers, from the bottom up.
    fn items<'a>(
        layers: &'a BTreeMap<LayerId, Layer>,
        base: Option<&'a Base>,
        window: LayerId,
        tree: &[Drawn],
        image: &'a Image,
        of: fn(&'a Layer) -> Option<&'a Image>,
    ) -> Vec<Item<'a>> {
        let size = image.size;
        let base = base.map(|base| &base.cover);
        let mut items = Vec::new();
        for drawn in tree {
            let item = if drawn.id == window {
                let rows = match base {
                    Some(Cover::Rows(rows)) if rows.is_empty() => continue,
                    Some(Cover::Rows(rows)) => Some(rows.as_slice()),
                    _ => None,
                };
                let [w, h] = size;
                Item {
                    frame: [0., 0., w as f32, h as f32],
                    clip: [0, 0, w, h],
                    alpha: 1.,
                    opaque: rows.is_none(),
                    source: Source::Image {
                        image,
                        crop: [0, 0, w, h],
                        rows,
                    },
                }
            } else {
                let Some(layer) = layers.get(&drawn.id) else {
                    continue;
                };
                let Some(item) = layer.item(of(layer), drawn, size) else {
                    continue;
                };
                item
            };
            if item.covers(size) {
                items.clear();
            }
            items.push(item);
        }
        items
    }

    /// The layers of this session may be mixed on the GPU, by the window. To
    /// compare the ways in one build, `AETHER_MIX` names another: `core` for
    /// this process and `memory` for the CPU.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(in super::super) fn mix_with(
        &mut self,
        hub: Option<Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
    ) {
        match std::env::var("AETHER_MIX").as_deref() {
            Ok("memory") => {}
            Ok("core") => self.mixing = hub.map(mixer::Mixing::new),
            _ => self.in_window = hub.is_some(),
        }
    }

    /// When [`Self::rest`] has something to do, if no image comes before.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(in super::super) fn rest_at(&self) -> Option<std::time::Instant> {
        self.mixing.as_ref().and_then(mixer::Mixing::rest_at)
    }

    /// Gives the memory of the GPU back after a while without layers to mix.
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    pub(in super::super) fn rest(&mut self) {
        if let Some(Err(error)) =
            (self.mixing.as_mut()).map(|mixing| mixing.rest(std::time::Instant::now()))
        {
            eprintln!("surfaceflinger: layers are mixed in memory, the GPU failed: {error}");
            self.mixing = None;
        }
    }

    /// Whether the next image will be one picture in GPU memory, which goes out
    /// as it is. Only the window that was last composed is known.
    pub(in super::super) fn next_is_picture(
        &self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
    ) -> bool {
        (self.base.as_ref()).is_some_and(|b| (b.buffer, b.number) == (image.buffer, image.number))
            && alone(
                &Self::items(
                    &self.layers,
                    self.base.as_ref(),
                    window,
                    tree,
                    image,
                    Layer::upcoming,
                ),
                image.size,
            )
            .is_some_and(|next| next.slot.is_some())
    }

    /// The window and its layers, for the window to show. It gets the scene
    /// once it is `ready` to mix.
    pub(in super::super) fn whole(
        &mut self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
        ready: bool,
    ) -> io::Result<Whole> {
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if self.in_window {
            return self.render(window, tree, image, Some(ready));
        }
        #[cfg(not(all(target_os = "macos", feature = "zephyr-core")))]
        let _ = ready;
        self.compose(window, tree, image).map(Whole::Image)
    }

    /// The window and its layers as one image. A single full-size buffer goes
    /// through untouched, which is the ordinary case for a game or Flutter,
    /// and one in GPU memory is not even read.
    pub(in super::super) fn compose(
        &mut self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
    ) -> io::Result<Image> {
        match self.render(window, tree, image, None)? {
            Whole::Image(image) => Ok(image),
            #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
            _ => unreachable!("a local composition never exports a scene"),
        }
    }

    // None requires an image. Some(false) still needs the eligibility check
    // so that a local mix can tell the window to prepare for the next scene.
    // Only an in-window request can export a scene. One preparation covers
    // both the remote decision and a local mix while the window is opening.
    fn render(
        &mut self,
        window: LayerId,
        tree: &[Drawn],
        image: &Image,
        ready: Option<bool>,
    ) -> io::Result<Whole> {
        self.refresh(window, tree, image)?;
        let size = image.size;
        let [w, h] = size;
        let stride = (w + 3) & !3;
        let items = Self::items(
            &self.layers,
            self.base.as_ref(),
            window,
            tree,
            image,
            Layer::latched,
        );
        // Premultiplied pixels over the black display are their own colour.
        if let Some(image) = alone(&items, size) {
            return Ok(Whole::Image(image.clone()));
        }
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        let pending = if let Some(ready) = ready
            && let Some(scene) = remote::scene(&items, size)
        {
            if ready {
                if let Some(base) = &mut self.base {
                    base.memory = None;
                }
                return Ok(Whole::Scene(size, scene));
            }
            true
        } else {
            false
        };
        #[cfg(not(all(target_os = "macos", feature = "zephyr-core")))]
        let _ = ready;
        let local = |image| {
            #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
            if pending {
                return Whole::Mixed(image);
            }
            Whole::Image(image)
        };
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        let mut could = None;
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if let Some(mixing) = &mut self.mixing
            && mixer::on_gpu(&items)
        {
            match mixing.mix(&items, size) {
                Ok(Some(slot)) => {
                    if let Some(base) = &mut self.base {
                        base.memory = None;
                    }
                    return Ok(local(Image {
                        file: Arc::clone(&image.file),
                        size,
                        stride,
                        format: 2,
                        buffer: 0,
                        number: 0,
                        slot: Some(slot),
                        memory: None,
                    }));
                }
                Ok(None) => could = Some(std::time::Instant::now()),
                Err(error) => {
                    // Said once, since this session does not try again.
                    eprintln!(
                        "surfaceflinger: layers are mixed in memory, the GPU failed: {error}"
                    );
                    self.mixing = None;
                }
            }
        }
        // They are mixed in memory, where each picture is read once.
        let seen: Vec<_> = (items.iter())
            .filter_map(|item| match &item.source {
                Source::Image { image, .. } => image.slot.as_ref().map(|_| image.buffer),
                Source::Color(_) => None,
            })
            .collect();
        drop(items);
        // A picture that the GPU may still mix later stays one.
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        let keep = self.mixing.is_some() || self.in_window;
        #[cfg(not(all(target_os = "macos", feature = "zephyr-core")))]
        let keep = false;
        for drawn in tree {
            if let Some((shown, _)) = (self.layers.get_mut(&drawn.id))
                .and_then(|layer| layer.shown.as_mut())
                .filter(|(shown, _)| seen.contains(&shown.buffer))
            {
                let rows = shown.rows()?;
                if keep {
                    shown.memory = Some(rows);
                } else {
                    shown.file = rows;
                    shown.slot = None;
                }
            }
        }
        // The same for the window, whose next images come from its layers.
        let base = self.base.as_mut().ok_or(io::ErrorKind::InvalidData)?;
        let file = match &base.memory {
            Some(file) => Arc::clone(file),
            None => Arc::clone(base.memory.insert(image.rows()?)),
        };
        let image = &Image {
            file,
            slot: None,
            ..image.clone()
        };
        let items = Self::items(
            &self.layers,
            self.base.as_ref(),
            window,
            tree,
            image,
            Layer::latched,
        );
        if self.canvases.iter().any(|canvas| canvas.size != size) {
            self.canvases.clear();
        }
        let mut canvas = if self.canvases.len() < 2 {
            let bytes = (stride as u64 * h as u64 * 4).next_multiple_of(SHM_ALIGNMENT);
            let (writer, reader) = shared_memory(bytes, true)?;
            Canvas {
                reader: Arc::new(reader.ok_or(io::ErrorKind::InvalidData)?),
                pixels: Pixels::canvas(&writer, bytes)?,
                size,
            }
        } else {
            self.canvases.remove(0) // the one displayed before the last
        };
        let pixels = canvas.pixels.pixels();
        if !items.first().is_some_and(|item| item.covers(size)) {
            pixels.fill(BLACK);
        }
        for item in &items {
            paint(pixels, size, stride, item)?;
        }
        let file = Arc::clone(&canvas.reader);
        self.canvases.push(canvas);
        drop(items);
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if let (Some(from), Some(mixing)) = (could, &mut self.mixing) {
            mixing.mixed_in_memory(from.elapsed());
        }
        Ok(local(Image {
            file,
            size,
            stride,
            format: 2,
            buffer: 0,
            number: 0,
            slot: None,
            memory: None,
        }))
    }

    /// Reads a new image of the window, and tells if more frames wait.
    fn refresh(&mut self, window: LayerId, tree: &[Drawn], image: &Image) -> io::Result<()> {
        let opaque = image.format == 2 || self.windows.get(&window) == Some(&true);
        if self
            .base
            .as_ref()
            .is_none_or(|b| (b.buffer, b.number, b.opaque) != (image.buffer, image.number, opaque))
        {
            let (cover, memory) = if opaque {
                (Cover::Opaque, None)
            } else {
                let read = image.clone().readable()?;
                (cover(&read)?, Some(read.file))
            };
            self.base = Some(Base {
                buffer: image.buffer,
                number: image.number,
                opaque,
                cover,
                memory,
            });
        }
        // A frame behind the one just latched waits for the next image, and
        // nothing else may ever ask for it.
        self.dirty = tree.iter().any(|drawn| {
            self.layers
                .get(&drawn.id)
                .is_some_and(|layer| !layer.queued.is_empty())
        });
        Ok(())
    }
}

impl Layer {
    pub(super) fn latched(&self) -> Option<&Image> {
        self.shown.as_ref().map(|(image, _)| image)
    }

    /// What the next latch leaves on the screen.
    pub(super) fn upcoming(&self) -> Option<&Image> {
        let next = if self.content.backpressure == Some(true) {
            self.queued.front()
        } else {
            self.queued.back()
        };
        next.map(|(_, image, _)| image).or(self.latched())
    }

    pub(super) fn item<'a>(
        &self,
        image: Option<&'a Image>,
        drawn: &Drawn,
        canvas: [i32; 2],
    ) -> Option<Item<'a>> {
        if drawn.alpha <= 0. {
            return None;
        }
        if self.kind.filled {
            // r1 EffectLayer fills its parent's bounds with a solid colour.
            let [r, g, b] = self.content.color?.map(|c| (c * 255. + 0.5) as u32);
            let everywhere = [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ];
            let (frame, clip) = place(
                &Drawn {
                    scale: [1.; 2],
                    offset: [0.; 2],
                    ..*drawn
                },
                everywhere,
                canvas,
            )?;
            return Some(Item {
                frame,
                clip,
                alpha: drawn.alpha,
                opaque: true,
                source: Source::Color(BLACK | b << 16 | g << 8 | r),
            });
        }
        let image = image?;
        let [w, h] = image.size;
        let whole = [0, 0, w, h];
        let crop = self
            .content
            .crop
            .map(|[l, t, r, b]| [l.max(0), t.max(0), r.min(w), b.min(h)])
            .filter(|[l, t, r, b]| l < r && t < b)
            .unwrap_or(whole);
        // BLASTBufferQueue scales the buffer to the size the view asked for.
        let bounds = self
            .content
            .destination
            .filter(|[l, t, r, b]| self.content.ignore_destination != Some(true) && l < r && t < b)
            .unwrap_or([0, 0, crop[2] - crop[0], crop[3] - crop[1]]);
        let (frame, clip) = place(drawn, bounds.map(|edge| edge as f32), canvas)?;
        Some(Item {
            frame,
            clip,
            alpha: drawn.alpha,
            opaque: image.format == 2 || self.content.opaque.unwrap_or(self.kind.opaque),
            source: Source::Image {
                image,
                crop,
                rows: None,
            },
        })
    }
}
