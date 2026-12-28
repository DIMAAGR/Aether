//! Validation of the destination pages of one incoming Binder parcel.

/// Revalidate the reservation *after* the broker wait. A page could have
/// been unmapped or replaced while SPACE was unlocked. For the rest of this
/// publication the predicate borrows the same guard, so a second lookup of
/// that exact page cannot add information. All other candidates, including
/// the next page of a multi-page parcel, still need a full backing check.
///
/// Keep this predicate local to receive_parcel. Never store it on a receiver
/// or carry the result across a lock release, a retry or another delivery.
pub(crate) fn publication_pages(
    reserved: Option<usize>,
    mapped: impl Fn(usize) -> bool,
) -> Option<impl Fn(usize) -> bool> {
    let base = reserved.filter(|&base| mapped(base))?;
    Some(move |address| address == base || mapped(address))
}

#[cfg(test)]
mod reconstrucao_binder {
    use super::publication_pages;
    use std::cell::Cell;

    #[test]
    fn validate_once_per_publication_and_recheck_after_revocation() {
        let checks = Cell::new(0);
        let admitted = Cell::new(true);
        let check = |address| {
            checks.set(checks.get() + 1);
            address == 0x4000 && admitted.get()
        };
        // The broker wait can outlive the original mapping.
        assert!(check(0x4000));
        {
            let publish = publication_pages(Some(0x4000), check).unwrap();
            assert!(publish(0x4000));
            assert_eq!(
                checks.get(),
                2,
                "reserve and publish each require a fresh check"
            );
            assert!(!publish(0x8000), "a neighbouring page has its own backing");
            assert_eq!(checks.get(), 3);
        }
        admitted.set(false);
        assert!(publication_pages(Some(0x4000), check).is_none());
        assert_eq!(checks.get(), 4);
        assert!(publication_pages(None, check).is_none());
        assert_eq!(checks.get(), 4, "missing slot must not touch a mapping");
    }
}
