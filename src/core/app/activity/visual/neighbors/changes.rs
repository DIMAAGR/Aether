//! A failed registration leaves the previous staging set available for retry.
use super::*;

impl Watch {
    /// Prepare staging before consuming a catalogue signal. A failed
    /// subscription must not discard a package delta the caller never saw.
    pub(super) fn follow_stages(&mut self, staged: &[PathBuf]) -> io::Result<()> {
        for path in staged {
            if !self.staged.iter().any(|(known, _)| known == path) {
                let folder = File::open(path).ok();
                if let Some(folder) = &folder {
                    self.changes.follow(folder)?;
                }
                self.staged.push((path.clone(), folder));
            }
        }
        self.staged.retain(|(path, _)| staged.contains(path));
        Ok(())
    }
}
