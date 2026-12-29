//! Android 15 ZygoteProcess wire format. No guest argument is a host command.

mod channel;
mod profile;

use std::{os::unix::net::UnixStream, thread::JoinHandle};

#[cfg(test)]
use profile::{
    HOME, INSTRUCTION_SET, MAX_BYTES, MAX_DISABLED_CHANGES, PROBE, SYSTEM_UI, command, probe,
    system_ui, without_disabled_changes,
};
#[cfg(test)]
use std::{
    io::{self, BufReader, Read, Write},
    net::Shutdown,
};

// One connection per authenticated system_server. Shutdown interrupts even
// an incomplete frame when its Binder endpoint is revoked.
pub(crate) struct Connection {
    cancel: UnixStream,
    worker: Option<JoinHandle<()>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_is_bounded_even_with_fragmented_and_coalesced_writes() {
        let mut bytes = BufReader::with_capacity(1, &b"1\n--query-abi-list\n2\na\nb\n"[..]);
        assert_eq!(command(&mut bytes).unwrap().unwrap(), ["--query-abi-list"]);
        assert_eq!(command(&mut bytes).unwrap().unwrap(), ["a", "b"]);
        assert!(command(&mut bytes).unwrap().is_none());
        for malformed in [
            "0\n",
            "-1\n",
            "16384\n",
            "2\na\n",
            "1\nx",
            "1\nx\0y\n",
            "1\nx\ry\n",
        ] {
            assert!(command(&mut malformed.as_bytes()).is_err());
        }
        assert!(command(&mut format!("1\n{}\n", "x".repeat(MAX_BYTES)).as_bytes()).is_err());
    }
    #[test]
    fn boot_notification_needs_an_ack_and_cannot_return_a_pid() {
        for status in [0i32, -1, 99] {
            let (control, mut peer) = UnixStream::pair().unwrap();
            let mut slot = None;
            let mut guest = Connection::open(&mut slot, &control).unwrap();
            for socket in [&guest, &peer] {
                socket
                    .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                    .unwrap();
            }
            guest.write_all(b"1\n--boot-completed\n").unwrap();
            let mut request = [1; 32];
            peer.read_exact(&mut request).unwrap();
            assert_eq!(request, [0; 32]);
            peer.write_all(&status.to_le_bytes()).unwrap();
            let mut response = [1; 4];
            if status == 0 {
                guest.read_exact(&mut response).unwrap();
                assert_eq!(response, [0; 4]);
            } else {
                assert_eq!(guest.read(&mut response).unwrap(), 0);
            }
        }
    }

    #[test]
    fn query_and_revoke_incomplete_request() {
        let mut slot = None;
        let (control, _peer) = UnixStream::pair().unwrap();
        let mut client = Connection::open(&mut slot, &control).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        assert!(Connection::open(&mut slot, &control).is_err());
        client
            .write_all(b"1\n--query-abi-list\n2\npartial")
            .unwrap();
        let mut reply = [0; 13];
        client.read_exact(&mut reply).unwrap();
        assert_eq!(&reply, b"\0\0\0\x09arm64-v8a");
        drop(slot);
        assert_eq!(client.read(&mut reply).unwrap(), 0);
    }
}

#[cfg(test)]
mod admission {
    use super::*;
    fn request() -> Vec<String> {
        SYSTEM_UI.iter().copied().chain([
            "--pkg-data-info-map=android,null,44,com.android.providers.settings,null,47,com.android.location.fused,null,60",
            "android.app.ActivityThread", "seq=6"
        ]).map(str::to_owned).collect()
    }
    #[test]
    fn exact_system_ui_identity_and_sequence_only() {
        assert_eq!(system_ui(&request()), Some([6, 44, 47, 60]));
        for (index, value) in [
            (1, "--setuid=0"),
            (2, "--setgid=2000"),
            (3, "--runtime-flags=0"),
            (7, "--nice-name=system_server"),
            (9, "--app-data-dir=/"),
            (12, "--pkg-data-info-map=android,null,1"),
            (13, "other.Main"),
            (14, "seq=0"),
            (14, "seq=-1"),
        ] {
            let mut args = request();
            args[index] = value.into();
            assert!(system_ui(&args).is_none());
        }
        let mut args = request();
        args.insert(3, "--invoke-with".into());
        assert!(system_ui(&args).is_none());
    }

    #[test]
    fn disabled_compat_changes_come_sorted_just_before_the_class() {
        let mut args = request();
        let class = args.len() - 2;
        args.insert(
            class,
            "--disabled-compat-changes=132649864,135634846".into(),
        );
        assert_eq!(
            without_disabled_changes(&args).and_then(|args| system_ui(&args)),
            Some([6, 44, 47, 60])
        );
        for list in [
            "",
            "2,1",
            "1,1",
            "01",
            "1,,2",
            "-1",
            "x",
            "18446744073709551616",
        ] {
            let mut bad = request();
            bad.insert(class, format!("--disabled-compat-changes={list}"));
            assert!(without_disabled_changes(&bad).is_none(), "{list:?}");
        }
        let too_many = (1..=MAX_DISABLED_CHANGES as u64 + 1)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut bad = request();
        bad.insert(class, format!("--disabled-compat-changes={too_many}"));
        assert!(without_disabled_changes(&bad).is_none());
        // Anywhere else it is refused.
        let mut early = request();
        early.insert(3, "--disabled-compat-changes=1".into());
        assert!(without_disabled_changes(&early).is_none());
        assert_eq!(without_disabled_changes(&request()), Some(request()));
    }

    #[test]
    fn probe_has_no_system_identity_or_alternate_entry_point() {
        let mut args: Vec<_> = PROBE.iter().map(|v| v.to_string()).collect();
        args.extend(
            [
                "--pkg-data-info-map=dev.aether.activityprobe,null,42",
                "--bind-mount-data-dirs",
                "android.app.ActivityThread",
                "seq=11",
            ]
            .map(String::from),
        );
        assert_eq!(probe(&args), Some([11, 42, 0, 0]));
        // The Activity Probe itself keeps the exact reference tuple.
        let later: Vec<_> = args
            .iter()
            .map(|v| v.replace("--target-sdk-version=35", "--target-sdk-version=36"))
            .collect();
        assert_eq!(probe(&later), None);
        for (i, app) in crate::android::admission::AdmittedApp::all().enumerate() {
            let visual: Vec<_> = args
                .iter()
                .map(|v| v.replace("dev.aether.activityprobe", app.package()))
                .collect();
            let visual: Vec<_> = visual
                .iter()
                .map(|v| {
                    v.replace(
                        "--target-sdk-version=35",
                        &format!("--target-sdk-version={}", app.target_sdk()),
                    )
                    .replace(
                        "targetSdkVersion=35:",
                        &format!("targetSdkVersion={}:", app.target_sdk()),
                    )
                })
                .collect();
            assert_eq!(probe(&visual), Some([11, 42, 0, i as u64 + 2]));
            // Only the row's own target SDK keeps the admitted app's tag.
            for target in ["35", "36", "1", "036", "x", "0"] {
                let accepted = target == app.target_sdk().to_string();
                let pinned = format!("--target-sdk-version={}", app.target_sdk());
                let later: Vec<_> = visual
                    .iter()
                    .map(|v| v.replace(&pinned, &format!("--target-sdk-version={target}")))
                    .collect();
                assert_eq!(probe(&later).is_some(), accepted, "{target}");
            }
            let mut native = visual.clone();
            native.insert(9, INSTRUCTION_SET.into());
            assert_eq!(probe(&native), Some([11, 42, 0, i as u64 + 2]));
            for other in ["--instruction-set=x86_64", "--instruction-set=arm"] {
                native[9] = other.into();
                assert!(probe(&native).is_none());
            }
            let mut moved = visual.clone();
            moved.insert(10, INSTRUCTION_SET.into());
            assert!(probe(&moved).is_none());
            for j in [7, 9, 10, 12] {
                let mut mixed = visual.clone();
                mixed[j].clone_from(&args[j]);
                assert!(probe(&mixed).is_none());
            }
        }
        let mut native = args.clone();
        native.insert(9, INSTRUCTION_SET.into());
        assert!(
            probe(&native).is_none(),
            "the SDK-less probes have no native code"
        );
        assert!(system_ui(&args).is_none());
        assert!(probe(&request()).is_none());
        for (index, replacement) in [
            (1, "--setuid=1000"),
            (6, "--setgroups=1000"),
            (8, SYSTEM_UI[8]),
            (9, SYSTEM_UI[9]),
            (12, "--pkg-data-info-map=dev.aether.activityprobe,null,0"),
            (13, "--invoke-with"),
            (14, "other.Main"),
            (15, "seq=0"),
        ] {
            let mut invalid = args.clone();
            invalid[index] = replacement.into();
            assert!(probe(&invalid).is_none());
        }
    }

    #[test]
    fn home_identity_is_distinct_from_the_probe_and_platform() {
        let mut args: Vec<_> = super::HOME.iter().map(|s| s.to_string()).collect();
        args.extend(
            [
                "--pkg-data-info-map=dev.aether.home,null,42",
                "--bind-mount-data-dirs",
                "android.app.ActivityThread",
                "seq=11",
            ]
            .map(String::from),
        );
        assert_eq!(probe(&args), Some([11, 42, 0, 1]));
        assert!(system_ui(&args).is_none());
        for index in [1, 2, 6, 7, 9, 10] {
            let mut invalid = args.clone();
            invalid[index] = super::PROBE[index].into();
            assert!(probe(&invalid).is_none());
        }
        args[12] = "--pkg-data-info-map=dev.aether.activityprobe,null,42".into();
        assert!(probe(&args).is_none());
    }

    #[test]
    fn truncated_pid_retires_the_activation_channel() {
        let (control, mut peer) = UnixStream::pair().unwrap();
        let mut slot = None;
        let mut guest = Connection::open(&mut slot, &control).unwrap();
        let args = request();
        writeln!(guest, "{}", args.len()).unwrap();
        for arg in args {
            writeln!(guest, "{arg}").unwrap();
        }
        peer.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let mut frame = [0; 32];
        peer.read_exact(&mut frame).unwrap();
        assert_eq!(
            frame.as_slice(),
            [6u64, 44, 47, 60].map(u64::to_le_bytes).concat()
        );
        peer.write_all(&[1, 2]).unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
        // The original control descriptor is still held by the authority.
        assert_eq!(peer.read(&mut frame).unwrap(), 0);
        drop(slot);
        assert_eq!(guest.read(&mut frame).unwrap(), 0);
    }

    #[test]
    fn denied_requests_never_reach_activation() {
        let (control, mut peer) = UnixStream::pair().unwrap();
        let mut slot = None;
        let mut guest = Connection::open(&mut slot, &control).unwrap();
        guest
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        guest.write_all(b"2\n--runtime-args\n--setuid=0\n").unwrap();
        let mut response = [0; 5];
        guest.read_exact(&mut response).unwrap();
        assert_eq!(response, [255, 255, 255, 255, 0]);
        peer.set_nonblocking(true).unwrap();
        assert_eq!(
            peer.read(&mut response).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }
}
