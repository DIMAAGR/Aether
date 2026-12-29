#[test]
fn next_profile_has_no_preview() {
    let marker = "dev.aether.never.echo.this";
    for verb in ["profile-next", "PROFILE-NEXT"] {
        let result = super::cli(&["explain", verb, "arm", marker, "--deep"]);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        let message = String::from_utf8(result.stderr).unwrap();
        assert!(message.contains("profile-next has no command preview"));
        assert!(!message.contains(marker));
    }
}
