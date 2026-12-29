//! Android 15 ZygoteProcess wire format. No guest argument is a host command.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    thread::{self, JoinHandle},
};

const MAX_BYTES: usize = 32768; // ZygoteCommandBuffer
const ABI: &[u8] = b"arm64-v8a"; // The only ABI admitted by the ARM64 worker.
const INSTRUCTION_SET: &str = "--instruction-set=arm64";

fn command(input: &mut impl BufRead) -> io::Result<Option<Vec<String>>> {
    let mut input = input.take(MAX_BYTES as u64);
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let count = line
        .strip_suffix('\n')
        .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (1..MAX_BYTES / 2).contains(n))
        .ok_or(io::ErrorKind::InvalidData)?;
    let mut args = Vec::new();
    for _ in 0..count {
        let mut arg = String::new();
        input.read_line(&mut arg)?;
        if arg.pop() != Some('\n') || arg.contains(['\r', '\0']) || input.limit() == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        args.push(arg);
    }
    Ok(Some(args))
}

// Fixed launch profiles. No wrapper, custom class, child zygote,
// additional groups, debugging flags or host path can be requested.
//
// The runtime flags and seinfo are what r1 ProcessList asks with the
// platform compat config the image ships (AET-170): GWP-ASan at
// `GWP_ASAN_LEVEL_LOTTERY` for a system app and `GWP_ASAN_LEVEL_DEFAULT` for
// a user app, since the `GWP_ASAN` change is disabled, and the app's own
// target SDK in the seinfo, since `SELINUX_LATEST_CHANGES` is too. Without
// the config, every disabled change applied: `ALWAYS` and 10000.
const SYSTEM_UI: &[&str] = &[
    "--runtime-args",
    "--setuid=1000",
    "--setgid=1000",
    "--runtime-flags=18941952",
    "--mount-external-installer",
    "--target-sdk-version=35",
    "--setgroups=1000,9997,1079,1077",
    "--nice-name=android:ui",
    "--seinfo=platform:privapp:targetSdkVersion=35:partition=system:complete",
    "--app-data-dir=/data/system",
    "--package-name=android",
    "--is-top-app",
];

const PROBE: &[&str] = &[
    "--runtime-args",
    "--setuid=10009",
    "--setgid=10009",
    "--runtime-flags=23144448",
    "--mount-external-default",
    "--target-sdk-version=35",
    "--setgroups=50009,20009,9997",
    "--nice-name=dev.aether.activityprobe",
    "--seinfo=default:targetSdkVersion=35:complete",
    "--app-data-dir=/data/user/0/dev.aether.activityprobe",
    "--package-name=dev.aether.activityprobe",
    "--is-top-app",
];

const HOME: &[&str] = &[
    "--runtime-args",
    "--setuid=10010",
    "--setgid=10010",
    "--runtime-flags=23144448",
    "--mount-external-default",
    "--target-sdk-version=35",
    "--setgroups=50010,20010,9997",
    "--nice-name=dev.aether.home",
    "--seinfo=default:targetSdkVersion=35:complete",
    "--app-data-dir=/data/user/0/dev.aether.home",
    "--package-name=dev.aether.home",
    "--is-top-app",
];

fn probe(args: &[String]) -> Option<[u64; 4]> {
    let [head @ .., map, bind, class, seq] = args else {
        return None;
    };
    // Android 15 ProcessList passes --instruction-set only for an app with a
    // primary ABI, that is, with native code. It follows --seinfo. The only
    // ABI this worker announces is arm64-v8a, so arm64 is the only value.
    let native = head.len() == PROBE.len() + 1 && head[9] == INSTRUCTION_SET;
    if head.len() != PROBE.len() + usize::from(native) {
        return None;
    }
    let (front, rest) = head.split_at(9);
    // The full package tuple must match. Only the supervisor with the
    // corresponding pinned APK may consume the distinct visual launch tag.
    let visual = super::admission::AdmittedApp::all().find(|app| {
        front.iter()
            .chain(&rest[usize::from(native)..])
            .zip(PROBE)
            .all(|(given, expected)| {
                if let Some(prefix) = expected.strip_suffix("dev.aether.activityprobe") {
                    given.strip_prefix(prefix) == Some(app.package())
                } else if expected.starts_with("--target-sdk-version=") {
                    // ProcessList passes the manifest's targetSdkVersion, the
                    // one the reviewed row pins (35 for the SDK fixtures).
                    *given == format!("--target-sdk-version={}", app.target_sdk())
                } else if expected.starts_with("--seinfo=") {
                    // SELinuxMMAC writes the same target SDK into the seinfo.
                    *given
                        == format!(
                            "--seinfo=default:targetSdkVersion={}:complete",
                            app.target_sdk()
                        )
                } else {
                    given == expected
                }
            })
    });
    if (head != PROBE && head != HOME && visual.is_none())
        || native && visual.is_none()
        || bind != "--bind-mount-data-dirs"
        || class != "android.app.ActivityThread"
    {
        return None;
    }
    let seq = seq.strip_prefix("seq=")?;
    let sequence = seq.parse::<i64>().ok()?;
    let package = match visual {
        Some(app) => app.package(),
        None if head == HOME => "dev.aether.home",
        None => "dev.aether.activityprobe",
    };
    let field = map
        .strip_prefix("--pkg-data-info-map=")?
        .strip_prefix(package)?
        .strip_prefix(",null,")?;
    let inode = field.parse::<u64>().ok()?;
    // Parsing checked the remaining digits and range. The leading byte
    // excludes signs and zero padding without reformatting either field.
    if !matches!(seq.as_bytes().first(), Some(b'1'..=b'9'))
        || !matches!(field.as_bytes().first(), Some(b'1'..=b'9'))
    {
        return None;
    }
    // A zero second inode distinguishes both fixture tags from the three real system inodes.
    Some([
        sequence as u64,
        inode,
        0,
        visual.map_or(u64::from(head == HOME), |app| app.tag()),
    ])
}

/// Changes a platform compat config can disable: the image declares 272.
const MAX_DISABLED_CHANGES: usize = 512;

/// The start request without r1 `--disabled-compat-changes`, which
/// ZygoteProcess passes just before the class once the image's compat config
/// disables a change for the app (AET-170). Only its form is checked: change
/// ids in increasing order, as `CompatConfig.getDisabledChanges` sorts them.
/// The list grants nothing; the app installs it from `bindApplication`.
fn without_disabled_changes(args: &[String]) -> Option<Vec<String>> {
    const PREFIX: &str = "--disabled-compat-changes=";
    let Some(at) = args.len().checked_sub(3) else {
        return Some(args.to_vec());
    };
    let Some(list) = args[at].strip_prefix(PREFIX) else {
        return (!args.iter().any(|arg| arg.starts_with(PREFIX))).then(|| args.to_vec());
    };
    let mut last = 0u64;
    let mut count = 0;
    for id in list.split(',') {
        let value = id.parse::<u64>().ok()?;
        if value <= last || id != value.to_string() {
            return None;
        }
        last = value;
        count += 1;
    }
    if count > MAX_DISABLED_CHANGES || args[..at].iter().any(|arg| arg.starts_with(PREFIX)) {
        return None;
    }
    Some([&args[..at], &args[at + 1..]].concat())
}

fn system_ui(args: &[String]) -> Option<[u64; 4]> {
    let [head @ .., data, class, seq] = args else {
        return None;
    };
    if head != SYSTEM_UI || class != "android.app.ActivityThread" {
        return None;
    }
    let mut request = [0; 4];
    let sequence = seq.strip_prefix("seq=")?.parse::<i64>().ok()?;
    if sequence <= 0 || *seq != format!("seq={sequence}") {
        return None;
    }
    request[0] = sequence as u64;
    let mut fields = data.strip_prefix("--pkg-data-info-map=")?.split(',');
    for (slot, name) in request[1..].iter_mut().zip([
        "android",
        "com.android.providers.settings",
        "com.android.location.fused",
    ]) {
        if fields.next()? != name || fields.next()? != "null" {
            return None;
        }
        *slot = fields.next()?.parse().ok()?;
        if *slot == 0 {
            return None;
        }
    }
    fields.next().is_none().then_some(request)
}

fn exchange(control: &mut UnixStream, request: [u64; 4]) -> io::Result<i32> {
    let mut result = [0; 4];
    let mut frame = [0; 32];
    for (slot, word) in frame.chunks_exact_mut(8).zip(request) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
    if let Err(error) = control
        .write_all(&frame)
        .and_then(|()| control.read_exact(&mut result))
    {
        // A partial frame must never leak into the next connection.
        // Darwin can reject SHUT_RDWR after the peer sent EOF.
        let _ = control.shutdown(Shutdown::Write);
        let _ = control.shutdown(Shutdown::Read);
        return Err(error);
    }
    Ok(i32::from_le_bytes(result))
}

fn serve(mut socket: &UnixStream, mut control: UnixStream) -> io::Result<()> {
    let mut input = BufReader::new(crate::platforms::unix_stream::Interruptible(socket));
    while let Some(args) = command(&mut input)? {
        match args.as_slice() {
            [arg] if arg == "--boot-completed" => {
                // Android 15 ZygoteConnection.handleBootCompleted acknowledges
                // before notifying its resident VM. This session has no fork
                // parent VM. Retire the boot-only launch grant instead.
                if exchange(&mut control, [0; 4])? != 0 {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                socket.write_all(&0i32.to_be_bytes())?;
            }
            [arg] if arg == "--query-abi-list" => {
                socket.write_all(&(ABI.len() as u32).to_be_bytes())?;
                socket.write_all(ABI)?;
            }
            [arg]
                if arg.starts_with("--hidden-api-log-sampling-rate=")
                    || arg.starts_with("--hidden-api-statslog-sampling-rate=") =>
            {
                // No resident VM to configure. ZygoteProcess checks this status.
                socket.write_all(&(-1i32).to_be_bytes())?;
            }
            [first, ..] if first == "--runtime-args" => {
                let admitted = without_disabled_changes(&args);
                let pid = if let Some(request) = admitted
                    .as_deref()
                    .and_then(|args| system_ui(args).or_else(|| probe(args)))
                {
                    let pid = exchange(&mut control, request)?;
                    if pid <= 0 { -1 } else { pid }
                } else {
                    // Diagnostics only: the tuple an unadmitted start carried.
                    eprintln!("zygote: refused {}", args.join(" "));
                    -1
                };
                socket.write_all(&pid.to_be_bytes())?;
                socket.write_all(&[0])?; // no wrapper
            }
            _ => return Err(io::ErrorKind::Unsupported.into()),
        }
    }
    Ok(())
}

// One connection per authenticated system_server. Shutdown interrupts even
// an incomplete frame when its Binder endpoint is revoked.
pub(crate) struct Connection {
    cancel: UnixStream,
    worker: Option<JoinHandle<()>>,
}

impl Connection {
    pub(crate) fn open(slot: &mut Option<Self>, control: &UnixStream) -> io::Result<UnixStream> {
        if slot
            .as_ref()
            .and_then(|s| s.worker.as_ref())
            .is_some_and(|w| !w.is_finished())
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let (server, client) = UnixStream::pair()?;
        let cancel = server.try_clone()?;
        let control = control.try_clone()?;
        let timeout = Some(std::time::Duration::from_secs(5));
        control.set_read_timeout(timeout)?;
        control.set_write_timeout(timeout)?;
        let worker = thread::Builder::new()
            .name("zygote-protocol".into())
            .spawn(move || {
                if let Err(error) = serve(&server, control) {
                    eprintln!("zygote: {error}");
                }
                let _ = server.shutdown(Shutdown::Both);
            })?;
        *slot = Some(Self {
            cancel,
            worker: Some(worker),
        });
        Ok(client)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        let _ = self.cancel.shutdown(Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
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
