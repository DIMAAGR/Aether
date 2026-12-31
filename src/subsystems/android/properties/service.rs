//! Session-owned property areas and the Android 15 init request profile.

use super::{
    Area, Publisher, VALUE_CAPACITY, find_property, info::PropertyInfo, persistent::Persistent,
};
use crate::android::binder::refusal::note;
use crate::core::constants::android::properties as property_keys;
use crate::platforms::unix_rights;
#[cfg(test)]
use std::net::Shutdown;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsFd,
        unix::{fs::OpenOptionsExt, net::UnixStream},
    },
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::core::constants::android::properties::{
    ERROR_CONTROL as CONTROL, ERROR_INVALID_CMD as INVALID_CMD, ERROR_INVALID_NAME as INVALID_NAME,
    ERROR_INVALID_VALUE as INVALID_VALUE, ERROR_PERMISSION_DENIED as DENIED,
    ERROR_READ_CMD as READ_CMD, ERROR_READ_DATA as READ_DATA, ERROR_READ_ONLY as READ_ONLY,
    ERROR_SET_FAILED as SET_FAILED, SETPROP2 as SET,
};
const TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) struct SessionAreas {
    info: PropertyInfo,
    contexts: Contexts,
    persistent: Option<Persistent>,
}

// Keep mappings separate from the immutable policy trie so that each
// authorized publication can borrow its context until a first insertion.
struct Contexts {
    root: PathBuf,
    areas: BTreeMap<String, Area>,
}

pub(super) fn read_info(input: impl Read) -> io::Result<PropertyInfo> {
    let mut bytes = Vec::new();
    input
        .take(super::PROPERTY_INFO_LIMIT)
        .read_to_end(&mut bytes)?;
    PropertyInfo::new(bytes)
}

impl SessionAreas {
    pub(crate) fn open(root: PathBuf) -> io::Result<Self> {
        let mut file = open(&root, "property_info", false)?;
        Ok(Self {
            info: read_info(&mut file)?,
            contexts: Contexts {
                root,
                areas: BTreeMap::new(),
            },
            persistent: None,
        })
    }

    // A product choice made before any guest runs. The platform manifest
    // disables SystemUserHomeActivity by default. AMS owns its enablement.
    pub(super) fn system_user_home(&mut self, publisher: &Publisher) -> io::Result<()> {
        self.boot_value(
            publisher,
            "ro.system_user_home_needed",
            "true",
            "u:object_r:default_prop:s0",
        )?;
        // The headless system UI has a logical display but no EGL provider.
        self.boot_value(
            publisher,
            "ro.config.avoid_gfx_accel",
            "true",
            "u:object_r:config_prop:s0",
        )
    }

    // This product has no Android A/B slots to migrate. Clock discipline
    // belongs to the host. Keep ART verification and Android time detection.
    pub(super) fn direct_product(&mut self, publisher: &Publisher) -> io::Result<()> {
        for key in ["config.disable_otadexopt", "config.disable_networktime"] {
            self.boot_value(publisher, key, "true", "u:object_r:config_prop:s0")?;
        }
        Ok(())
    }

    // Android 15 SystemServer checks this before constructing CameraServiceProxy.
    // No change to app permissions, device feature declarations or boot phases.
    pub(super) fn without_camera_provider(&mut self, publisher: &Publisher) -> io::Result<()> {
        self.boot_value(
            publisher,
            "config.disable_cameraservice",
            "true",
            "u:object_r:camera_config_prop:s0",
        )
    }

    // Android 15 SystemServer.startOtherServices checks this product
    // property before publishing textclassification or scheduling callbacks.
    pub(super) fn without_text_classifier(&mut self, publisher: &Publisher) -> io::Result<()> {
        self.boot_value(
            publisher,
            "config.disable_systemtextclassifier",
            "true",
            "u:object_r:config_prop:s0",
        )
    }

    // Only for the hosted product without a media.metrics collector.
    // The upstream client reads this nonpersistent switch before polling Binder.
    pub(super) fn disable_media_metrics(&mut self, publisher: &Publisher) -> io::Result<()> {
        self.boot_value(
            publisher,
            "media.metrics.enabled",
            "0",
            "u:object_r:default_prop:s0",
        )
    }

    fn boot_value(
        &mut self,
        publisher: &Publisher,
        key: &str,
        value: &str,
        expected: &str,
    ) -> io::Result<()> {
        let (target, kind) = self.info.resolve(key).ok_or(io::ErrorKind::InvalidData)?;
        if target != expected || !valid_type(kind, value) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if self.contexts.publish(publisher, target, key, value)? != 0 {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(())
    }

    pub(super) fn load_persistent(
        &mut self,
        publisher: &Publisher,
        directory: PathBuf,
    ) -> io::Result<()> {
        let mut persistent = Persistent::open(directory)?;
        for (name, value) in persistent.boot_records() {
            let context = self
                .info
                .resolve(name)
                .filter(|(_, kind)| {
                    legal_name(name)
                        && value.len() < VALUE_CAPACITY
                        && !value.as_bytes().contains(&0)
                        && valid_type(kind, value)
                })
                .ok_or(io::ErrorKind::InvalidData)?
                .0;
            if self.contexts.publish(publisher, context, name, value)? != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        let ready = "ro.persistent_properties.ready";
        let context = self
            .info
            .resolve(ready)
            .ok_or(io::ErrorKind::InvalidData)?
            .0;
        if self.contexts.publish(publisher, context, ready, "true")? != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        persistent.complete_boot();
        self.persistent = Some(persistent);
        Ok(())
    }

    pub(super) fn artd_control_context(&self) -> Option<&str> {
        self.info
            .resolve("ctl.interface_start$aidl/artd")
            .map(|(context, _)| context)
    }

    pub(super) fn set(
        &mut self,
        publisher: &Publisher,
        name: &[u8],
        value: &[u8],
        durable: bool,
        authorize: impl FnOnce(&str) -> io::Result<bool>,
    ) -> u32 {
        let Ok(name) = std::str::from_utf8(name) else {
            return INVALID_NAME;
        };
        if !legal_name(name) {
            return INVALID_NAME;
        }
        if name.starts_with("ctl.") {
            // These are commands to upstream init, not stored properties.
            return CONTROL;
        }
        let Some((context, kind)) = self.info.resolve(name) else {
            return DENIED;
        };
        if name == super::readiness::NAME || !matches!(authorize(context), Ok(true)) {
            return DENIED;
        }
        if name == "sys.powerctl" || name == "selinux.restorecon_recursive" {
            // No Android init action service is composed for these requests.
            return SET_FAILED;
        }
        let Ok(value) = std::str::from_utf8(value) else {
            return INVALID_VALUE;
        };
        if value.as_bytes().contains(&0)
            || (value.len() >= VALUE_CAPACITY && !name.starts_with("ro."))
            || !valid_type(kind, value)
        {
            return INVALID_VALUE;
        }
        match self.contexts.publish(publisher, context, name, value) {
            Ok(status) => {
                // init commits only socket-backed v2 writes after loading
                // userdata. A disk failure is reported separately from the
                // publication already visible to Android readers.
                if status == 0
                    && durable
                    && (name.starts_with(property_keys::PERSIST_PREFIX)
                        || name.starts_with(property_keys::NEXT_BOOT_PREFIX))
                    && let Some(store) = &mut self.persistent
                    && let Err(error) = store.set(name, value)
                {
                    note(format_args!(
                        "property service: could not store {name}: {error}"
                    ));
                }
                status
            }
            Err(error) => {
                note(format_args!("property service: {name}: {error}"));
                SET_FAILED
            }
        }
    }

    /// `sys.powerctl` is a command to init. The broker routes it here only
    /// for the caller it identified as the SystemServer, the writer in
    /// `ShutdownThread` → `PowerManagerService.lowLevelShutdown`. Publishing it
    /// tells the supervisor that the framework finished its own sequence. No
    /// host power action follows, and it never proves the drain by itself.
    pub(super) fn request_power(
        &mut self,
        publisher: &Publisher,
        value: &[u8],
        authorize: impl FnOnce(&str) -> io::Result<bool>,
    ) -> u32 {
        let Some((context, _)) = self.info.resolve(POWER_CONTROL) else {
            return DENIED;
        };
        if !matches!(authorize(context), Ok(true)) {
            return DENIED;
        }
        let Some(value) = std::str::from_utf8(value).ok().filter(|v| power_request(v)) else {
            return INVALID_VALUE;
        };
        match self
            .contexts
            .publish(publisher, context, POWER_CONTROL, value)
        {
            Ok(status) => status,
            Err(error) => {
                note(format_args!("property service: {POWER_CONTROL}: {error}"));
                SET_FAILED
            }
        }
    }
}

impl Contexts {
    fn publish(
        &mut self,
        publisher: &Publisher,
        context: &str,
        name: &str,
        value: &str,
    ) -> io::Result<u32> {
        let area = match self.areas.get(context) {
            Some(area) => area,
            None => {
                let file = open(&self.root, context, true)?;
                let mapped = publisher.map_context(&file)?;
                self.areas.entry(context.to_owned()).or_insert(mapped)
            }
        };
        let bytes = area.snapshot();
        if let Some(record) = find_property(&bytes, name) {
            if name.starts_with("ro.") {
                return Ok(READ_ONLY);
            }
            publisher.update(area, record, value)?;
        } else {
            area.add(&bytes, name, value)?;
            publisher.notify_global()?;
        }
        Ok(0)
    }
}

pub(super) fn open(root: &std::path::Path, name: &str, write: bool) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(write)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root.join(name))?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

fn legal_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._@:-".contains(&byte))
}

/// Name of init's power command, published only through `request_power`.
pub(crate) use crate::core::constants::android::properties::POWER_CONTROL;

/// The values `PowerManagerService.lowLevelShutdown` and `lowLevelReboot`
/// write: the command, then an optional reason after a comma.
fn power_request(value: &str) -> bool {
    let (command, reason) = value.split_once(',').unwrap_or((value, ""));
    matches!(command, "shutdown" | "reboot")
        && reason.len() <= 64
        && reason
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_,.:".contains(&byte))
}

fn valid_type(kind: &str, value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    let mut fields = kind.split(' ');
    match fields.next() {
        Some("string") => true,
        Some("bool") => matches!(value, "true" | "false" | "1" | "0"),
        Some("enum") => fields.any(|allowed| allowed == value),
        Some("size") => value
            .split_at_checked(value.len() - 1)
            .is_some_and(|(digits, unit)| {
                !digits.is_empty()
                    && digits.bytes().all(|b| b.is_ascii_digit())
                    && matches!(unit, "g" | "m" | "k")
            }),
        Some("int") => integer(value, false),
        Some("uint") => integer(value, true),
        Some("double") => double(value),
        _ => false,
    }
}

fn integer(value: &str, unsigned: bool) -> bool {
    integer_parts(value).is_some_and(|(negative, number)| {
        if unsigned {
            !negative
        } else {
            number <= i64::MAX as u64 + u64::from(negative)
        }
    })
}

pub(super) fn integer_parts(value: &str) -> Option<(bool, u64)> {
    let value = value.trim_start_matches(|ch: char| ch.is_ascii_whitespace());
    let negative = value.starts_with('-');
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    let hex = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"));
    let parsed = match hex {
        Some(hex) if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            u64::from_str_radix(hex, 16)
        }
        _ if digits.bytes().all(|byte| byte.is_ascii_digit()) => digits.parse(),
        _ => return None,
    };
    Some((negative, parsed.ok()?))
}

fn double(value: &str) -> bool {
    let Ok(input) = std::ffi::CString::new(value) else {
        return false;
    };
    let mut end = std::ptr::null_mut();
    unsafe extern "C" {
        fn strtod_l(
            input: *const libc::c_char,
            end: *mut *mut libc::c_char,
            locale: libc::locale_t,
        ) -> libc::c_double;
    }
    // SAFETY: the C locale is private to this call. The input is NUL terminated
    // and strtod_l only writes the supplied end pointer and thread-local errno.
    let (parsed, error) = unsafe {
        let locale = libc::newlocale(libc::LC_NUMERIC_MASK, c"C".as_ptr(), std::ptr::null_mut());
        if locale.is_null() {
            return false;
        }
        *libc::__error() = 0;
        let parsed = strtod_l(input.as_ptr(), &mut end, locale);
        let error = *libc::__error();
        libc::freelocale(locale);
        (parsed, error)
    };
    error == 0
        && end != input.as_ptr().cast_mut()
        && end == input.as_ptr().wrapping_add(value.len()).cast_mut()
        && !parsed.is_infinite()
}

fn read(socket: &mut UnixStream, mut bytes: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let received = match socket.set_read_timeout(Some(remaining)) {
            Ok(()) => socket.read(bytes),
            // Darwin may reject SO_RCVTIMEO after peer close even with a
            // complete status queued. Both callers exclusively own this
            // blocking data endpoint. Drain only immediately available bytes.
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
                socket.set_nonblocking(true)?;
                let result = socket.read(bytes);
                socket.set_nonblocking(false)?;
                if matches!(&result, Err(e) if e.kind() == io::ErrorKind::WouldBlock) {
                    return Err(error);
                }
                result
            }
            Err(error) => return Err(error),
        };
        match received {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => bytes = &mut bytes[count..],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn number(socket: &mut UnixStream, deadline: Instant) -> io::Result<u32> {
    let mut word = [0; 4];
    read(socket, &mut word, deadline)?;
    Ok(u32::from_le_bytes(word))
}

fn text<'a>(
    socket: &mut UnixStream,
    deadline: Instant,
    scratch: &'a mut [u8],
) -> io::Result<Cow<'a, [u8]>> {
    let length = number(socket, deadline)? as usize;
    if length > 0xffff {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if let Some(value) = scratch.get_mut(..length) {
        read(socket, value, deadline)?;
        return Ok(Cow::Borrowed(value));
    }
    let mut value = vec![0; length];
    read(socket, &mut value, deadline)?;
    Ok(Cow::Owned(value))
}

fn serve(
    socket: &mut UnixStream,
    mut set: impl FnMut(&[u8], &[u8], bool) -> u32,
) -> io::Result<()> {
    let deadline = Instant::now() + TIMEOUT;
    socket.set_write_timeout(Some(TIMEOUT))?;
    let status = match number(socket, deadline) {
        Ok(1) => {
            let mut name = [0; 32];
            let mut value = [0; VALUE_CAPACITY];
            read(socket, &mut name, deadline)?;
            read(socket, &mut value, deadline)?;
            name[31] = 0;
            value[VALUE_CAPACITY - 1] = 0;
            let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
            let value = value.split(|&byte| byte == 0).next().unwrap_or_default();
            set(name, value, false);
            return Ok(()); // The legacy command is acknowledged by closing the connection.
        }
        Ok(SET) => {
            // Short fields can borrow storage until set returns. Long names
            // and read-only values still use the same v2 length limit.
            let mut key = [0; 128];
            let mut data = [0; VALUE_CAPACITY];
            match text(socket, deadline, &mut key)
                .and_then(|name| text(socket, deadline, &mut data).map(|value| (name, value)))
            {
                Ok((name, value)) => set(&name, &value, true),
                Err(_) => READ_DATA,
            }
        }
        Ok(_) => INVALID_CMD,
        Err(_) => READ_CMD,
    };
    socket.write_all(&status.to_le_bytes())
}

/// A private control stream admitted by the compositor binds every grant to one
/// participant. Only the newly connected Bionic endpoint is passed to the guest.
pub(crate) fn serve_participant(
    mut control: UnixStream,
    mut set: impl FnMut(&[u8], &[u8], bool) -> u32,
) -> io::Result<()> {
    let mut request = [0];
    loop {
        match control.read_exact(&mut request) {
            Ok(()) if request == [1] => {}
            Ok(()) => return Err(io::ErrorKind::InvalidData.into()),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(error) => return Err(error),
        }
        let (mut owner, client) = UnixStream::pair()?;
        let client = File::from(std::os::fd::OwnedFd::from(client));
        unix_rights::send_marked_file(control.as_fd(), &client)?;
        // Keep the sent right until the reply has been written. An immediate
        // close after SCM_RIGHTS can race the receiver on Darwin (short EOF).
        // This is one bounded exchange per participant. A silent client with
        // no explicit shutdown is subject to the original read deadline.
        if let Err(error) = serve(&mut owner, &mut set) {
            // No key, value or caller data. A failed reply may follow a committed
            // write. Never replay it or tear down unrelated participants.
            let _ = writeln!(
                io::stderr(),
                "property service: connection failed kind={:?}",
                error.kind()
            );
        }
        drop(client);
    }
}

pub(crate) struct PropertyClient(UnixStream);

impl PropertyClient {
    pub(crate) fn new(channel: UnixStream) -> io::Result<Self> {
        channel.set_read_timeout(Some(TIMEOUT))?;
        channel.set_write_timeout(Some(TIMEOUT))?;
        channel.peer_addr()?;
        Ok(Self(channel))
    }

    pub(crate) fn connect(&mut self) -> io::Result<UnixStream> {
        let result = self.0.write_all(&[1]).and_then(|()| {
            unix_rights::receive_marked_descriptor(self.0.as_fd())
                .map(|file| UnixStream::from(std::os::fd::OwnedFd::from(file)))
        });
        if result.is_err() {
            // Only a failed grant desynchronizes the reusable channel.
            crate::platforms::unix_stream::retire(&self.0);
        }
        result
    }

    /// Set a property as Bionic does.
    pub(crate) fn set(&mut self, name: &str, value: &str) -> io::Result<()> {
        let mut socket = self.connect()?;
        socket.set_read_timeout(Some(TIMEOUT))?;
        socket.set_write_timeout(Some(TIMEOUT))?;
        // Command and two byte-count prefixes, with no NUL terminators.
        let mut request = Vec::with_capacity(size_of::<[u32; 3]>() + name.len() + value.len());
        request.extend_from_slice(&SET.to_le_bytes());
        for text in [name, value] {
            request.extend_from_slice(&(text.len() as u32).to_le_bytes());
            request.extend_from_slice(text.as_bytes());
        }
        socket.write_all(&request)?;
        match number(&mut socket, Instant::now() + TIMEOUT)? {
            0 => Ok(()),
            DENIED => Err(io::ErrorKind::PermissionDenied.into()),
            status => Err(io::Error::other(format!("property refused: {status:#x}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::unix_stream::Connected;

    #[test]
    fn property_replies_survive_immediate_close_and_deny_without_replay() -> io::Result<()> {
        let (owner, peer) = UnixStream::pair()?;
        let broker = std::thread::spawn(move || {
            serve_participant(owner, |key, value, durable| {
                assert!(durable);
                assert_eq!(key, b"test");
                if value == b"1" { 0 } else { DENIED }
            })
        });
        let mut client = PropertyClient::new(peer)?;
        for i in 0..4096 {
            let receiver = Connected::new(client.connect()?)?;
            let mut request = SET.to_le_bytes().to_vec();
            request.extend_from_slice(&4u32.to_le_bytes());
            request.extend_from_slice(b"test");
            request.extend_from_slice(&1u32.to_le_bytes());
            request.push(if i % 2 == 0 { b'1' } else { b'0' });
            assert_eq!(receiver.send(&request)?, request.len());
            let mut status = [0xff; 4];
            assert_eq!(
                receiver.receive_property_status(&mut status)?,
                4,
                "reply {i}"
            );
            assert_eq!(
                u32::from_le_bytes(status),
                if i % 2 == 0 { 0 } else { DENIED }
            );
        }
        drop(client);
        broker.join().unwrap()
    }

    #[test]
    fn partial_property_request_cannot_commit_or_consume_the_next_reply() -> io::Result<()> {
        let (owner, peer) = UnixStream::pair()?;
        let broker = std::thread::spawn(move || {
            serve_participant(owner, |key, value, durable| {
                assert_eq!((key, value, durable), (&b"test"[..], &b"1"[..], true));
                DENIED
            })
        });
        let mut client = PropertyClient::new(peer)?;
        let mut partial = client.connect()?;
        partial.write_all(&SET.to_le_bytes())?;
        partial.shutdown(Shutdown::Write)?;
        assert_eq!(number(&mut partial, Instant::now() + TIMEOUT)?, READ_DATA);
        assert_eq!(
            client.set("test", "1").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        drop(client);
        broker.join().unwrap()
    }

    #[test]
    fn truncated_property_reply_never_becomes_success() -> io::Result<()> {
        for bytes in 0..4 {
            let (mut sender, receiver) = UnixStream::pair()?;
            let receiver = Connected::new(receiver)?;
            sender.write_all(&[0; 4][..bytes])?;
            drop(sender);
            let mut status = [0xff; 4];
            assert_eq!(receiver.receive_property_status(&mut status)?, bytes);
            assert_ne!(status, [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn power_command_accepts_only_init_shutdown_and_reboot_values() {
        for value in [
            "shutdown,",
            "shutdown,aether-session",
            "reboot",
            "reboot,userrequested",
        ] {
            assert!(power_request(value), "{value}");
        }
        let long = format!("shutdown,{}", "r".repeat(65));
        for value in [
            "",
            "shutdown x",
            "reboot,a;b",
            "thermal-shutdown",
            "shutdown,\n",
            &long,
        ] {
            assert!(!power_request(value), "{value}");
        }
    }
}
