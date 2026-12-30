//! Display settings and the receipt returned to the opening owner.
use crate::core::constants::android::window::MAX_BUFFER_EDGE;
use super::*;

#[cfg(any(feature = "keystore", test))]
impl VsyncReceipt {
    pub(crate) fn finish(self) -> io::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
            .ok_or_else(|| io::Error::other("vsync collection not completed"))?
    }
}

impl DisplayConfiguration {
    /// `opens` is the first size of the window, in points of the Mac.
    pub(crate) fn desktop(
        points: Option<[u32; 2]>,
        zoom: u32,
        opens: [u32; 2],
    ) -> io::Result<Self> {
        // Choose once, never during a drag. Keep dp per point unchanged
        // when a full Retina drawable would exceed one GL transfer.
        let points = points.unwrap_or([1920, 1280]);
        let scale = if points.iter().all(|&axis| axis <= 2048) {
            2
        } else {
            1
        };
        let [width, height] = points.map(|p| p.min(4096) * scale);
        if width < 240 || height < 240 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Reserve coordinates, not buffers. Displays may be attached after
        // launch. Each frame still needs the compositor's exact size grant.
        let mut display = Self::new(4096, 4096, 120 * scale * zoom / 100)?;
        display.desktop_scale = scale;
        let [w, h] = opens.map(|side| side.clamp(240, 4096) * scale);
        display.initial_task = Some([w.min(width) as i32, h.min(height) as i32]);
        Ok(display)
    }

    pub(crate) fn desktop_extent(self) -> Option<[u32; 3]> {
        self.initial_task
            .map(|_| [self.width, self.height, self.desktop_scale])
    }

    /// The size the window opens with, in points.
    pub(crate) fn opening(self) -> Option<[u32; 2]> {
        let size = self.initial_task?;
        Some(size.map(|side| side.unsigned_abs() / self.desktop_scale))
    }

    pub(in super::super) fn density_dpi(self) -> u32 {
        self.density_dpi
    }
    pub fn new(width: u32, height: u32, density_dpi: u32) -> io::Result<Self> {
        if !(1..=MAX_BUFFER_EDGE as u32).contains(&width)
            || !(1..=MAX_BUFFER_EDGE as u32).contains(&height)
            || !(1..=1280).contains(&density_dpi)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            width,
            height,
            density_dpi,
            refresh: vsync::Refresh::DEFAULT,
            initial_task: None,
            desktop_scale: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::DisplayConfiguration;

    #[test]
    fn accepts_only_buffer_edges_in_the_admitted_range() {
        for edge in [1, 16_384] {
            assert!(DisplayConfiguration::new(edge, 1, 160).is_ok());
            assert!(DisplayConfiguration::new(1, edge, 160).is_ok());
        }
        for edge in [0, 16_385, u32::MAX] {
            assert!(DisplayConfiguration::new(edge, 1, 160).is_err());
            assert!(DisplayConfiguration::new(1, edge, 160).is_err());
        }
    }
}
