//! Consultas ao avaliador da política Android em um canal entregue pelo supervisor.

#[cfg(all(test, feature = "keystore"))]
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

mod access;
mod principal;

pub(super) use access::Policy;
#[cfg(feature = "keystore")]
pub(crate) use access::visual_property_policy;
pub use principal::{FixturePrincipal, PeerIdentity};

#[cfg(all(test, feature = "keystore"))]
mod visual_tests {
    use super::*;
    #[test]
    fn visual_policy_requires_exact_responses() {
        for (install, fault) in [
            (true, None),
            (false, None),
            (true, Some((0, 1))),
            (false, Some((1, 0))),
            (false, Some((20, 2))),
        ] {
            let (client, mut service) = UnixStream::pair().unwrap();
            let peer = std::thread::spawn(move || {
                let mut seen = Vec::new();
                let mut size = [0; 2];
                while service.read_exact(&mut size).is_ok() {
                    let mut data = vec![0; u16::from_le_bytes(size) as usize];
                    service.read_exact(&mut data).unwrap();
                    let index = seen.len();
                    seen.push(String::from_utf8(data).unwrap());
                    let decision = fault
                        .filter(|(i, _)| *i == index)
                        .map_or(u8::from(index != 0), |(_, v)| v);
                    service.write_all(&[decision]).unwrap();
                }
                seen
            });
            let result = visual_property_policy(client, install);
            assert_eq!(result.is_ok(), fault.is_none());
            drop(result);
            let seen = peer.join().unwrap();
            let primary = if install {
                "default_prop"
            } else {
                "init_service_status_private_prop"
            };
            let mut expected = vec![format!(
                "u:r:system_server:s0 u:object_r:{primary}:s0 file write"
            )];
            for perm in ["read", "open", "getattr", "map"] {
                expected.push(format!(
                    "u:r:system_server:s0 u:object_r:{primary}:s0 file {perm}"
                ));
                if !install {
                    for (source, label) in [
                        ("system_server", "default_prop"),
                        ("system_server", "camera_config_prop"),
                        ("system_server", "config_prop"),
                        ("system_app", "config_prop"),
                    ] {
                        expected.push(format!("u:r:{source}:s0 u:object_r:{label}:s0 file {perm}"));
                    }
                }
            }
            if let Some((i, _)) = fault {
                expected.truncate(i + 1);
            }
            assert_eq!(seen, expected);
        }
    }
}
