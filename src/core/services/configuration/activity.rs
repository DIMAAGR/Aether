//! Paths in the build's immutable activity profile. The runtime root belongs
//! to each caller and is never captured by the parser.
use std::io;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct ActivityPaths {
    framework: Option<&'static str>,
    archive: Option<&'static str>,
    window: Option<&'static str>,
}

impl ActivityPaths {
    pub(crate) fn parse(lines: impl Iterator<Item = &'static str>) -> Self {
        let mut paths = Self::default();
        for line in lines {
            let Some((key, value)) = line.split_once(' ') else {
                continue;
            };
            let slot = match key {
                "--framework-assets" => &mut paths.framework,
                "--apex-archive" => &mut paths.archive,
                "--window-manager-profile" => &mut paths.window,
                _ => continue,
            };
            // The previous per-option lookup selected the first matching line.
            slot.get_or_insert(value);
        }
        paths
    }

    fn resolve(root: &Path, value: Option<&str>) -> io::Result<PathBuf> {
        Ok(root.join(value.ok_or(io::ErrorKind::InvalidData)?))
    }

    pub(crate) fn framework(&self, root: &Path) -> io::Result<PathBuf> {
        Self::resolve(root, self.framework)
    }

    pub(crate) fn archive(&self, root: &Path) -> io::Result<PathBuf> {
        Self::resolve(root, self.archive)
    }

    pub(crate) fn window(&self, root: &Path) -> io::Result<PathBuf> {
        Self::resolve(root, self.window)
    }
}
