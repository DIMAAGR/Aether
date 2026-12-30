//! Readable units. Interfaces share these so a value reads the same in both.
use crate::units::{GIB, KIB, MIB};

pub fn bytes(n: u64) -> String {
    let v = n as f64;
    match n {
        0..KIB => format!("{n} B"),
        KIB..MIB => format!("{:.0} KB", v / KIB as f64),
        MIB..GIB => format!("{:.0} MB", v / MIB as f64),
        _ => format!("{:.1} GB", v / GIB as f64),
    }
}
pub fn millis(ms: f64) -> String {
    let a = ms.abs();
    if a >= 1000. {
        format!("{:.2} s", ms / 1000.)
    } else if a >= 10. {
        format!("{ms:.0} ms")
    } else if a >= 1. {
        format!("{ms:.1} ms")
    } else {
        format!("{:.0} µs", ms * 1000.)
    }
}
pub fn seconds(s: f64) -> String {
    if s >= 60. {
        format!("{}m {:02.0}s", (s / 60.) as u64, (s % 60.).floor())
    } else if s >= 10. {
        format!("{s:.1} s")
    } else {
        format!("{s:.2} s")
    }
}
/// `02:41:08`
pub fn clock(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
pub fn ago(now: u64, at: u64) -> String {
    match now.saturating_sub(at) {
        0..60 => "now".into(),
        s @ 60..3600 => format!("{}m ago", s / 60),
        s @ 3600..86400 => format!("{}h ago", s / 3600),
        s => format!("{}d ago", s / 86400),
    }
}
/// Value with the unit a series declares.
pub fn value(v: f64, unit: &str) -> String {
    match unit {
        "ms" => millis(v),
        "s" => seconds(v),
        "bytes" => bytes(v.max(0.) as u64),
        "" => format!("{v:.0}"),
        _ if v.fract() == 0. => format!("{v:.0} {unit}"),
        _ => format!("{v:.2} {unit}"),
    }
}

/// Local wall clock, without a date library.
pub fn local(at: u64) -> (i32, u32, u32, String) {
    let t = at as libc::time_t;
    // SAFETY: an all-zero `tm` is a valid value for localtime_r to overwrite.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers reference live locals for the duration of the call.
    unsafe { libc::localtime_r(&t, &mut tm) };
    (
        tm.tm_year + 1900,
        tm.tm_mon as u32 + 1,
        tm.tm_mday as u32,
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec),
    )
}
pub fn time(at: u64) -> String {
    local(at).3
}
pub fn date(at: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, m, d, _) = local(at);
    format!("{} {d}", MONTHS[(m as usize - 1).min(11)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_labels_change_at_binary_boundaries() {
        for (n, label) in [
            (1_023, "1023 B"),
            (1_024, "1 KB"),
            (1_048_575, "1024 KB"),
            (1_048_576, "1 MB"),
            (1_073_741_823, "1024 MB"),
            (1_073_741_824, "1.0 GB"),
        ] {
            assert_eq!(bytes(n), label);
        }
    }
    #[test]
    fn units() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(130_436_648), "124 MB");
        assert_eq!(millis(14230.), "14.23 s");
        assert_eq!(millis(0.135), "135 µs");
        assert_eq!(clock(9668), "02:41:08");
        assert_eq!(seconds(63.099), "1m 03s");
        assert_eq!(ago(1000, 990), "now");
        assert_eq!(ago(7300, 0), "2h ago");
        assert_eq!(value(185., ""), "185");
    }
}
