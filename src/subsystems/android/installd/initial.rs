//! Private, single-use Core -> installd operation, before any app runs.
//! The supervisor supplies both endpoints and the leased directory. No
//! caller-chosen path, principal, service lookup, or peer-provided policy.

use crate::core::constants::android::storage as storage_paths;
use crate::core::constants::units::KIB;

use super::*;
use std::{collections::BTreeSet, io::ErrorKind::InvalidData, net::Shutdown, time::Duration};

const LIMIT: u64 = 64 * KIB;
const MAGIC: &[u8; 4] = b"ICD1";

// Darwin can refuse setsockopt after both writers have shut down,
// even with a complete reply queued. Set deadlines before the first send.
fn configure(stream: &UnixStream) -> io::Result<()> {
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)
}

fn receive(mut stream: &UnixStream) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    (&mut stream).take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(InvalidData.into());
    }
    Ok(bytes)
}

fn send(mut stream: &UnixStream, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() as u64 > LIMIT {
        return Err(InvalidData.into());
    }
    stream.write_all(bytes)?;
    stream.shutdown(Shutdown::Write)
}

fn header(volume: (u64, u64), count: usize) -> io::Result<Writer> {
    if count == 0 {
        return Err(InvalidData.into());
    }
    let mut out = Writer::default();
    out.bytes.extend_from_slice(MAGIC);
    out.i64(volume.0 as i64)
        .i64(volume.1 as i64)
        .i32(count.try_into().map_err(|_| InvalidData)?);
    Ok(out)
}

fn encode(volume: (u64, u64), requests: &[DataRequest]) -> io::Result<Vec<u8>> {
    let mut out = header(volume, requests.len())?;
    for DataRequest(a) in requests {
        out.parcelable(|p| {
            p.i32(-1)
                .string(&a.package)
                .i32(a.user)
                .i32(a.flags)
                .i32(a.app)
                .i32(a.previous_app)
                .string(&a.seinfo)
                .i32(a.target_sdk);
        });
    }
    Ok(out.bytes)
}

fn decode(bytes: &[u8], volume: (u64, u64)) -> io::Result<Vec<CreateArgs>> {
    let mut input = Reader::new(bytes);
    if input.take(MAGIC.len())? != MAGIC || (input.i64()? as u64, input.i64()? as u64) != volume {
        return Err(InvalidData.into());
    }
    let mut names = BTreeSet::new();
    let args = input.list(|r| {
        r.parcelable(|p| {
            let a = create_args(p)?;
            // Check the exact profile emitted by DataRequest::new without
            // constructing a second owned package name and seinfo.
            if !p.is_empty()
                || !app_data::valid_package(&a.package)
                || a.package.contains('-')
                || !names.insert(a.package.clone())
                || !a.seinfo.ends_with(":complete")
                || !DataRequest::valid_identity(a.app as u32, a.target_sdk)
                || a.uuid.is_some()
                || a.user != 0
                || a.flags != DataRequest::STORAGE
                || a.previous_app != 0
            {
                return Err(InvalidData.into());
            }
            Ok(a)
        })
    })?;
    if !input.is_empty() || args.is_empty() {
        return Err(InvalidData.into());
    }
    Ok(args)
}

fn response(
    bytes: &[u8],
    volume: (u64, u64),
    requests: &[DataRequest],
) -> io::Result<Vec<[u64; 2]>> {
    let prefix = header(volume, requests.len())?;
    let mut input = Reader::new(
        bytes
            .strip_prefix(prefix.bytes.as_slice())
            .ok_or(InvalidData)?,
    );
    let mut seen = BTreeSet::new();
    let mut pairs = Vec::new();
    for DataRequest(a) in requests {
        if input.string()? != a.package || input.i32()? != a.app {
            return Err(InvalidData.into());
        }
        let pair = [input.i64()?, input.i64()?];
        for inode in pair {
            if inode <= 0 || !seen.insert(inode) {
                return Err(InvalidData.into());
            }
        }
        pairs.push(pair.map(|n| n as u64));
    }
    if !input.is_empty() {
        return Err(InvalidData.into());
    }
    Ok(pairs)
}

pub(crate) fn request_data(
    stream: UnixStream,
    volume: (u64, u64),
    requests: &[DataRequest],
) -> io::Result<Vec<[u64; 2]>> {
    configure(&stream)?;
    send(&stream, &encode(volume, requests)?)?;
    response(&receive(&stream)?, volume, requests)
}

fn create_all(data: &AppData<'_>, volume: (u64, u64), bytes: &[u8]) -> io::Result<Vec<u8>> {
    let requests = decode(bytes, volume)
        .map_err(|e| io::Error::new(e.kind(), format!("initial data request: {e}")))?;
    for path in [
        "data",
        storage_paths::USER_DE,
        storage_paths::CURRENT_PROFILES,
        storage_paths::REFERENCE_PROFILES,
        storage_paths::CE_SDK_SANDBOX,
        storage_paths::DE_SDK_SANDBOX,
    ] {
        if !data
            .data
            .walk(path)?
            .entries()
            .map_err(|e| io::Error::new(e.kind(), format!("{path}: {e}")))?
            .is_empty()
        {
            return Err(io::ErrorKind::DirectoryNotEmpty.into());
        }
    }
    let mut out = header(volume, requests.len())?;
    for args in requests {
        let result = data.create_app_data(&args);
        if let Err(failure) = result.status {
            return Err(io::Error::other(format!(
                "{}: {} ({})",
                args.package, failure.message, failure.code
            )));
        }
        out.string(&args.package)
            .i32(args.app)
            .i64(result.ce_inode)
            .i64(result.de_inode);
    }
    Ok(out.bytes)
}

/// Internal child entry. The initial thread alone may exercise the
/// installd domain. Opening existing data continues to use the OPN1 path.
#[doc(hidden)]
pub fn serve_initial_data(policy: UnixStream, storage: File, stream: UnixStream) -> io::Result<()> {
    if !crate::platforms::process::is_initial_thread() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    configure(&stream)?;
    let meta = storage.metadata()?;
    let volume = (meta.dev(), meta.ino());
    let domain = Domain::new(policy, FixturePrincipal::Installd)?;
    let text = std::fs::read_to_string(session_contexts())?;
    verify_contexts(text.as_bytes())?;
    let root = layout::reopen(storage)?;
    if !layout::reopened_ce(&root)? {
        return Err(InvalidData.into());
    }
    let data = AppData {
        data: root,
        contexts: SeappContexts::parse(&text)?,
        authorize: Box::new(|label, class, bits| domain.require_initial_access(label, class, bits)),
    };
    let result = create_all(&data, volume, &receive(&stream)?)?;
    send(&stream, &result)
}

#[cfg(test)]
mod tests {
    use super::super::{storage::tests::Sandbox, tests::app_data};
    use super::*;
    #[test]
    fn private_install_requires_one_complete_ordered_batch() -> io::Result<()> {
        let sandbox = Sandbox::new();
        let data = app_data(&sandbox);
        let volume = (3, 5);
        let mut requests = [
            DataRequest::new("dev.one", 10000, 35, "default:targetSdkVersion=35")?,
            DataRequest::new("dev.two", 10001, 35, "default:targetSdkVersion=35")?,
        ];
        let bytes = encode(volume, &requests)?;
        for end in 0..bytes.len() {
            assert!(decode(&bytes[..end], volume).is_err());
        }
        assert!(decode(&bytes, (3, 6)).is_err());
        let (client, server) = UnixStream::pair()?;
        configure(&client)?;
        configure(&server)?;
        send(&client, &bytes)
            .map_err(|e| io::Error::new(e.kind(), format!("send(&client, &bytes): {e}")))?;
        let reply = create_all(
            &data,
            volume,
            &receive(&server)
                .map_err(|e| io::Error::new(e.kind(), format!("receive(&server): {e}")))?,
        )?;
        send(&server, &reply)
            .map_err(|e| io::Error::new(e.kind(), format!("send(&server, &reply): {e}")))?;
        let result = receive(&client)
            .map_err(|e| io::Error::new(e.kind(), format!("receive(&client): {e}")))?;
        assert_eq!(response(&result, volume, &requests)?.len(), 2);
        for end in 0..result.len() {
            assert!(response(&result[..end], volume, &requests).is_err());
        }
        assert!(response(&result, (3, 6), &requests).is_err());
        requests.swap(0, 1);
        assert!(response(&result, volume, &requests).is_err());
        assert_eq!(
            create_all(&data, volume, &bytes).unwrap_err().kind(),
            io::ErrorKind::DirectoryNotEmpty
        );
        let sandbox = Sandbox::new();
        let mut denied = app_data(&sandbox);
        denied.authorize = Box::new(|_, _, _| Err(io::ErrorKind::PermissionDenied.into()));
        assert!(create_all(&denied, volume, &bytes).is_err());
        assert!(denied.data.walk("data")?.entries()?.is_empty());
        Ok(())
    }
}
