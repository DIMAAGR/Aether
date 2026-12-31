//! AET-169 B4: the execution regime of a hosted session. The composition
//! chooses it once. Subsystems and authorities never see it.
use super::AdmittedApp;
#[cfg(test)]
use super::volume;
#[cfg(test)]
use std::io;

pub(super) use super::quickcore::{ComponentUse, Installed, SessionSettings, quickcore, uptime_millis};
#[cfg(test)]
use crate::core::foundation::time::clock_millis;
pub use crate::core::domain::regime::Regime;

const APPSEARCH_MAINTENANCE: &str =
    "android/com.android.server.appsearch.AppSearchMaintenanceService";

impl Regime {
    /// The session manifest: who answers by default, what was transferred,
    /// eliminated or is unavailable. Entries name rows of the AET-169 B2
    /// matrix, so performance results separate less work from missing work.
    pub(super) fn manifest(self) -> String {
        self.manifest_with_offers([])
    }

    pub(super) fn visual_manifest(self, app: AdmittedApp) -> String {
        self.describe(Some(app), [])
    }

    pub(super) fn manifest_with_offers<'a>(
        self,
        offers: impl IntoIterator<Item = &'a str>,
    ) -> String {
        self.describe(None, offers)
    }

    fn describe<'a>(
        self,
        visual: Option<AdmittedApp>,
        offers: impl IntoIterator<Item = &'a str>,
    ) -> String {
        use crate::shared::codecs::json::{write_array, write_quoted};
        use std::fmt::Write;
        const CORE: &[&str] = &[
            "com.android.server.am.ActivityManagerService",
            "com.android.server.wm.ActivityTaskManagerService",
            "com.android.server.wm.WindowManagerService",
            "com.android.server.display.DisplayManagerService",
            "com.android.server.pm.PackageManagerService",
            "com.android.server.pm.UserManagerService",
            "com.android.server.input.InputManagerService",
        ];
        const NETWORK_TIME: &str = "SystemServer.java:network_time_update_service";
        const CAMERA: &str = "com.android.server.camera.CameraServiceProxy";
        const CLASSIFIER: &str =
            "com.android.server.textclassifier.TextClassificationManagerService";
        let owner = if self.uses_system_server() {
            "system_server"
        } else {
            "quickcore"
        };
        let mut active = Vec::new();
        let mut unavailable = Vec::new();
        let mut eliminated = Vec::new();
        let mut reasons = Vec::new();
        let mut reference_absent = Vec::new();
        // These are product choices shared with the reference, not new
        // transfers. Runtime publication is measured separately by the broker.
        if let Some(app) = visual.filter(|_| self.uses_system_server()) {
            active.extend_from_slice(CORE);
            active.extend([
                "SystemServer.java:hardware_properties",
                "com.android.server.audio.AudioService",
                "com.android.server.NetworkStatsServiceInitializer",
                "com.android.server.scheduling.RebootReadinessManagerService",
                "com.android.server.appsearch.AppSearchModule",
                "com.android.server.location.altitude.AltitudeService",
                "com.android.server.timedetector.TimeDetectorService",
                "com.android.server.timezonedetector.TimeZoneDetectorService",
            ]);
            // The pinned Android 15 image also lacks this periodic job
            // component. The AppSearch service itself remains active.
            reference_absent.push(APPSEARCH_MAINTENANCE);
            eliminated.push(NETWORK_TIME);
            reasons.push((NETWORK_TIME, "macos_clock_discipline"));
            unavailable.push(CAMERA);
            reasons.push((CAMERA, "no_camera_provider"));
            if crate::android::properties::omit_text_classifier(app) {
                unavailable.push(CLASSIFIER);
                reasons.push((CLASSIFIER, "disabled_by_visual_profile"));
            } else {
                active.push(CLASSIFIER);
            }
        }
        let partial = if self == Self::QuickCore { CORE } else { &[] };
        let mut out = String::with_capacity(768);
        write!(
            out,
            r#"{{"regime":"{}","default_owner":"{owner}","transferred":[],"eliminated":"#,
            self.name()
        )
        .unwrap();
        write_array(&mut out, eliminated, write_quoted);
        out.push_str(r#","unavailable":"#);
        write_array(&mut out, unavailable, write_quoted);
        out.push_str(r#","partial":"#);
        write_array(&mut out, partial.iter().copied(), write_quoted);
        out.push_str(r#","facade_offers":"#);
        write_array(&mut out, offers, write_quoted);
        out.push_str(r#","planned_default_owner":"#);
        write_array(&mut out, active, write_quoted);
        out.push_str(r#","reference_absent_components":"#);
        write_array(&mut out, reference_absent, write_quoted);
        out.push_str(r#","reasons":{"#);
        for (index, (component, reason)) in reasons.into_iter().enumerate() {
            if index != 0 {
                out.push(',');
            }
            write_quoted(&mut out, component);
            out.push(':');
            write_quoted(&mut out, reason);
        }
        out.push_str(r#"},"matrix":"tasks/evidencias/169/matriz-b2.tsv"}"#);
        out.push('\n');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_refuse_a_system_identity_before_reading_the_profile() {
        let tables = volume::SettingsTables {
            global: Default::default(),
            system: Default::default(),
            secure: Default::default(),
            config: Default::default(),
        };
        let mut info = crate::android::activity::authority::captured_start()
            .bind
            .info;
        info.uid = 1000;
        assert_eq!(
            SessionSettings::prepare(tables, &info)
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn application_timestamp_truncates_to_guest_uptime_millis() {
        assert_eq!(clock_millis(12, 345_999_999).unwrap(), 12345);
        for (s, n) in [(0, -1), (-1, 0), (0, 1_000_000_000), (i64::MAX, 0)] {
            assert!(clock_millis(s, n).is_err());
        }
    }

    #[test]
    fn names_round_trip_and_quickcore_never_uses_the_managed_adapter() {
        for regime in [Regime::SystemServer, Regime::Hybrid, Regime::QuickCore] {
            assert_eq!(Regime::parse(regime.name()), Some(regime));
        }
        assert_eq!(Regime::parse("SystemServer"), None);
        assert_eq!(Regime::default(), Regime::SystemServer);
        assert!(Regime::SystemServer.uses_system_server());
        assert!(Regime::Hybrid.uses_system_server());
        assert!(!Regime::QuickCore.uses_system_server());
        assert!(
            Regime::Hybrid
                .visual_manifest(crate::android::visual_fixture::VisualFixture::Counter.app())
                .contains("network_time_update_service")
        );
        let manifest = Regime::QuickCore.manifest();
        assert!(!manifest.contains("system_server"));
        assert!(manifest.contains(r#""partial":["com.android.server.am.ActivityManagerService""#));
        assert!(manifest.contains(r#""transferred":[]"#));
        assert!(manifest.contains(r#""unavailable":[]"#));
    }

    #[test]
    fn managed_visual_owners_follow_product_and_match_b2() {
        use crate::android::visual_fixture::VisualFixture;
        let matrix = include_str!("../../../../tasks/evidencias/169/matriz-b2.tsv");
        let names: std::collections::BTreeSet<_> = matrix
            .lines()
            .filter_map(|line| line.split_once('\t').map(|(name, _)| name))
            .collect();
        for app in AdmittedApp::all() {
            let hybrid = Regime::Hybrid.visual_manifest(app);
            let reference = Regime::SystemServer.visual_manifest(app);
            assert_eq!(hybrid.replacen("hybrid", "systemserver", 1), reference);
            let mut seen = std::collections::BTreeSet::new();
            let entries = |key: &str| {
                hybrid
                    .split_once(&format!(r#""{key}":["#))
                    .unwrap()
                    .1
                    .split_once(']')
                    .unwrap()
                    .0
            };
            for key in ["planned_default_owner", "unavailable", "eliminated"] {
                for name in entries(key).split(',').map(|s| s.trim_matches('"')) {
                    assert!(names.contains(name) && seen.insert(name), "{name}");
                }
            }
            assert_eq!(seen.len(), 18);
            for component in [
                "com.android.server.audio.AudioService",
                "com.android.server.NetworkStatsServiceInitializer",
                "com.android.server.scheduling.RebootReadinessManagerService",
                "com.android.server.appsearch.AppSearchModule",
            ] {
                assert!(entries("planned_default_owner").contains(component));
                assert!(!Regime::QuickCore.visual_manifest(app).contains(component));
            }
            assert!(
                entries("planned_default_owner")
                    .contains("com.android.server.location.altitude.AltitudeService")
            );
            assert!(
                entries("planned_default_owner").contains("SystemServer.java:hardware_properties")
            );
            assert!(
                entries("planned_default_owner")
                    .contains("com.android.server.input.InputManagerService")
            );
            assert!(entries("planned_default_owner").contains("TimeDetectorService"));
            assert!(entries("eliminated").contains("network_time_update_service"));
            assert!(entries("unavailable").contains("CameraServiceProxy"));
            assert!(entries("transferred").is_empty());
            assert_eq!(
                entries("reference_absent_components"),
                format!("\"{APPSEARCH_MAINTENANCE}\"")
            );
            assert!(
                !Regime::QuickCore
                    .visual_manifest(app)
                    .contains(APPSEARCH_MAINTENANCE)
            );
            let omitted = entries("unavailable").contains("TextClassificationManagerService");
            if app.fixture() == Some(VisualFixture::Counter) {
                assert!(omitted);
            }
            if app.fixture().is_none() || app.fixture() == Some(VisualFixture::Input) {
                assert!(!omitted);
            }
        }
        assert!(
            !Regime::SystemServer
                .manifest()
                .contains("TextClassificationManagerService")
        );
        assert!(
            !Regime::SystemServer
                .manifest()
                .contains(APPSEARCH_MAINTENANCE)
        );
    }

    #[test]
    fn reference_manifest_names_its_owner() {
        let manifest = Regime::SystemServer.manifest();
        assert!(
            manifest
                .starts_with("{\"regime\":\"systemserver\",\"default_owner\":\"system_server\"")
        );
        assert!(manifest.contains("\"transferred\":[]"));
    }
}
