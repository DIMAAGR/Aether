//! Shell client that opens an app through the exact Android 15 profile.
//! No package installation, user selection, component parsing or file access.
use super::*;
use crate::android::binder::FixturePrincipal;
use crate::core::constants::android::identity::SHELL_PACKAGE;
use crate::core::constants::android::intent as intent_keys;
use std::io::Write as _;
use std::{io::Read, os::unix::net::UnixStream};
#[cfg(feature = "counter-audit")]
mod fault;
mod info;
use crate::core::constants::android::binder::INTERFACE as DESCRIPTOR;
use crate::core::constants::android::interfaces::ACTIVITY_MANAGER as AM;
use crate::core::constants::android::interfaces::PACKAGE_MANAGER as PM;
const DENIED: ErrorKind = ErrorKind::PermissionDenied;
const BAD: ErrorKind = ErrorKind::InvalidData;

fn endpoint<'a>(client: &'a HostService, name: &str, expected: &str) -> io::Result<HeldHandle<'a>> {
    // The two registrations have already been queued by SystemServer.
    // This profile accepts only the immediate result of waitForService's
    // initial getService. A missing proxy aborts the launch.
    use crate::core::constants::android::binder::GET_SERVICE;
    let handle = client.lookup_with(name, GET_SERVICE)?;
    let bytes = call(client, &handle, DESCRIPTOR, Writer::default())?;
    descriptor(&bytes, expected)?;
    Ok(handle)
}

fn descriptor(bytes: &[u8], expected: &str) -> io::Result<()> {
    let mut reader = Reader::new(bytes);
    if reader.string()? != expected || !reader.is_empty() {
        return Err(DENIED.into());
    }
    Ok(())
}

fn call(
    client: &HostService,
    handle: &HeldHandle<'_>,
    code: u32,
    request: Writer,
) -> io::Result<Vec<u8>> {
    let mut reply = client.0.transact_parcel(
        SLOT,
        handle.handle(),
        code,
        &Parcel::new(request.bytes, vec![]),
    )?;
    client.domain().free_buffer(SLOT)?;
    if !reply.offsets.is_empty()
        || reply.file.is_some()
        || reply.region.is_some()
        || reply.tube.is_some()
    {
        return Err(BAD.into());
    }
    let _ = writeln!(
        io::stderr(),
        "shell reply handle={} code={code}",
        handle.handle()
    );
    Ok(std::mem::take(&mut reply.bytes))
}
fn scalar(bytes: &[u8], expected: i32) -> io::Result<()> {
    let mut reply = Reader::new(bytes);
    if reply.i32()? != 0 || reply.i32()? != expected || !reply.is_empty() {
        return Err(DENIED.into());
    }
    Ok(())
}

fn string8(w: &mut Writer, s: &str) {
    w.string8(Some(s));
}

// Catalog package and class names are bounded ASCII. Their byte length is
// also their UTF-16 unit count. Reserve the length word and padded terminator
// without encoding them twice. Writer still determines the actual wire bytes.
fn name_bytes(name: &str) -> usize {
    4 + (2 * (name.len() + 1)).next_multiple_of(4)
}

// Fixed sizes include the interface token (88 bytes for PM, 76 for AM).
// These are allocation hints for this profile, never trusted read lengths.
fn request(size: usize) -> Writer {
    Writer {
        bytes: Vec::with_capacity(size),
    }
}

fn start_request(pkg: &str, class: &str) -> Writer {
    // AM token, two null binders, shell identity, Intent and trailing options.
    let mut w = request(332 + name_bytes(pkg) + name_bytes(class));
    w.interface(AM);
    w.null_binder();
    w.string(SHELL_PACKAGE).i32(-1).i32(1); // feature null, Intent present
    string8(&mut w, intent_keys::ACTION_MAIN);
    w.i32(0)
        .i32(-1)
        .i32(-1) // null URI, type, identifier
        .i32(0x1008_0000)
        .i32(0)
        .i32(-1)
        .string(pkg)
        .string(class)
        .i32(0)
        .i32(1);
    string8(&mut w, intent_keys::CATEGORY_LAUNCHER);
    w.i32(0).i32(0).i32(-2).i32(-1).i32(0); // selector, clip, user, bundle, original
    w.i32(-1); // resolvedType
    w.null_binder();
    w.i32(-1).i32(0).i32(0).i32(0).i32(0).i32(0);
    w
}
fn signal(input: &mut impl Read, expected: u8) -> io::Result<()> {
    let mut byte = [0];
    input.read_exact(&mut byte)?;
    if byte != [expected] {
        return Err(DENIED.into());
    }
    Ok(())
}
fn launch(
    pkg: &str,
    version: i64,
    class: &str,
    cert: &[u8; 32],
    input: &mut impl Read,
    mut transaction: impl FnMut(u32, Writer) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    let package = name_bytes(pkg);
    let component_size = package + name_bytes(class);
    // Keep both permission checks across the wait. Only sizing is reusable:
    // the package may disappear or its signer change while the user unlocks.
    let signature = || {
        let mut w = request(88 + 40 + package);
        w.interface(PM).string(pkg).i32(32);
        w.bytes.extend_from_slice(cert);
        w.i32(1); // CERT_INPUT_SHA256
        w
    };
    let resolve = |flags| {
        let mut w = request(88 + 16 + component_size);
        w.interface(PM)
            .i32(1)
            .string(pkg)
            .string(class)
            .i64(flags)
            .i32(0);
        w
    };
    scalar(&transaction(169, signature())?, 1)?;
    info::check(&transaction(11, resolve(0xc0000))?, pkg, version, class)?;
    println!("direct: signed component waiting for user");
    let start = Instant::now();
    signal(input, 1)?;
    let mut running = request(76 + 8);
    running.interface(AM).i32(0).i32(4);
    scalar(&transaction(114, running)?, 1)?;
    println!(
        "user 0 unlocked=true queries=1 waitNs={}",
        start.elapsed().as_nanos()
    );
    info::check(&transaction(11, resolve(0))?, pkg, version, class)?;
    scalar(&transaction(169, signature())?, 1)?;
    let component = crate::android::admission::short_component(pkg, class);
    println!("PackageManager resolved {component} uid=10009");
    signal(input, 3)?;
    scalar(&transaction(140, start_request(pkg, class))?, 0)?;
    println!("ActivityManager accepted {component}");
    Ok(())
}
pub(crate) fn run(
    channel: UnixStream,
    pkg: &str,
    version: i64,
    class: &str,
    cert: &[u8; 32],
) -> io::Result<()> {
    let client = HostService(HostClient::new(Domain::remote(
        channel,
        FixturePrincipal::Shell,
    )?));
    let pm = endpoint(&client, "package", PM)?;
    let am = endpoint(&client, "activity", AM)?;
    if am.handle() == pm.handle() {
        return Err(DENIED.into());
    }
    println!("direct: acquired package and activity");
    #[cfg(feature = "counter-audit")]
    let mut fault = fault::Fault::from_env()?;
    launch(
        pkg,
        version,
        class,
        cert,
        &mut std::io::stdin().lock(),
        |code, w| {
            #[cfg(feature = "counter-audit")]
            let w = fault.apply(code, w)?;
            let proxy = match code {
                11 | 169 => &pm,
                114 | 140 => &am,
                _ => return Err(DENIED.into()),
            };
            call(&client, proxy, code, w)
        },
    )
}

#[cfg(test)]
mod tests;
