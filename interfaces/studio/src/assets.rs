//! Everything the interface draws is embedded, so the bundle has no lookup path.
use gpui::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Assets;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )),*];
    };
}
icons!(
    "arrow-right",
    "arrow-up-right-from-square",
    "bell",
    "book",
    "chart-line",
    "check",
    "chevron-down",
    "chevron-right",
    "circle",
    "circle-check",
    "circle-notch",
    "circle-outline",
    "circle-question",
    "copy",
    "cube",
    "diagram-project",
    "download",
    "file-lines",
    "gauge",
    "gear",
    "github",
    "grip",
    "image",
    "list",
    "list-check",
    "magnifying-glass",
    "microchip",
    "pause",
    "play",
    "plus",
    "rotate-right",
    "route",
    "stopwatch",
    "table-cells-large",
    "table-columns",
    "tag",
    "terminal",
    "triangle-exclamation",
    "vials",
    "xmark",
);

pub const MARK: &str = "mark.png";

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == MARK {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/mark.png"))));
        }
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, data)| Cow::Borrowed(*data)))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| (*name).into())
            .collect())
    }
}

pub fn fonts(cx: &App) {
    let fonts: [&[u8]; 6] = [
        include_bytes!("../assets/fonts/Geist-Regular.ttf"),
        include_bytes!("../assets/fonts/Geist-Medium.ttf"),
        include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
        include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
        include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
        include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf"),
    ];
    // A missing face falls back to the system font, which is still legible.
    let _ = cx
        .text_system()
        .add_fonts(fonts.into_iter().map(Cow::Borrowed).collect());
}
