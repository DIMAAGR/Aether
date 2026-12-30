//! Read-only Android 15 r1 GateKeeperProxy for a session without enrollment.

use crate::core::constants::android::binder::{INTERFACE, PING};
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::parcel::{
    EX_SECURITY as SECURITY, EX_UNSUPPORTED_OPERATION as UNSUPPORTED,
};

use super::binder::{
    Domain, FixturePrincipal,
    host_service::{Call, HostClient, HostService, Stability},
    refusal,
    wire::{Reader, Writer},
};
use crate::platforms::private_files;
use std::{fs::File, io, os::unix::net::UnixStream};

use crate::core::constants::android::interfaces::GATEKEEPER as NAME;
const GET_SECURE_USER_ID: u32 = 4;
use crate::core::constants::android::parcel::EX_BAD_PARCELABLE as MALFORMED;
use crate::core::constants::android::parcel::EX_ILLEGAL_STATE as STATE;

fn query(call: &Call<'_>, directory: &File) -> Result<i64, i32> {
    if call.pid == 0 || call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
        return Err(SECURITY);
    }
    if call.code != GET_SECURE_USER_ID {
        return Err(UNSUPPORTED);
    }
    let mut input = Reader::new(call.parcel);
    input.interface(NAME).map_err(|_| SECURITY)?;
    let user = input.i32().map_err(|_| MALFORMED)?;
    if !input.is_empty() || !call.objects.is_empty() {
        return Err(MALFORMED);
    }
    if user != 0 {
        return Err(SECURITY);
    }
    // The directory is exclusively owned by the environment. Never follow
    // links or interpret unauthenticated records as an Android identity.
    match private_files::entries(directory) {
        Ok(entries) if entries.is_empty() => Ok(0),
        _ => Err(STATE),
    }
}

#[doc(hidden)]
pub fn serve(channel: UnixStream, directory: File) -> io::Result<()> {
    if !directory.metadata()?.is_dir() || !private_files::entries(&directory)?.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let domain = Domain::remote(channel, FixturePrincipal::Gatekeeper)?;
    let service = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    println!("gatekeeper: registered");
    service.run(&mut |call: &Call<'_>| {
        let mut out = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                out.string(NAME);
            }
            _ => match query(call, &directory) {
                Ok(sid) => {
                    out.i32(0).i64(sid);
                }
                Err(code) => {
                    refusal::reject(
                        &mut out,
                        NAME,
                        code,
                        format_args!("gatekeeper: rejected method={} exception={code}", call.code),
                    );
                }
            },
        }
        out.bytes
    })
}

#[doc(hidden)]
pub fn visible(channel: UnixStream, principal: FixturePrincipal) -> io::Result<bool> {
    let client = HostClient::new(Domain::remote(channel, principal)?);
    let Some(bytes) = client.call_by_name(NAME, NAME, INTERFACE)? else {
        return Ok(false);
    };
    let mut reply = Reader::new(&bytes);
    if reply.string()? != NAME || !reply.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn sid_requires_authenticated_caller_and_verified_absence() {
        let root = std::env::temp_dir().join(format!("aether-gatekeeper-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let directory = File::open(&root).unwrap();
        let mut data = Writer::default();
        data.interface(NAME).i32(0);
        let mut call = Call {
            node: 1,
            pid: 83,
            uid: 1000,
            security_context: b"u:r:system_server:s0\0",
            code: GET_SECURE_USER_ID,
            parcel: &data.bytes,
            objects: &[],
        };
        assert_eq!(query(&call, &directory), Ok(0));
        call.security_context = b"u:r:gatekeeperd:s0\0";
        assert_eq!(query(&call, &directory), Err(SECURITY));
        call.security_context = b"u:r:system_server:s0\0";
        call.uid = 2000;
        assert_eq!(query(&call, &directory), Err(SECURITY));
        call.uid = 1000;
        for code in [1, 2, 3, 5, 6] {
            call.code = code;
            assert_eq!(query(&call, &directory), Err(UNSUPPORTED));
        }
        call.code = GET_SECURE_USER_ID;
        call.objects = &[0];
        assert_eq!(query(&call, &directory), Err(MALFORMED));
        call.objects = &[];
        let mut other = Writer::default();
        other.interface(NAME).i32(1);
        call.parcel = &other.bytes;
        assert_eq!(query(&call, &directory), Err(SECURITY));
        call.parcel = &data.bytes;
        let file = File::create_new(root.join("0")).unwrap();
        assert_eq!(query(&call, &directory), Err(STATE));
        assert_eq!(query(&call, &file), Err(STATE));
        fs::remove_file(root.join("0")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
