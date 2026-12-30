//! Process start identity shared by activity dispatch and lifecycle events.

/// The runtime carries an unsigned sequence. Android's startSeq is a positive long.
pub(crate) fn start_sequence(sequence: u64) -> Option<i64> {
    i64::try_from(sequence).ok().filter(|&value| value > 0)
}

#[cfg(test)]
mod reconstrucao {
    #[test]
    fn start_sequence_is_a_positive_signed_long() {
        let max = i64::MAX as u64;
        assert_eq!(super::start_sequence(0), None);
        assert_eq!(super::start_sequence(1), Some(1));
        assert_eq!(super::start_sequence(max), Some(i64::MAX));
        assert_eq!(super::start_sequence(max + 1), None);
        assert_eq!(super::start_sequence(u64::MAX), None);
    }
}
