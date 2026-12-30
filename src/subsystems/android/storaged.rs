//! Android 15 r1 system/core/storaged, IStoraged.onUserStarted only.
//! The directory is the supervisor-pinned misc_ce/0/storaged of this
//! environment. An existing history needs a real proto reader. Never discard it.
use crate::core::constants::android::service_log;
use crate::core::constants::android::identity::{SYSTEM_SERVER_CONTEXT, SYSTEM_UID};
use crate::core::constants::android::binder::{INTERFACE, PING};
use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostService, NODE, Service, Stability},
    refusal,
    wire::{Reader, Writer},
};
use crate::platforms::private_files;
use std::{
    fs::File,
    io,
    os::unix::{fs::MetadataExt, net::UnixStream},
};

const DESCRIPTOR: &str = "android.os.IStoraged";
struct History {
    directory: File,
    loaded: bool,
}

fn started(call: &Call<'_>) -> Result<(), i32> {
    if call.node != NODE
        || call.pid == 0
        || call.uid != SYSTEM_UID
        || call.security_context != SYSTEM_SERVER_CONTEXT
    {
        return Err(-1);
    }
    if call.code != 1 {
        return Err(-7);
    }
    let mut request = Reader::new(call.parcel);
    request.interface(DESCRIPTOR).map_err(|_| -1)?;
    let user = request.i32().map_err(|_| -2)?;
    if !request.is_empty() || !call.objects.is_empty() {
        return Err(-2);
    }
    if user != 0 {
        return Err(-1);
    }
    Ok(())
}

impl History {
    fn load(&mut self, call: &Call<'_>) -> Result<(), i32> {
        started(call)?;
        if !self.loaded {
            let meta = self.directory.metadata().map_err(|_| -5)?;
            if !meta.is_dir() || meta.nlink() == 0 || meta.mode() & 0o7777 != 0o700 {
                return Err(-5);
            }
            if !private_files::entries(&self.directory)
                .map_err(|_| -5)?
                .is_empty()
            {
                return Err(-7);
            }
            self.loaded = true;
            refusal::note_static(service_log::STORAGED_EMPTY_HISTORY);
        }
        refusal::note_static(service_log::STORAGED_USER_STARTED);
        Ok(())
    }
}
impl Service for History {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(DESCRIPTOR);
            }
            _ => match self.load(call) {
                Ok(()) => {
                    reply.i32(0);
                }
                Err(error) => {
                    refusal::reject(
                        &mut reply,
                        "IStoraged",
                        error,
                        format_args!("storaged: rejected code={} exception={error}", call.code),
                    );
                }
            },
        }
        Parcel::new(reply.bytes, vec![])
    }
}
#[doc(hidden)]
pub fn serve(channel: UnixStream, directory: File) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::Storaged)?;
    let service =
        HostService::register_with_security_context(domain, "storaged", Stability::System)?;
    println!("storaged: registered");
    service.run(&mut History {
        directory,
        loaded: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_verified_server_can_load_the_primary_user() {
        let parse = |uid, code, user, extra| {
            let mut parcel = Writer::default();
            parcel.interface(DESCRIPTOR).i32(user);
            if extra {
                parcel.i32(0);
            }
            started(&Call {
                node: NODE,
                pid: 1,
                uid,
                code,
                parcel: &parcel.bytes,
                objects: &[],
                security_context: b"u:r:system_server:s0\0",
            })
        };
        assert_eq!(parse(1000, 1, 0, false), Ok(()));
        assert_eq!(parse(2000, 1, 0, false), Err(-1));
        assert_eq!(parse(1000, 1, 1, false), Err(-1));
        assert_eq!(parse(1000, 1, 0, true), Err(-2));
        assert_eq!(parse(1000, 2, 0, false), Err(-7));
    }
}
