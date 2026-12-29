//! Android 15 r1 `ApplicationInfo` and `PackageInfo` as `writeToParcel`
//! lays them out (AET-169 G5). Reading and writing are exact inverses, so a
//! reply built by the package authority can be compared byte for byte with
//! the one the reference SystemServer gave for the same data.
//!
//! The test readers cover only selected shapes. In particular, the PackageInfo
//! reader refuses component arrays and signatures even though the writer
//! emits them. Provider lists have their own shared-application reader.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]

mod application;
mod permission;
mod primitives;
mod replies;
mod resolution;

pub(crate) use application::{
    ActivityInfo, ApplicationInfo, ComponentInfo, ServiceInfo, SharedLibraryInfo,
};
pub(crate) use permission::{
    ConfigurationInfo, FeatureGroupInfo, FeatureInfo, PackageInfo, PermissionInfo, SigningInfo,
};
pub(crate) use primitives::{ItemInfo, MetaData, MetaValue};
pub(crate) use replies::{application_reply, package_reply, service_reply};
#[cfg(test)]
pub(crate) use replies::{read_application_reply, read_package_reply, read_service_reply};
pub(super) use resolution::Matched;
pub(crate) use resolution::{PathPattern, PathPermission, ProviderInfo};

#[cfg(test)]
use {
    crate::subsystems::android::binder::wire::{Reader, Writer},
    primitives::In,
    std::io::ErrorKind,
};

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quickcore/r1-counter-captures.txt"
    ));

    fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.split(' ')
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
    }

    /// Reference replies of the package manager for one transaction code.
    fn replies(code: &str) -> Vec<Vec<u8>> {
        let mut wanted = Vec::new();
        let mut out = Vec::new();
        for line in CAPTURES.lines().filter(|l| !l.starts_with('#')) {
            let id = field(line, "id").unwrap();
            if field(line, "dir") == Some("request")
                && field(line, "interface") == Some("android.content.pm.IPackageManager")
                && field(line, "code") == Some(code)
            {
                wanted.push(id.to_owned());
            } else if field(line, "dir") == Some("reply") && wanted.iter().any(|w| w == id) {
                let hex = field(line, "hex").unwrap();
                out.push(
                    (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                        .collect(),
                );
            }
        }
        out
    }

    #[test]
    fn application_info_round_trips_the_reference_bytes() {
        let replies = replies("9");
        assert_eq!(replies.len(), 2);
        for reply in replies {
            let info = read_application_reply(&reply).unwrap().unwrap();
            assert_eq!(
                info.item.package_name.as_deref(),
                Some("dev.aether.probes.counter")
            );
            assert_eq!((info.uid, info.target_sdk_version), (10009, 35));
            assert_eq!(application_reply(Some(&info)), reply);
        }
    }

    #[test]
    fn package_info_round_trips_the_reference_bytes() {
        let replies = replies("3");
        assert_eq!(replies.len(), 1);
        let info = read_package_reply(&replies[0]).unwrap().unwrap();
        assert_eq!(info.version_name.as_deref(), Some("1.0"));
        assert!(info.application_info.is_some());
        assert_eq!(package_reply(Some(&info)), replies[0]);
    }

    #[test]
    fn two_answers_differ_only_in_the_creation_time() {
        let replies = replies("9");
        let [a, b] =
            [&replies[0], &replies[1]].map(|r| read_application_reply(r).unwrap().unwrap());
        assert_ne!(a.create_timestamp, b.create_timestamp);
        assert_eq!(
            ApplicationInfo {
                create_timestamp: 0,
                ..a
            },
            ApplicationInfo {
                create_timestamp: 0,
                ..b
            }
        );
    }

    #[test]
    fn null_results_and_unsupported_shapes() {
        assert_eq!(
            read_application_reply(&application_reply(None)).unwrap(),
            None
        );
        assert_eq!(read_package_reply(&package_reply(None)).unwrap(), None);
        let mut reply = replies("9").remove(0);
        // An exception status is not a value.
        reply[0] = 0xff;
        assert_eq!(
            read_application_reply(&reply).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
        let mut truncated = replies("3").remove(0);
        truncated.truncate(truncated.len() - 4);
        assert!(read_package_reply(&truncated).is_err());
        let mut longer = replies("9").remove(0);
        longer.extend_from_slice(&[0; 4]);
        assert_eq!(
            read_application_reply(&longer).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    #[test]
    fn permission_info_matches_android_15_wire_layout() {
        let info = PermissionInfo {
            item: ItemInfo {
                name: Some("android.permission.INTERNET".into()),
                package_name: Some("android".into()),
                ..Default::default()
            },
            protection_level: 0x0,
            flags: 0,
            group: Some("android.permission-group.UNDEFINED".into()),
            background: None,
            description_res: 0x0104_0002,
        };
        let mut w = Writer::default();
        info.write_to(&mut w);
        let mut r = In(&mut Reader::new(&w.bytes));
        let item = ItemInfo::read(&mut r).unwrap();
        assert_eq!(item.name.as_deref(), Some("android.permission.INTERNET"));
        assert_eq!(item.package_name.as_deref(), Some("android"));
        assert_eq!(r.int().unwrap(), 0); // protectionLevel
        assert_eq!(r.int().unwrap(), 0); // flags
        assert_eq!(r.s8().unwrap().as_deref(), Some("android.permission-group.UNDEFINED"));
        assert_eq!(r.s8().unwrap(), None); // backgroundPermission
        assert_eq!(r.int().unwrap(), 0x0104_0002); // descriptionRes
        assert_eq!(r.int().unwrap(), 0); // requestRes
        assert_eq!(r.int().unwrap(), 1); // TextUtils plain CharSequence
        assert_eq!(r.s8().unwrap(), None); // nonLocalizedDescription
        assert_eq!(r.int().unwrap(), -1); // knownCerts null StringSet
        assert!(r.0.is_empty());
    }
}
