//! Project display state into Binder replies after validating each request.
use super::*;

/// r1 `DisplayInfo.writeToParcel` for the built-in display.
/// `appWidth` and `appHeight` are the part of the display that apps have: here
/// the window. What asks for no Activity, like the resources of the application
/// after a WebView joined them, measures the screen by them.
fn write_display_info(writer: &mut Writer, config: DisplayConfiguration, app: [i32; 2]) {
    let (width, height) = (config.width as i32, config.height as i32);
    let dpi = config.density_dpi;
    let hz = config.refresh.hz();
    writer
        .i32(0) // layer stack
        .i32(FLAGS)
        .i32(TYPE_INTERNAL)
        .i32(DEFAULT_DISPLAY)
        .i32(0) // display group
        .string("android.view.DisplayAddress$Physical")
        .i64(0) // physical display id
        .i32(-1) // no device product info
        .string8(Some(NAME));
    // App size, smallest and largest nominal app sizes, logical size.
    writer
        .i32(app[0])
        .i32(app[1])
        .i32(width.min(height))
        .i32(width.min(height))
        .i32(width.max(height))
        .i32(width.max(height))
        .i32(width)
        .i32(height);
    writer
        .i32(-1) // no cutout
        .i32(0) // rotation
        .i32(MODE_ID)
        .f32(0.0) // render frame rate
        .i32(MODE_ID) // default mode
        .i32(-1); // no user preferred mode
    // The supported modes, then the modes apps may pick.
    for _ in 0..2 {
        writer
            .i32(1)
            .i32(MODE_ID)
            .i32(width)
            .i32(height)
            .f32(hz)
            .f32(hz)
            .i32(0) // not synthetic
            .i32(0) // alternative refresh rates
            .i32(0); // HDR types
    }
    writer
        .i32(0) // color mode default
        .i32(1)
        .i32(0) // supported color modes
        .i32(-1) // no HDR capabilities
        .i32(0) // no minimal post-processing
        .i32(dpi as i32)
        .f32(dpi as f32)
        .f32(dpi as f32)
        .i64(0) // app vsync offset
        .i64(0) // presentation deadline
        .i32(STATE_ON)
        .i32(STATE_ON)
        .i32(0) // owner uid
        .string8(None)
        .string8(Some(UNIQUE_ID))
        .i32(0) // remove mode
        .f32(0.0); // refresh rate override
    // Brightness: minimum, maximum and the default setting 102 of 1–255.
    writer.f32(0.0).f32(1.0).f32(101.0 / 254.0);
    writer
        .i32(1)
        .i32(0) // no rounded corners
        .i32(0) // user disabled HDR types
        .i32(0); // install orientation
    let shape = format!("M0,0 L{width},0 L{width},{height} L0,{height} Z");
    writer
        .i32(1)
        .string8(Some(&shape))
        .i32(width)
        .i32(height)
        .f32(1.0) // physical pixel ratio
        .i32(0) // rotation
        .i32(0) // offset x
        .i32(0) // offset y
        .f32(1.0); // scale
    writer
        .i32(0) // no layout limited refresh rate
        .f32(f32::NAN) // HDR/SDR ratio
        .i32(0) // thermal refresh rate throttling
        .string8(Some("default"));
}

impl<'a, A: App> DisplayManager<'a, A> {
    pub(super) fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        if call.code == GET_DISPLAY_INFO {
            if !call.objects.is_empty() {
                return Err(malformed(io::ErrorKind::InvalidData.into()));
            }
            let display = request.i32().map_err(malformed)?;
            finish(&request)?;
            if display != DEFAULT_DISPLAY {
                return Ok(Parcel::new(vec![0; 8], Vec::new()));
            }
            let bytes = self.info.get_or_insert_with(|| {
                let mut reply = Writer::default();
                reply.i32(0).i32(1);
                write_display_info(&mut reply, self.config, self.app_size);
                reply.bytes.into_boxed_slice()
            });
            // The transport owns each reply. No references or handles are shared.
            return Ok(Parcel::new(bytes.to_vec(), Vec::new()));
        }
        let mut reply = Writer::default();
        reply.i32(0);
        match call.code {
            REGISTER_CALLBACK_WITH_EVENT_MASK => self.register(call, &mut request)?,
            GET_DISPLAY_IDS => {
                request.i32().map_err(malformed)?; // disabled ones too
                finish(&request)?;
                reply.i32(1).i32(DEFAULT_DISPLAY);
            }
            GET_WIFI_DISPLAY_STATUS => {
                finish(&request)?;
                // Present, unavailable, not scanning, not connected, with no
                // active display, none known and an empty session.
                reply.i32(1).i32(0).i32(0).i32(0).i32(0).i32(0);
                reply.i32(1).i32(0).string("").string("").string("");
            }
            GET_STABLE_DISPLAY_SIZE => {
                finish(&request)?;
                // The natural size of this display, which never rotates.
                (reply.i32(1))
                    .i32(self.config.width as i32)
                    .i32(self.config.height as i32);
            }
            GET_PREFERRED_WIDE_GAMUT_COLOR_SPACE_ID => {
                finish(&request)?;
                reply.i32(SRGB);
            }
            GET_OVERLAY_SUPPORT => {
                finish(&request)?;
                // Present, with a native object: the stable parcelable of
                // `gui::OverlayProperties`, sized, with no combination and
                // no mixed color spaces.
                reply.i32(1).i32(1).i32(12).i32(0).i32(0);
            }
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }
}
