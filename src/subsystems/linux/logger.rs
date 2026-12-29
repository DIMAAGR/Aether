//! `/dev/socket/logdw`: what liblog and bionic send to logd, written as text
//! on the standard error that the process was born with. The guest is free to
//! move its own number 2, as on Android.

use std::{fs::File, io::Write, sync::Arc};

/// `android_log_header_t`: id, thread and time, packed.
const HEADER: usize = 11;
/// `LOGGER_ENTRY_MAX_PAYLOAD`.
const MAX_PAYLOAD: usize = 4068;
/// `LOG_ID_EVENTS`, `LOG_ID_STATS` and `LOG_ID_SECURITY` carry binary data.
const BINARY: [u8; 3] = [2, 5, 6];
const PRIORITIES: &[u8] = b"XXVDIWEF";

/// The destination, and the distance from UTC when the session started.
#[derive(Clone)]
pub(super) struct Log {
    output: Arc<File>,
    offset: i64,
}

impl Log {
    pub(super) fn new(output: Arc<File>, offset: i64) -> Self {
        Self { output, offset }
    }

    /// One datagram. logd never answers, so a bad one is only dropped.
    pub(super) fn send(&self, datagram: &[u8]) {
        let pid = crate::platforms::process::pid();
        if let Some(line) = format(datagram, pid, self.offset) {
            let _ = (&*self.output).write_all(&line);
        }
    }
}

/// The `threadtime` line, as `__android_log_stderr_logger` writes it.
fn format(datagram: &[u8], pid: i32, offset: i64) -> Option<Vec<u8>> {
    let (header, payload) = datagram.split_at_checked(HEADER)?;
    if BINARY.contains(&header[0]) || payload.len() > MAX_PAYLOAD {
        return None;
    }
    let (priority, text) = payload.split_first()?;
    let end = text.iter().position(|byte| *byte == 0)?;
    let (tag, message) = (&text[..end], &text[end + 1..]);
    let message = message.split(|byte| *byte == 0).next()?;
    let message = message.strip_suffix(b"\n").unwrap_or(message);
    let thread = u16::from_le_bytes([header[1], header[2]]);
    let seconds = u32::from_le_bytes(header[3..7].try_into().ok()?);
    let nanos = u32::from_le_bytes(header[7..11].try_into().ok()?);
    let local = i64::from(seconds) + offset;
    let (month, day) = month_and_day(local.div_euclid(86_400));
    let clock = local.rem_euclid(86_400);
    let priority = char::from(*PRIORITIES.get(usize::from(*priority)).unwrap_or(&b'F'));
    let tag = String::from_utf8_lossy(tag);
    // Include the widest signed PID, four millisecond digits for a raw u32,
    // eight columns of tag padding, separators and the final newline.
    const FIXED_ROOM: usize = 52;
    let mut line = Vec::with_capacity(FIXED_ROOM + tag.len() + message.len());
    write!(
        &mut line,
        "{month:02}-{day:02} {:02}:{:02}:{:02}.{:03} {pid:5} {thread:5} {priority} {:<8}: ",
        clock / 3600,
        clock / 60 % 60,
        clock % 60,
        nanos / 1_000_000,
        tag,
    )
    .ok()?;
    line.extend_from_slice(message);
    line.push(b'\n');
    Some(line)
}

/// The civil month and day of a number of days since 1970.
fn month_and_day(days: i64) -> (i64, i64) {
    let day_of_era = (days + 719_468).rem_euclid(146_097);
    let year = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    (
        if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        },
        day,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn datagram(id: u8, thread: u16, at: Duration, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![id];
        bytes.extend(thread.to_le_bytes());
        bytes.extend((at.as_secs() as u32).to_le_bytes());
        bytes.extend(at.subsec_nanos().to_le_bytes());
        bytes.extend(payload);
        bytes
    }

    #[test]
    fn a_datagram_becomes_a_threadtime_line() {
        // 2024-02-29 23:30:05.042 UTC, read three hours to the west.
        let at = Duration::new(1_709_249_405, 42_000_000);
        let sent = datagram(0, 12, at, b"\x04Tag\0hello\nworld\0");
        assert_eq!(
            format(&sent, 345, -10_800).unwrap(),
            b"02-29 20:30:05.042   345    12 I Tag     : hello\nworld\n"
        );
        let crash = datagram(4, 12, at, b"\x07AndroidRuntime\0x\0");
        assert!(
            format(&crash, 1, 3600)
                .unwrap()
                .starts_with(b"03-01 00:30:05")
        );
        for bad in [
            datagram(2, 1, at, b"\x04Tag\0x\0"),
            datagram(0, 1, at, b"\x04Tag"),
            datagram(0, 1, at, b""),
            datagram(0, 1, at, &[1; MAX_PAYLOAD + 1]),
            vec![0; HEADER - 1],
        ] {
            assert_eq!(format(&bad, 1, 0), None);
        }
    }

    #[test]
    fn every_month_starts_where_it_should() {
        let (mut days, lengths) = (19_723, [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
        for (month, length) in (1..).zip(lengths) {
            assert_eq!(month_and_day(days), (month, 1));
            days += length;
            assert_eq!(month_and_day(days - 1), (month, length));
        }
    }
}
