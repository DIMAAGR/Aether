//! The graphics core of Zephyr on Metal 4 (AET-221): one queue, frames that
//! overlap, textures with an owner and rectangles over each other.
//!
//! Every rectangle is one draw with its own texture, and the order of the draws
//! is the order of the layers.
//! Nothing here waits for the GPU unless the caller asks for it.
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_foundation::{NSError, NSString, ns_string};
use objc2_io_surface::IOSurfaceRef;
use objc2_metal::*;
use std::{cell::Cell, io, ptr::NonNull, rc::Rc, time::Duration};

#[cfg(feature = "rust-window")]
mod screen;

type Object<T> = Retained<ProtocolObject<T>>;

/// The frames that may be drawn at once.
const FRAMES: usize = 3;
/// The rectangles of a frame. The scene has far fewer layers.
const RECORDS: usize = 256;
const FORMAT: MTLPixelFormat = MTLPixelFormat::BGRA8Unorm;

/// What this Mac offers. Read from the device, never from its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// The longest side of a texture.
    pub max_side: usize,
    pub unified_memory: bool,
}

/// `Record` of `compose.metal`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    area: [f32; 4],
    from: [f32; 4],
    inside: [f32; 4],
    color: [f32; 4],
    opaque: f32,
    _end: [f32; 3],
}
const _: () = assert!(size_of::<Record>() == 80);

/// The memory of all textures of one [`Gpu`].
struct Budget {
    limit: u64,
    used: Cell<u64>,
}

struct Resource {
    texture: Object<dyn MTLTexture>,
    residency: Object<dyn MTLResidencySet>,
    budget: Rc<Budget>,
    bytes: u64,
    size: [usize; 2],
    bottom_up: bool,
    /// Its memory belongs to somebody else, and only they write to it.
    read_only: bool,
}

impl Drop for Resource {
    fn drop(&mut self) {
        // Only the last owner gets here, and a frame in progress is one.
        self.residency
            .removeAllocation(ProtocolObject::from_ref(&*self.texture));
        self.residency.commit();
        self.budget.used.set(self.budget.used.get() - self.bytes);
    }
}

/// A picture in GPU memory. The frames that use it keep it until they end.
#[derive(Clone)]
pub struct Texture(Rc<Resource>);

impl Texture {
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        self.0.size
    }
}

/// What a rectangle shows.
#[derive(Clone, Copy)]
pub enum Source<'a> {
    /// Premultiplied red, green, blue and alpha.
    Color([f32; 4]),
    Texture {
        texture: &'a Texture,
        /// Left, top, right and bottom, in texels.
        crop: [f32; 4],
        /// Its alpha has no meaning.
        opaque: bool,
    },
}

/// A rectangle over those before it. Edges are left, top, right and bottom, in
/// pixels of the target.
#[derive(Clone, Copy)]
pub struct Rect<'a> {
    pub frame: [f32; 4],
    pub clip: [f32; 4],
    pub alpha: f32,
    pub source: Source<'a>,
}

/// What was on the target before the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    /// Red, green, blue and alpha.
    Clear([f64; 4]),
    Keep,
    /// The frame covers all of it.
    Discard,
}

/// Names a frame that was submitted. Later frames have greater ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket(u64);

struct Slot {
    allocator: Object<dyn MTL4CommandAllocator>,
    commands: Object<dyn MTL4CommandBuffer>,
    pass: Retained<MTL4RenderPassDescriptor>,
    arguments: Object<dyn MTL4ArgumentTable>,
    records: Object<dyn MTLBuffer>,
    ticket: u64,
    held: Vec<Texture>,
}

/// The device and the pipelines, which are most of the time that opening takes
/// and little of the memory. They may be made on another thread and outlive a
/// [`Gpu`], which opens from them at once.
#[derive(Clone)]
pub struct Prepared {
    device: Object<dyn MTLDevice>,
    pipelines: [Object<dyn MTLRenderPipelineState>; 2],
    capabilities: Capabilities,
}
const _: () = {
    const fn movable<T: Send>() {}
    movable::<Prepared>();
};

pub struct Gpu {
    device: Object<dyn MTLDevice>,
    queue: Object<dyn MTL4CommandQueue>,
    /// Draw colours and textures.
    pipelines: [Object<dyn MTLRenderPipelineState>; 2],
    residency: Object<dyn MTLResidencySet>,
    done: Object<dyn MTLSharedEvent>,
    slots: [Slot; FRAMES],
    submitted: u64,
    budget: Rc<Budget>,
    capabilities: Capabilities,
}

fn refused(error: Retained<NSError>) -> io::Error {
    io::Error::other(error.localizedDescription().to_string())
}
fn missing(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, what)
}

impl Prepared {
    /// A queue and frames of its own, with at most `limit` bytes of textures.
    ///
    /// # Errors
    /// If Metal refuses one of them.
    pub fn gpu(self, limit: u64) -> io::Result<Gpu> {
        autoreleasepool(|_| Gpu::build(self, limit))
    }
}

impl Gpu {
    /// The default device, for textures of at most `limit` bytes together.
    ///
    /// # Errors
    /// `Unsupported` if this Mac has no Metal 4.
    pub fn open(limit: u64) -> io::Result<Self> {
        Self::prepare()?.gpu(limit)
    }

    /// The slow part of [`Self::open`], for any thread.
    ///
    /// # Errors
    /// As [`Self::open`].
    pub fn prepare() -> io::Result<Prepared> {
        autoreleasepool(|_| {
            let device =
                MTLCreateSystemDefaultDevice().ok_or_else(|| missing("no Metal device"))?;
            if !device.supportsFamily(MTLGPUFamily::Metal4) {
                return Err(missing("this device has no Metal 4"));
            }
            Ok(Prepared {
                pipelines: Self::pipelines(&device)?,
                capabilities: Capabilities {
                    // Metal feature set tables: Apple3 and later, Apple10 and later.
                    max_side: if device.supportsFamily(MTLGPUFamily::Apple10) {
                        32768
                    } else {
                        16384
                    },
                    unified_memory: device.hasUnifiedMemory(),
                },
                device,
            })
        })
    }

    fn build(prepared: Prepared, limit: u64) -> io::Result<Self> {
        let Prepared {
            device,
            pipelines,
            capabilities,
        } = prepared;
        let queue = (device.newMTL4CommandQueue()).ok_or_else(|| missing("no command queue"))?;
        let residency = device
            .newResidencySetWithDescriptor_error(&MTLResidencySetDescriptor::new())
            .map_err(refused)?;
        let mut slots = Vec::with_capacity(FRAMES);
        for _ in 0..FRAMES {
            let slot = Self::slot(&device)?;
            residency.addAllocation(ProtocolObject::from_ref(&*slot.records));
            slots.push(slot);
        }
        residency.commit();
        queue.addResidencySet(&residency);
        Ok(Self {
            pipelines,
            done: (device.newSharedEvent()).ok_or_else(|| missing("no shared event"))?,
            slots: slots.try_into().map_err(|_| missing("frames"))?,
            submitted: 0,
            budget: Rc::new(Budget {
                limit,
                used: Cell::new(0),
            }),
            capabilities,
            device,
            queue,
            residency,
        })
    }

    fn slot(device: &ProtocolObject<dyn MTLDevice>) -> io::Result<Slot> {
        let table = MTL4ArgumentTableDescriptor::new();
        table.setMaxBufferBindCount(1);
        table.setMaxTextureBindCount(1);
        let records = device
            .newBufferWithLength_options(
                RECORDS * size_of::<Record>(),
                MTLResourceOptions::StorageModeShared
                    | MTLResourceOptions::CPUCacheModeWriteCombined,
            )
            .ok_or(io::ErrorKind::OutOfMemory)?;
        let arguments = (device.newArgumentTableWithDescriptor_error(&table)).map_err(refused)?;
        Ok(Slot {
            allocator: (device.newCommandAllocator()).ok_or(io::ErrorKind::OutOfMemory)?,
            commands: (device.newCommandBuffer()).ok_or(io::ErrorKind::OutOfMemory)?,
            pass: MTL4RenderPassDescriptor::new(),
            arguments,
            records,
            ticket: 0,
            held: Vec::new(),
        })
    }

    fn pipelines(
        device: &ProtocolObject<dyn MTLDevice>,
    ) -> io::Result<[Object<dyn MTLRenderPipelineState>; 2]> {
        let library = device
            .newLibraryWithSource_options_error(
                &NSString::from_str(include_str!("compose.metal")),
                None,
            )
            .map_err(refused)?;
        let make = |fragment: &NSString| {
            let descriptor = MTLRenderPipelineDescriptor::new();
            descriptor
                .setVertexFunction(library.newFunctionWithName(ns_string!("corner")).as_deref());
            descriptor.setFragmentFunction(library.newFunctionWithName(fragment).as_deref());
            // SAFETY: a pipeline has eight colour attachments.
            let color = unsafe { descriptor.colorAttachments().objectAtIndexedSubscript(0) };
            color.setPixelFormat(FORMAT);
            color.setBlendingEnabled(true);
            color.setSourceRGBBlendFactor(MTLBlendFactor::One);
            color.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            color.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            color.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            (device.newRenderPipelineStateWithDescriptor_error(&descriptor)).map_err(refused)
        };
        Ok([make(ns_string!("fill"))?, make(ns_string!("paint"))?])
    }

    #[must_use]
    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    /// The bytes of the textures that exist, those of frames in progress too.
    #[must_use]
    pub fn used(&self) -> u64 {
        self.budget.used.get()
    }

    /// A new texture for frames and for the CPU.
    ///
    /// # Errors
    /// `InvalidInput` for a size out of the limits, `StorageFull` over budget.
    pub fn texture(&self, size: [usize; 2]) -> io::Result<Texture> {
        self.make(size, false, false, |descriptor| {
            self.device.newTextureWithDescriptor(descriptor)
        })
    }

    /// The picture that an `IOSurface` holds, without a copy. It is counted as
    /// memory of this core for as long as the texture exists. `bottom_up` says
    /// that the first row in memory is the bottom one, as OpenGL draws.
    ///
    /// # Errors
    /// As [`Self::texture`], and `InvalidData` if the surface is not BGRA.
    pub fn import(&self, surface: &IOSurfaceRef, bottom_up: bool) -> io::Result<Texture> {
        if surface.bytes_per_element() != 4
            || surface.pixel_format() != u32::from_be_bytes(*b"BGRA")
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.make(
            [surface.width(), surface.height()],
            bottom_up,
            false,
            |descriptor| {
                (self.device).newTextureWithDescriptor_iosurface_plane(descriptor, surface, 0)
            },
        )
    }

    fn validate_size(&self, [w, h]: [usize; 2]) -> io::Result<()> {
        let sides = 1..=self.capabilities.max_side;
        if !sides.contains(&w) || !sides.contains(&h) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(())
    }

    fn make(
        &self,
        size: [usize; 2],
        bottom_up: bool,
        read_only: bool,
        create: impl FnOnce(&MTLTextureDescriptor) -> Option<Object<dyn MTLTexture>>,
    ) -> io::Result<Texture> {
        self.validate_size(size)?;
        let [w, h] = size;
        let left = self.budget.limit.saturating_sub(self.used());
        if (w * h * 4) as u64 > left {
            return Err(io::ErrorKind::StorageFull.into());
        }
        autoreleasepool(|_| {
            // SAFETY: both sides are in the limits of the device.
            let descriptor = unsafe {
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    FORMAT, w, h, false,
                )
            };
            descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
            descriptor.setStorageMode(MTLStorageMode::Shared);
            let texture = create(&descriptor).ok_or(io::ErrorKind::OutOfMemory)?;
            let bytes = MTLResource::allocatedSize(&*texture) as u64;
            if bytes > left {
                return Err(io::ErrorKind::StorageFull.into());
            }
            self.residency
                .addAllocation(ProtocolObject::from_ref(&*texture));
            self.residency.commit();
            self.budget.used.set(self.used() + bytes);
            Ok(Texture(Rc::new(Resource {
                texture,
                residency: self.residency.clone(),
                budget: Rc::clone(&self.budget),
                bytes,
                size,
                bottom_up,
                read_only,
            })))
        })
    }

    /// Whether `texture` was made here.
    fn owns(&self, texture: &Texture) -> bool {
        Rc::ptr_eq(&self.budget, &texture.0.budget)
    }

    /// Whether the GPU is done with the frame.
    #[must_use]
    pub fn finished(&self, ticket: Ticket) -> bool {
        self.done.signaledValue() >= ticket.0
    }

    /// Lets go of the textures of the frames that ended.
    pub fn collect(&mut self) {
        let done = self.done.signaledValue();
        for slot in self.slots.iter_mut().filter(|slot| slot.ticket <= done) {
            slot.held.clear();
        }
    }

    /// # Errors
    /// `TimedOut` if the GPU takes longer.
    pub fn wait(&mut self, ticket: Ticket, limit: Duration) -> io::Result<()> {
        let ms = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
        if ticket.0 > self.submitted {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if !self.done.waitUntilSignaledValue_timeoutMS(ticket.0, ms) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.collect();
        Ok(())
    }

    /// Draws `rects` on `target`, the first one at the bottom, and returns
    /// before the GPU does it. Frames are drawn in the order they come.
    ///
    /// # Errors
    /// `WouldBlock` if the GPU still has as many frames as it may have.
    /// `InvalidInput` for a texture of another core, one that is also the
    /// target, numbers that are not finite or too many rectangles. Then nothing
    /// was drawn.
    pub fn draw(&mut self, target: &Texture, load: Load, rects: &[Rect<'_>]) -> io::Result<Ticket> {
        if !self.owns(target) || target.0.read_only {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let place = Target {
            texture: &target.0.texture,
            size: target.size(),
            bottom_up: target.0.bottom_up,
            own: Some(target),
        };
        self.submit(place, load, rects, |queue, commands| {
            // SAFETY: one ended command buffer, which its slot keeps.
            unsafe { queue.commit_count(commands, 1) };
        })
    }

    /// `commit` gives the only command buffer of the frame to the queue.
    fn submit(
        &mut self,
        target: Target<'_>,
        load: Load,
        rects: &[Rect<'_>],
        commit: impl FnOnce(
            &ProtocolObject<dyn MTL4CommandQueue>,
            NonNull<NonNull<ProtocolObject<dyn MTL4CommandBuffer>>>,
        ),
    ) -> io::Result<Ticket> {
        if rects.len() > RECORDS {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let done = self.done.signaledValue();
        let slot = (self.slots.iter().position(|slot| slot.ticket <= done))
            .ok_or(io::ErrorKind::WouldBlock)?;
        let mut count = 0;
        let mut cpu_base = None;
        let mut pictures = [None; RECORDS];
        for rect in rects {
            if let Source::Texture { texture, .. } = rect.source
                && (!self.owns(texture)
                    || (target.own).is_some_and(|own| Rc::ptr_eq(&texture.0, &own.0)))
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let Some(record) = record(rect, &target)? else {
                continue;
            };
            // The slot owns one shared buffer for the whole submission. Only
            // ask for its mapped address if there is a visible rectangle.
            let records = cpu_base
                .get_or_insert_with(|| self.slots[slot].records.contents().cast::<Record>());
            // SAFETY: the buffer has room for `RECORDS` of these, `count` is
            // below the number of rectangles, and the GPU ended the last frame
            // that read it. Shared memory is mapped for as long as it exists.
            unsafe {
                records.add(count).write(record);
            }
            if let Source::Texture { texture, .. } = rect.source {
                pictures[count] = Some(texture);
            }
            count += 1;
        }
        let slot = &mut self.slots[slot];
        slot.held.clear();
        slot.held.extend(target.own.cloned());
        slot.held
            .extend(rects.iter().filter_map(|rect| match rect.source {
                Source::Texture { texture, .. } => Some(texture.clone()),
                Source::Color(_) => None,
            }));
        autoreleasepool(|_| {
            slot.allocator.reset();
            slot.commands
                .beginCommandBufferWithAllocator(&slot.allocator);
            // SAFETY: a pass has eight colour attachments.
            let color = unsafe { slot.pass.colorAttachments().objectAtIndexedSubscript(0) };
            color.setTexture(Some(target.texture));
            color.setStoreAction(MTLStoreAction::Store);
            color.setLoadAction(match load {
                Load::Clear([red, green, blue, alpha]) => {
                    color.setClearColor(MTLClearColor {
                        red,
                        green,
                        blue,
                        alpha,
                    });
                    MTLLoadAction::Clear
                }
                Load::Keep => MTLLoadAction::Load,
                Load::Discard => MTLLoadAction::DontCare,
            });
            let encoder = slot.commands.renderCommandEncoderWithDescriptor(&slot.pass);
            color.setTexture(None);
            let Some(encoder) = encoder else {
                slot.commands.endCommandBuffer();
                slot.held.clear();
                return Err(io::ErrorKind::OutOfMemory.into());
            };
            // A target of an earlier frame may be a texture of this one, and
            // Metal 4 orders nothing by itself.
            encoder.barrierAfterQueueStages_beforeStages_visibilityOptions(
                MTLStages::Fragment,
                MTLStages::Vertex | MTLStages::Fragment,
                MTL4VisibilityOptions::Device,
            );
            encoder.setArgumentTable_atStages(
                &slot.arguments,
                MTLRenderStages::Vertex | MTLRenderStages::Fragment,
            );
            let mut last = None;
            // No address is bound for a clear-only pass.
            let gpu_base = if count == 0 {
                0
            } else {
                slot.records.gpuAddress()
            };
            for (i, picture) in pictures[..count].iter().enumerate() {
                let pipeline = usize::from(picture.is_some());
                if last.replace(pipeline) != Some(pipeline) {
                    encoder.setRenderPipelineState(&self.pipelines[pipeline]);
                }
                let record = gpu_base + (i * size_of::<Record>()) as u64;
                // SAFETY: the table has these indices. The record is written,
                // and the slot keeps its buffer and the texture.
                unsafe {
                    slot.arguments.setAddress_atIndex(record, 0);
                    if let Some(Texture(picture)) = picture {
                        (slot.arguments).setTexture_atIndex(picture.texture.gpuResourceID(), 0);
                    }
                    encoder.drawPrimitives_vertexStart_vertexCount(
                        MTLPrimitiveType::TriangleStrip,
                        0,
                        4,
                    );
                }
            }
            encoder.endEncoding();
            slot.commands.endCommandBuffer();
            self.submitted += 1;
            slot.ticket = self.submitted;
            let mut commands = [NonNull::from(&*slot.commands)];
            commit(&self.queue, NonNull::from(&mut commands[0]));
            self.queue
                .signalEvent_value(ProtocolObject::from_ref(&*self.done), self.submitted);
            Ok(Ticket(self.submitted))
        })
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // The buffers and textures of a frame must outlive it, and Metal 4 does
        // not see to that. If the GPU does not end, they stay for good.
        if self
            .done
            .waitUntilSignaledValue_timeoutMS(self.submitted, 2000)
        {
            return;
        }
        std::mem::forget((self.queue.clone(), self.residency.clone()));
        std::mem::forget((self.pipelines.clone(), self.done.clone()));
        for slot in &mut self.slots {
            std::mem::forget((slot.allocator.clone(), slot.commands.clone()));
            std::mem::forget((slot.arguments.clone(), slot.records.clone()));
            std::mem::forget(std::mem::take(&mut slot.held));
        }
    }
}

/// Where a frame is drawn.
struct Target<'a> {
    texture: &'a ProtocolObject<dyn MTLTexture>,
    size: [usize; 2],
    bottom_up: bool,
    /// Kept until the frame ends. A drawable keeps itself.
    own: Option<&'a Texture>,
}

/// The part of `rect` that is seen, or nothing.
fn record(rect: &Rect<'_>, target: &Target<'_>) -> io::Result<Option<Record>> {
    let [width, height] = target.size;
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
    let ([l, t, r, b], [cl, ct, cr, cb]) = (rect.frame, rect.clip);
    if !finite(&rect.frame) || !finite(&rect.clip) || !(0. ..=1.).contains(&rect.alpha) {
        return Err(invalid());
    }
    let (width, height) = (width as f32, height as f32);
    let seen = [
        l.max(cl).max(0.),
        t.max(ct).max(0.),
        r.min(cr).min(width),
        b.min(cb).min(height),
    ];
    if seen[0] >= seen[2] || seen[1] >= seen[3] || rect.alpha == 0. {
        return Ok(None);
    }
    let area = |[l, t, r, b]: [f32; 4], [w, h]: [f32; 2]| [l / w, t / h, (r - l) / w, (b - t) / h];
    let mut out = Record {
        area: area(seen, [width, height]),
        from: [0.; 4],
        inside: [0.; 4],
        color: [rect.alpha; 4],
        opaque: 0.,
        _end: [0.; 3],
    };
    match rect.source {
        Source::Color(color) => {
            if !finite(&color) {
                return Err(invalid());
            }
            out.color = color.map(|channel| channel * rect.alpha);
        }
        Source::Texture {
            texture,
            crop: [u0, v0, u1, v1],
            opaque,
        } => {
            let [w, h] = texture.size().map(|side| side as f32);
            if !(finite(&[u0, v0, u1, v1]) && 0. <= u0 && u0 < u1 && u1 <= w)
                || !(0. <= v0 && v0 < v1 && v1 <= h)
            {
                return Err(invalid());
            }
            // From the target to the texels of the crop.
            let at = |x: f32, from: [f32; 2], to: [f32; 2]| {
                to[0] + (x - from[0]) / (from[1] - from[0]) * (to[1] - to[0])
            };
            let mut from = [
                at(seen[0], [l, r], [u0, u1]),
                at(seen[1], [t, b], [v0, v1]),
                at(seen[2], [l, r], [u0, u1]),
                at(seen[3], [t, b], [v0, v1]),
            ];
            // Never a texel outside of the crop, at any scale.
            let half = |low: f32, high: f32| {
                let edge = 0.5_f32.min((high - low) / 2.);
                [low + edge, high - edge]
            };
            let ([left, right], [top, bottom]) = (half(u0, u1), half(v0, v1));
            let mut inside = [left, top, right, bottom];
            if texture.0.bottom_up {
                from = [from[0], h - from[1], from[2], h - from[3]];
                inside = [left, h - bottom, right, h - top];
            }
            out.from = area(from, [w, h]);
            out.inside = [inside[0] / w, inside[1] / h, inside[2] / w, inside[3] / h];
            out.opaque = f32::from(u8::from(opaque));
        }
    }
    if target.bottom_up {
        let ([_, top, _, height], [_, v, _, rows]) = (&mut out.area, &mut out.from);
        *top = 1. - *top - *height;
        (*v, *rows) = (*v + *rows, -*rows);
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests;
