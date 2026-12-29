//! Compact axis ordering shared by every motion pointer.
use super::{AXIS_LIMIT, Coords, MAX_AXES, io};

pub(super) fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

impl Coords {
    pub(super) fn bit(axis: u32) -> u64 {
        0x8000_0000_0000_0000 >> axis
    }

    /// Sets one axis; refused past r1's 64 axes or 30 values.
    pub(crate) fn set(&mut self, axis: u32, value: f32) -> io::Result<()> {
        if axis >= AXIS_LIMIT {
            return Err(bad());
        }
        let bit = Self::bit(axis);
        let index = (self.bits & !(u64::MAX >> axis)).count_ones() as usize;
        if self.bits & bit != 0 {
            self.values[index] = value;
            return Ok(());
        }
        if self.values.len() == MAX_AXES {
            return Err(bad());
        }
        self.bits |= bit;
        self.values.insert(index, value);
        Ok(())
    }
}
