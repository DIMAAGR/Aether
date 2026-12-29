//! Each session owns its overrides while unmodified defaults remain shared.
use super::*;

// Each known group starts at zero for OUT_DEFAULT. Represent this implicit
// default by absence. An explicit zero on another route overrides fallback.
pub(super) fn set_index(
    indices: &mut BTreeMap<(i32, Output), i32>,
    group: i32,
    output: Output,
    index: i32,
) {
    if output.0 == OUT_DEFAULT && index == 0 {
        indices.remove(&(group, output));
    } else {
        indices.insert((group, output), index);
    }
}

pub(super) fn stream_group(stream: i32) -> Result<i32, i32> {
    let group = STRATEGIES
        .iter()
        .flat_map(|s| s.attributes)
        .find(|a| a.stream == stream)
        .ok_or(EX_ILLEGAL_STATE)?
        .group;
    Ok(group)
}

// The default r1 engine matches only the stream itself. Its attributes
// share one volume group. No device index or host volume is changed here.
pub(super) fn init_volume(
    ranges: &mut [(i32, i32, i32)],
    stream: i32,
    low: i32,
    high: i32,
) -> Result<i32, i32> {
    let group = stream_group(stream)?;
    let entry = ranges
        .iter_mut()
        .find(|r| r.0 == group)
        .ok_or(EX_ILLEGAL_STATE)?;
    // AudioPolicyManager ignores negative bounds without changing the curve.
    if low >= 0 && high >= 0 {
        *entry = (group, low, high);
    }
    Ok(group)
}

// Android 15 r1 VolumeCurve::volIndexToDb, audio_policy_volumes.xml and
// default_volume_tables.xml (Apache-2.0). No active streams or absolute
// volume drivers in this domain. This calculation never opens a route.
pub(super) fn stream_db(
    stream: i32,
    index: i32,
    device: &Output,
    low: i32,
    high: i32,
) -> Result<f32, i32> {
    let points: [(i64, f32); 4] = match stream {
        // Headset, speaker, earpiece and external media share these points.
        3 if device.0 != 138 => [(1, -58.0), (20, -40.0), (60, -17.0), (100, 0.0)],
        4 if matches!(device.0, 140 | 142) && device.1.is_empty() => {
            [(0, -29.7), (33, -20.1), (66, -10.2), (100, 0.0)]
        }
        _ => return Err(EX_UNSUPPORTED_OPERATION),
    };
    if low < 0 || high < 0 {
        return Ok(f32::NAN);
    }
    if high < low {
        return Err(EX_ILLEGAL_STATE);
    }
    const MIN_DB: f32 = -758.0;
    if index == 0 && low > 0 {
        return Ok(MIN_DB);
    }
    let value = index.clamp(low, high);
    let step = if low == high {
        i64::from(low)
    } else {
        (1 + points[3].0 - points[0].0) * i64::from(value - low) / i64::from(high - low)
    };
    if step < points[0].0 {
        return Ok(MIN_DB);
    }
    for ((a, x), (b, y)) in points.into_iter().zip(points.into_iter().skip(1)) {
        if step < b {
            return Ok(x + (step - a) as f32 * ((y - x) / (b - a) as f32));
        }
    }
    Ok(points[3].1)
}
