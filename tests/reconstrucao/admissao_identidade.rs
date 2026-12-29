#[test]
fn compiled_identity_round_trip() {
    use aether::android::admission::AdmittedApp;
    use std::collections::HashSet;

    let mut seen = HashSet::new();
    for app in AdmittedApp::all() {
        assert!(seen.insert(app.digest()));
        let selected = AdmittedApp::from_digest(app.digest()).unwrap();
        assert_eq!(selected.package(), app.package());
        assert_eq!(selected.signer(), app.signer());
        assert_eq!(selected.launcher(), app.launcher());
        assert!(AdmittedApp::from_digest(&app.digest()[..63]).is_none());
    }
    assert!(!seen.is_empty());
    assert!(AdmittedApp::from_digest("").is_none());
}
