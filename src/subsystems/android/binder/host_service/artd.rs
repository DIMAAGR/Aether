//! Differential client for Android 15 r1 IArtd. No compilation request is made.
use super::*;
use crate::android::binder::FixturePrincipal;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use std::os::unix::net::UnixStream;

use crate::core::constants::android::binder::GET_SERVICE;
const GET_DEXOPT_STATUS: u32 = 3;
const GET_DEXOPT_NEEDED: u32 = 14;
const CREATE_CANCELLATION_SIGNAL: u32 = 16;
const CANCEL: u32 = 1;
const ARTD: &str = "com.android.server.art.IArtd";
const APK: &str = "/system/app/ExtShared/ExtShared.apk";

fn response(parcel: &Parcel) -> io::Result<Reader<'_>> {
    let mut reader = Reader::with_objects(&parcel.bytes, &parcel.offsets);
    let status = reader.i32()?;
    if status != 0 {
        return Err(io::Error::other(format!("Binder exception {status}")));
    }
    Ok(reader)
}

/// Demand the service only for this independent maintenance probe.
#[doc(hidden)]
pub fn observe_artd(channel: UnixStream) -> io::Result<()> {
    let client = HostClient::new(Domain::remote(channel, FixturePrincipal::SystemServer)?);
    let mut lookup = Writer::default();
    lookup.interface(SERVICE_MANAGER_DESCRIPTOR).string("artd");
    let request = Parcel::new(lookup.bytes, vec![]);
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut code = GET_SERVICE;
    let handle = loop {
        let reply = client.transact_parcel(HELD_SLOT, SERVICE_MANAGER, code, &request)?;
        let mut reader = response(&reply)?;
        if !reply.offsets.is_empty() {
            break reader.handle()?;
        }
        if reader.nullable_local_binder()?.is_some() || Instant::now() >= deadline {
            return Err(ErrorKind::NotConnected.into());
        }
        client.domain.free_buffer(HELD_SLOT)?;
        code = CHECK_SERVICE;
        std::thread::sleep(Duration::from_millis(25));
    };
    let mut status = Writer::default();
    status
        .interface(ARTD)
        .string(APK)
        .string("arm64")
        .string("PCL[]");
    let reply = client.transact_parcel(
        SLOT,
        handle,
        GET_DEXOPT_STATUS,
        &Parcel::new(status.bytes, vec![]),
    )?;
    let (filter, reason, location, kind) =
        response(&reply)?.parcelable(|p| Ok((p.string()?, p.string()?, p.string()?, p.i32()?)))?;
    client.domain.free_buffer(SLOT)?;
    println!("artd: filter={filter} reason={reason} location={location} kind={kind}");
    if filter != "verify" || kind != 1 {
        return Err(ErrorKind::InvalidData.into());
    }
    // Dexopter's normal trigger: better filter, boot image became usable or extraction.
    for filter in ["verify", "speed"] {
        let mut request = Writer::default();
        request
            .interface(ARTD)
            .string(APK)
            .string("arm64")
            .string("PCL[]")
            .string(filter)
            .i32(1 | 8 | 16);
        let reply = client.transact_parcel(
            SLOT,
            handle,
            GET_DEXOPT_NEEDED,
            &Parcel::new(request.bytes, vec![]),
        )?;
        let result =
            response(&reply)?.parcelable(|p| Ok([p.i32()?, p.i32()?, p.i32()?, p.i32()?]))?;
        client.domain.free_buffer(SLOT)?;
        println!(
            "{filter}: needed={} vdex={} location={} dex={}",
            result[0], result[1], result[2], result[3]
        );
        if result != [i32::from(filter == "speed"), 1, 1, 1] {
            return Err(ErrorKind::InvalidData.into());
        }
    }
    let mut request = Writer::default();
    request.interface(ARTD);
    let reply = client.transact_parcel(
        SLOT,
        handle,
        CREATE_CANCELLATION_SIGNAL,
        &Parcel::new(request.bytes, vec![]),
    )?;
    let signal = response(&reply)?.handle()?;
    let mut cancel = Writer::default();
    cancel.interface("com.android.server.art.IArtdCancellationSignal");
    client.domain.submit_parcel(
        client.tid,
        false,
        signal,
        CANCEL,
        ONE_WAY,
        &Parcel::new(cancel.bytes, vec![]),
    )?;
    client.domain.free_buffer(SLOT)?;
    client.domain.free_buffer(HELD_SLOT)?;
    println!("artd: cancellation sent");
    Ok(())
}
