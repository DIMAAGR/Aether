#[test]
fn reject_bad_extent_before_opening_display() {
    use aether::android::display::DisplayConfiguration;

    let new = DisplayConfiguration::new;
    assert!(new(1, 1, 1).is_ok());
    assert!(new(16_384, 16_384, 1_280).is_ok());
    for (w, h, d) in [
        (0, 1, 1),
        (1, 0, 1),
        (1, 1, 0),
        (16_385, 1, 1),
        (1, u32::MAX, 1),
        (1, 1, 1_281),
    ] {
        assert_eq!(
            new(w, h, d).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput
        );
    }
}
