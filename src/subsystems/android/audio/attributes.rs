//! A route description is a policy key, never a request to open the host device.
use super::*;

fn write_attributes(out: &mut Writer, a: &Attribute) {
    out.parcelable(|attr| {
        // VolumeGroup::getSupportedAttributes also marks playback sources invalid.
        attr.i32(a.content).i32(a.usage).i32(-1).i32(a.flags);
        attr.i32(i32::from(!a.tag.is_empty()));
        if !a.tag.is_empty() {
            attr.string(a.tag);
        }
    });
}

pub(super) fn write_volume_groups(out: &mut Writer) {
    // One legacy stream per configured group. Preserve strategy order inside
    // each group, including repeated usages with different flags or tags.
    out.i32(strategies::VOLUME_GROUPS.len() as i32);
    for &(group, name, stream) in strategies::VOLUME_GROUPS {
        let attributes = STRATEGIES
            .iter()
            .flat_map(|s| s.attributes)
            .filter(|a| a.group == group);
        out.parcelable(|item| {
            item.i32(group).string(name);
            // The parcel puts the count before the attributes. Backfill it
            // from the entries actually emitted, without a second scan.
            let offset = item.bytes.len();
            item.i32(0);
            let mut count = 0i32;
            for a in attributes {
                write_attributes(item, a);
                count += 1;
            }
            item.bytes[offset..offset + 4].copy_from_slice(&count.to_le_bytes());
            item.i32(1).i32(stream);
        });
    }
}

pub(super) fn write_strategies(out: &mut Writer) {
    out.i32(STRATEGIES.len() as i32);
    for strategy in STRATEGIES {
        out.parcelable(|item| {
            item.i32(strategy.id)
                .string(strategy.name)
                .i32(strategy.attributes.len() as i32);
            for a in strategy.attributes {
                item.parcelable(|ex| {
                    write_attributes(ex, a);
                    ex.i32(a.stream).i32(a.group);
                });
            }
        });
    }
}

impl Output {
    pub(super) fn parse(kind: i32, connection: String) -> Result<Self, i32> {
        match (kind, connection.as_str()) {
            (OUT_DEFAULT | 133..=135 | 139..=142 | 144, "")
            | (130 | 133 | 137 | 145, "usb")
            | (131 | 143, "virtual")
            | (132 | 133 | 137, "bt-sco")
            | (133, "hdmi" | "hdmi-arc" | "hdmi-earc" | "spdif" | "ip-v4")
            | (133 | 136 | 137 | 145, "analog")
            | (133 | 136 | 140, "bt-a2dp")
            | (137 | 140 | 146, "bt-le")
            | (138, "wireless") => Ok(Self(kind, connection)),
            // DEVICE_NONE converts successfully but fails the output-device
            // check in setVolumeCurveIndex. BAD_VALUE maps to IllegalArgument.
            (0, "") => Err(EX_ILLEGAL_ARGUMENT),
            _ => Err(EX_UNSUPPORTED_OPERATION),
        }
    }
}

pub(super) fn playback_stream(
    reader: &mut Reader<'_>,
    code: u32,
) -> Result<&'static Attribute, i32> {
    let (content, usage, source, flags, tag) = reader
        .parcelable(|fields| {
            let data = (fields.i32()?, fields.i32()?, fields.i32()?, fields.i32()?);
            let tag = match fields.i32()? {
                0 => String::new(),
                1 => fields.string()?,
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            if !fields.is_empty() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok((data.0, data.1, data.2, data.3, tag))
        })
        .map_err(|_| EX_BAD_PARCELABLE)?;
    // AudioAttributes.Builder.build() mutes haptics by default (r1, line 848).
    // It does not affect strategy selection. Keep all routing flags intact.
    const FLAG_MUTE_HAPTIC: i32 = 1 << 11;
    let flags = flags & !FLAG_MUTE_HAPTIC;
    if source != -1 {
        return Err(EX_UNSUPPORTED_OPERATION);
    }
    // AudioService::checkVolumeRangeInitialization builds legacy
    // attributes. These strategies specify usage with wildcard content.
    // Only match the four explicit content overrides in that check.
    let content = match (code, content, usage) {
        (MAX_VOLUME | MIN_VOLUME, 4, 4 | 6) | (MAX_VOLUME | MIN_VOLUME, 1, 2 | 11)
            if flags == 0 && tag.is_empty() =>
        {
            0
        }
        _ => content,
    };
    STRATEGIES
        .iter()
        .flat_map(|s| s.attributes)
        .find(|a| (a.content, a.usage, a.flags, a.tag) == (content, usage, flags, tag.as_str()))
        .ok_or(EX_UNSUPPORTED_OPERATION)
}

pub(super) fn query(reader: &mut Reader<'_>, code: u32) -> Result<Request, i32> {
    let attr = playback_stream(reader, code)?;
    if code == DEVICES {
        return match reader.i32().map_err(|_| EX_BAD_PARCELABLE)? {
            0 if attr.stream == 0 => Ok(Request::CommunicationOutputs),
            0 => Err(EX_UNSUPPORTED_OPERATION),
            1 => Ok(Request::VolumeOutputs(attr.group)),
            _ => Err(EX_BAD_PARCELABLE),
        };
    }
    Ok(Request::Index {
        group: attr.group,
        maximum: code == MAX_VOLUME,
    })
}
