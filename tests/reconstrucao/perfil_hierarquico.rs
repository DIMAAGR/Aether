#[test]
fn help_respects_build_features() {
    let result = super::cli(&["help"]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("aether"));
    assert_eq!(
        text.contains("aether profile-next arm"),
        cfg!(all(feature = "keystore", feature = "telemetry"))
    );
}
