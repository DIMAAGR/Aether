//! r1 `Configuration`, `WindowConfiguration` and `CompatibilityInfo`, as
//! their `writeToParcel` lay them out.
use crate::subsystems::android::binder::wire::{Reader, Writer};
use std::io::{self, ErrorKind};

fn bad() -> io::Error {
    ErrorKind::InvalidData.into()
}

pub(super) fn float(reader: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(reader.i32()? as u32))
}

pub(super) fn put_float(writer: &mut Writer, value: f32) {
    writer.i32(value.to_bits() as i32);
}

/// `Parcel.writeTypedObject` presence.
pub(super) fn present(reader: &mut Reader<'_>) -> io::Result<bool> {
    match reader.i32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad()),
    }
}

/// `Parcel.writeString8`.
pub(super) fn string8(reader: &mut Reader<'_>) -> io::Result<Option<String>> {
    let n = reader.i32()?;
    if n == -1 {
        return Ok(None);
    }
    let n = usize::try_from(n).map_err(|_| bad())?;
    let bytes = reader.take(n.checked_add(1).ok_or_else(bad)?)?;
    if bytes[n] != 0 || bytes[..n].contains(&0) {
        return Err(bad());
    }
    String::from_utf8(bytes[..n].to_vec())
        .map(Some)
        .map_err(|_| bad())
}

pub(super) fn put_string8(writer: &mut Writer, value: Option<&str>) {
    let Some(value) = value else {
        writer.i32(-1);
        return;
    };
    writer.i32(value.len() as i32);
    writer.bytes.extend_from_slice(value.as_bytes());
    writer.bytes.push(0);
    writer
        .bytes
        .resize(writer.bytes.len().next_multiple_of(4), 0);
}

/// `android.graphics.Rect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl Rect {
    fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            left: reader.i32()?,
            top: reader.i32()?,
            right: reader.i32()?,
            bottom: reader.i32()?,
        })
    }

    fn write(&self, writer: &mut Writer) {
        writer
            .i32(self.left)
            .i32(self.top)
            .i32(self.right)
            .i32(self.bottom);
    }
}

/// `android.app.WindowConfiguration`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WindowConfiguration {
    pub(crate) bounds: Rect,
    pub(crate) app_bounds: Option<Rect>,
    pub(crate) max_bounds: Rect,
    pub(crate) windowing_mode: i32,
    pub(crate) activity_type: i32,
    pub(crate) always_on_top: i32,
    pub(crate) rotation: i32,
    pub(crate) display_rotation: i32,
}

impl WindowConfiguration {
    fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            bounds: Rect::read(reader)?,
            app_bounds: present(reader)?.then(|| Rect::read(reader)).transpose()?,
            max_bounds: Rect::read(reader)?,
            windowing_mode: reader.i32()?,
            activity_type: reader.i32()?,
            always_on_top: reader.i32()?,
            rotation: reader.i32()?,
            display_rotation: reader.i32()?,
        })
    }

    fn write(&self, writer: &mut Writer) {
        self.bounds.write(writer);
        match &self.app_bounds {
            Some(bounds) => {
                writer.i32(1);
                bounds.write(writer);
            }
            None => {
                writer.i32(0);
            }
        }
        self.max_bounds.write(writer);
        writer
            .i32(self.windowing_mode)
            .i32(self.activity_type)
            .i32(self.always_on_top)
            .i32(self.rotation)
            .i32(self.display_rotation);
    }
}

/// `android.content.res.Configuration`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Configuration {
    pub(crate) font_scale: f32,
    pub(crate) mcc: i32,
    pub(crate) mnc: i32,
    /// `LocaleList.toLanguageTags()`; r1 always writes a list.
    pub(crate) locales: String,
    pub(crate) user_set_locale: bool,
    pub(crate) touchscreen: i32,
    pub(crate) keyboard: i32,
    pub(crate) keyboard_hidden: i32,
    pub(crate) hard_keyboard_hidden: i32,
    pub(crate) navigation: i32,
    pub(crate) navigation_hidden: i32,
    pub(crate) orientation: i32,
    pub(crate) screen_layout: i32,
    pub(crate) color_mode: i32,
    pub(crate) ui_mode: i32,
    pub(crate) screen_width_dp: i32,
    pub(crate) screen_height_dp: i32,
    pub(crate) smallest_screen_width_dp: i32,
    pub(crate) density_dpi: i32,
    pub(crate) compat_screen_width_dp: i32,
    pub(crate) compat_screen_height_dp: i32,
    pub(crate) compat_smallest_screen_width_dp: i32,
    pub(crate) window: WindowConfiguration,
    pub(crate) assets_seq: i32,
    pub(crate) seq: i32,
    pub(crate) font_weight_adjustment: i32,
    pub(crate) grammatical_gender: i32,
}

impl Configuration {
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        let font_scale = float(reader)?;
        let mcc = reader.i32()?;
        let mnc = reader.i32()?;
        if !present(reader)? {
            return Err(bad());
        }
        let locales = string8(reader)?.ok_or_else(bad)?;
        Ok(Self {
            font_scale,
            mcc,
            mnc,
            locales,
            user_set_locale: present(reader)?,
            touchscreen: reader.i32()?,
            keyboard: reader.i32()?,
            keyboard_hidden: reader.i32()?,
            hard_keyboard_hidden: reader.i32()?,
            navigation: reader.i32()?,
            navigation_hidden: reader.i32()?,
            orientation: reader.i32()?,
            screen_layout: reader.i32()?,
            color_mode: reader.i32()?,
            ui_mode: reader.i32()?,
            screen_width_dp: reader.i32()?,
            screen_height_dp: reader.i32()?,
            smallest_screen_width_dp: reader.i32()?,
            density_dpi: reader.i32()?,
            compat_screen_width_dp: reader.i32()?,
            compat_screen_height_dp: reader.i32()?,
            compat_smallest_screen_width_dp: reader.i32()?,
            window: WindowConfiguration::read(reader)?,
            assets_seq: reader.i32()?,
            seq: reader.i32()?,
            font_weight_adjustment: reader.i32()?,
            grammatical_gender: reader.i32()?,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        put_float(writer, self.font_scale);
        writer.i32(self.mcc).i32(self.mnc).i32(1);
        put_string8(writer, Some(&self.locales));
        writer
            .i32(i32::from(self.user_set_locale))
            .i32(self.touchscreen)
            .i32(self.keyboard)
            .i32(self.keyboard_hidden)
            .i32(self.hard_keyboard_hidden)
            .i32(self.navigation)
            .i32(self.navigation_hidden)
            .i32(self.orientation)
            .i32(self.screen_layout)
            .i32(self.color_mode)
            .i32(self.ui_mode)
            .i32(self.screen_width_dp)
            .i32(self.screen_height_dp)
            .i32(self.smallest_screen_width_dp)
            .i32(self.density_dpi)
            .i32(self.compat_screen_width_dp)
            .i32(self.compat_screen_height_dp)
            .i32(self.compat_smallest_screen_width_dp);
        self.window.write(writer);
        writer
            .i32(self.assets_seq)
            .i32(self.seq)
            .i32(self.font_weight_adjustment)
            .i32(self.grammatical_gender);
    }
}

/// `android.content.res.CompatibilityInfo`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CompatibilityInfo {
    pub(crate) flags: i32,
    pub(crate) application_density: i32,
    pub(crate) application_scale: f32,
    pub(crate) application_inverted_scale: f32,
    pub(crate) application_density_scale: f32,
    pub(crate) application_density_inverted_scale: f32,
}

impl CompatibilityInfo {
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            flags: reader.i32()?,
            application_density: reader.i32()?,
            application_scale: float(reader)?,
            application_inverted_scale: float(reader)?,
            application_density_scale: float(reader)?,
            application_density_inverted_scale: float(reader)?,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.i32(self.flags).i32(self.application_density);
        for value in [
            self.application_scale,
            self.application_inverted_scale,
            self.application_density_scale,
            self.application_density_inverted_scale,
        ] {
            put_float(writer, value);
        }
    }
}
