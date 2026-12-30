//! Packets of the lmkd socket, from `lmkd.h` and `statslog.cpp`. Every field is
//! a big-endian 32-bit integer, except in the statistics of a kill.
use crate::core::constants::units::KIB;
use super::registry::{MAX_ADJ, MIN_ADJ};
use crate::platforms::process_identity::Usage;

const TARGET: i32 = 0;
const PRIORITY: i32 = 1;
const REMOVE: i32 = 2;
const PURGE: i32 = 3;
const KILL_COUNT: i32 = 4;
const SUBSCRIBE: i32 = 5;
const KILLED: i32 = 6;
const UPDATE_PROPERTIES: i32 = 7;
const KILL_STATISTICS: i32 = 8;
const START_MONITORING: i32 = 9;
const BOOT_COMPLETED: i32 = 10;
const PRIORITIES: i32 = 11;

pub(super) const MAX_TARGETS: usize = 6;
/// Upstream reads this much of a packet and loses the rest.
pub(super) const MAX_REQUEST: usize = 4 * (MAX_TARGETS * 2 + 1);
const MAX_NAME: usize = 128;
const PROCESS_TYPES: i32 = 2;
const EVENTS: i32 = 2;

/// Events a client can subscribe to.
pub(super) const EVENT_KILL: u8 = 1;
pub(super) const EVENT_STATISTICS: u8 = 1 << 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Priority {
    pub(super) pid: i32,
    pub(super) uid: i32,
    pub(super) adj: i32,
    kind: i32,
}

impl Priority {
    /// Upstream checks each process of a packet on its own.
    pub(super) fn is_valid(&self) -> bool {
        (MIN_ADJ..=MAX_ADJ).contains(&self.adj) && (0..PROCESS_TYPES).contains(&self.kind)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Request {
    /// Pairs of free memory, in pages, and the priority to kill from.
    Targets(Vec<(i32, i32)>),
    Priorities(Vec<Priority>),
    Remove(i32),
    Purge,
    KillCount {
        min: i32,
        max: i32,
    },
    Subscribe(u8),
    UpdateProperties,
    StartMonitoring,
    BootCompleted,
}

impl Request {
    /// None for what upstream logs and ignores.
    pub(super) fn parse(packet: &[u8]) -> Option<Self> {
        // Service::command reads at most MAX_REQUEST. Ignore only the
        // incomplete final word, as the Android socket reader does.
        let mut storage = [0; MAX_REQUEST / 4];
        let chunks = packet.chunks_exact(4);
        let words = storage.get_mut(..chunks.len())?;
        for (slot, bytes) in words.iter_mut().zip(chunks) {
            *slot = i32::from_be_bytes(bytes.try_into().expect("word"));
        }
        let (command, arguments) = words.split_first()?;
        let priority = |fields: &[i32]| Priority {
            pid: fields[0],
            uid: fields[1],
            adj: fields[2],
            kind: fields.get(3).copied().unwrap_or(0),
        };
        Some(match (*command, arguments) {
            (TARGET, pairs) if pairs.len() % 2 == 0 && pairs.len() <= MAX_TARGETS * 2 => {
                Self::Targets(
                    pairs
                        .chunks_exact(2)
                        .map(|pair| (pair[0], pair[1]))
                        .collect(),
                )
            }
            (PRIORITY, fields @ ([_, _, _] | [_, _, _, _])) => {
                Self::Priorities(vec![priority(fields)])
            }
            (PRIORITIES, fields) if !fields.is_empty() && fields.len() % 4 == 0 => {
                Self::Priorities(fields.chunks_exact(4).map(priority).collect())
            }
            (REMOVE, [pid]) => Self::Remove(*pid),
            (PURGE, []) => Self::Purge,
            (KILL_COUNT, &[min, max]) => Self::KillCount { min, max },
            (SUBSCRIBE, [event]) if (0..EVENTS).contains(event) => Self::Subscribe(1 << event),
            (UPDATE_PROPERTIES, []) => Self::UpdateProperties,
            (START_MONITORING, []) => Self::StartMonitoring,
            (BOOT_COMPLETED, []) => Self::BootCompleted,
            _ => return None,
        })
    }
}

fn response(kind: i32, value: i32) -> [u8; 8] {
    let mut packet = [0; 8];
    packet[..4].copy_from_slice(&kind.to_be_bytes());
    packet[4..].copy_from_slice(&value.to_be_bytes());
    packet
}

pub(super) fn kill_count(count: i32) -> [u8; 8] {
    response(KILL_COUNT, count)
}

pub(super) fn properties_updated() -> [u8; 8] {
    response(UPDATE_PROPERTIES, 0)
}

#[derive(Clone, Copy)]
pub(super) enum BootStatus {
    Handled = 0,
    AlreadyHandled = 1,
    NotCompleted = -1,
}

pub(super) fn boot_completed(status: BootStatus) -> [u8; 8] {
    response(BOOT_COMPLETED, status as i32)
}

pub(super) fn killed(pid: i32, uid: i32) -> [u8; 12] {
    let mut packet = [0; 12];
    packet[..8].copy_from_slice(&response(KILLED, pid));
    packet[8..].copy_from_slice(&uid.to_be_bytes());
    packet
}

/// The LmkKillOccurred statistics of one kill.
pub(super) struct Statistics<'a> {
    pub(super) uid: i32,
    pub(super) adj: i32,
    pub(super) min_adj: i32,
    pub(super) usage: Usage,
    /// What the host has left, in bytes.
    pub(super) free: u64,
    pub(super) free_swap: u64,
    pub(super) name: &'a str,
}

impl Statistics<'_> {
    pub(super) fn encode(&self) -> Vec<u8> {
        // Upstream sends -1 for what it could not measure. Darwin does not
        // tell how much of a process is in swap or in the file cache.
        const UNKNOWN: i64 = -1;
        // Strategies without PSI give no reason and measure no thrashing.
        const NO_REASON: i32 = -1;
        let name = &self.name.as_bytes()[..self.name.len().min(MAX_NAME - 1)];
        // Command, six 64-bit counters, eight 32-bit fields, name length and NUL.
        let mut packet = Vec::with_capacity(4 + 6 * 8 + 8 * 4 + 2 + name.len() + 1);
        packet.extend_from_slice(&KILL_STATISTICS.to_be_bytes());
        for value in [
            self.usage.faults as i64,
            self.usage.pageins as i64,
            self.usage.resident as i64,
            UNKNOWN,
            UNKNOWN,
            self.usage.start_ns as i64,
        ] {
            packet.extend_from_slice(&value.to_be_bytes());
        }
        let kilobytes = |bytes: u64| i32::try_from(bytes / KIB).unwrap_or(i32::MAX);
        for value in [
            self.uid,
            self.adj,
            self.min_adj,
            kilobytes(self.free),
            kilobytes(self.free_swap),
            NO_REASON,
            0,
            0,
        ] {
            packet.extend_from_slice(&value.to_be_bytes());
        }
        packet.extend_from_slice(&(name.len() as u16).to_be_bytes());
        packet.extend_from_slice(name);
        packet.push(0);
        packet
    }
}

#[cfg(test)]
fn words(words: &[i32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_need_the_arguments_upstream_expects() {
        let parse = |fields: &[i32]| Request::parse(&words(fields));
        assert_eq!(
            parse(&[0, 100, 900, 50, 0]),
            Some(Request::Targets(vec![(100, 900), (50, 0)]))
        );
        assert_eq!(parse(&[0]), Some(Request::Targets(Vec::new())));
        assert_eq!(parse(&[0, 100]), None);
        assert_eq!(parse(&[0; 14]), None);

        let one = Priority {
            pid: 7,
            uid: 10_001,
            adj: 900,
            kind: 0,
        };
        for packet in [&[1, 7, 10_001, 900][..], &[1, 7, 10_001, 900, 0]] {
            assert_eq!(parse(packet), Some(Request::Priorities(vec![one])));
        }
        assert_eq!(parse(&[1, 7, 10_001]), None);
        assert_eq!(parse(&[1, 7, 10_001, 900, 0, 0]), None);

        let batch = [11, 7, 10_001, 900, 0, 8, 10_002, 0, 1];
        assert_eq!(
            parse(&batch),
            Some(Request::Priorities(vec![
                one,
                Priority {
                    pid: 8,
                    uid: 10_002,
                    adj: 0,
                    kind: 1
                }
            ]))
        );
        assert_eq!(parse(&batch[..8]), None);
        assert_eq!(parse(&[11]), None);

        assert_eq!(parse(&[2, 7]), Some(Request::Remove(7)));
        assert_eq!(parse(&[2]), None);
        assert_eq!(parse(&[3]), Some(Request::Purge));
        assert_eq!(parse(&[3, 0]), None);
        assert_eq!(
            parse(&[4, -1000, 1000]),
            Some(Request::KillCount {
                min: -1000,
                max: 1000
            })
        );
        assert_eq!(parse(&[4, 0]), None);
        assert_eq!(parse(&[5, 0]), Some(Request::Subscribe(EVENT_KILL)));
        assert_eq!(parse(&[5, 1]), Some(Request::Subscribe(EVENT_STATISTICS)));
        for event in [-1, 2, 31, 64] {
            assert_eq!(parse(&[5, event]), None);
        }
        assert_eq!(parse(&[7]), Some(Request::UpdateProperties));
        assert_eq!(parse(&[9]), Some(Request::StartMonitoring));
        assert_eq!(parse(&[10]), Some(Request::BootCompleted));
        for command in [6, 8, 12, -1, i32::MAX] {
            assert_eq!(parse(&[command]), None);
        }
        // Bytes past the last integer are not a field.
        assert_eq!(Request::parse(&[0, 0, 0, 3, 9]), Some(Request::Purge));
        assert_eq!(Request::parse(&[0, 0, 3]), None);
        assert_eq!(Request::parse(&[]), None);
    }

    #[test]
    fn a_priority_stays_within_the_android_range() {
        let priority = |adj, kind| Priority {
            pid: 1,
            uid: 1,
            adj,
            kind,
        };
        assert!(priority(-1000, 0).is_valid() && priority(1000, 1).is_valid());
        for (adj, kind) in [(-1001, 0), (1001, 0), (i32::MIN, 0), (0, -1), (0, 2)] {
            assert!(!priority(adj, kind).is_valid());
        }
    }

    #[test]
    fn replies_follow_the_upstream_layout() {
        assert_eq!(kill_count(3), [0, 0, 0, 4, 0, 0, 0, 3]);
        assert_eq!(properties_updated(), [0, 0, 0, 7, 0, 0, 0, 0]);
        assert_eq!(
            boot_completed(BootStatus::NotCompleted),
            [0, 0, 0, 10, 255, 255, 255, 255]
        );
        assert_eq!(killed(258, 10_001), [0, 0, 0, 6, 0, 0, 1, 2, 0, 0, 39, 17]);

        let statistics = Statistics {
            uid: 10_001,
            adj: 900,
            min_adj: 800,
            usage: Usage {
                footprint: 1,
                resident: 2,
                faults: 3,
                pageins: 4,
                start_ns: 5,
            },
            free: 6 << 10,
            free_swap: u64::MAX,
            name: "com.example",
        };
        let packet = statistics.encode();
        assert_eq!(packet.len(), 4 + 6 * 8 + 8 * 4 + 2 + 11 + 1);
        let long = |at: usize| i64::from_be_bytes(packet[at..at + 8].try_into().unwrap());
        let word = |at: usize| i32::from_be_bytes(packet[at..at + 4].try_into().unwrap());
        assert_eq!(word(0), 8);
        assert_eq!([4, 12, 20, 28, 36, 44].map(long), [3, 4, 2, -1, -1, 5]);
        assert_eq!(
            [52, 56, 60, 64, 68, 72, 76, 80].map(word),
            [10_001, 900, 800, 6, i32::MAX, -1, 0, 0]
        );
        assert_eq!(&packet[84..], b"\0\x0bcom.example\0");

        let long_name = "x".repeat(300);
        let packet = Statistics {
            name: &long_name,
            ..statistics
        }
        .encode();
        // LMKD_REPLY_MAX_SIZE, which the ActivityManager allocates.
        assert!(packet.len() <= 222);
        assert_eq!(packet[84..86], [0, 127]);
    }
}
