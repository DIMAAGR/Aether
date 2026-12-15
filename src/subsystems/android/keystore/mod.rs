//! Private Android 15 Keystore2 endpoint for the LockSettings protector.
mod import;
mod operation;
mod store;

use super::binder::{
    Domain, FixturePrincipal, Parcel,
    host_service::{Call, HostService, NODE, Service, Stability, push_stable_binder},
    wire::{Reader, Writer},
};
use std::{
    fs::File,
    io::{self, ErrorKind},
    os::unix::net::UnixStream,
};
use store::Store;

const NAME: &str = "android.system.keystore2.IKeystoreService/default";
const SERVICE: &str = "android.system.keystore2.IKeystoreService";
const BACKEND: u64 = 2;
const MAINTENANCE: u64 = 3;
const MAINTENANCE_TOKEN: &str = "android.security.maintenance.IKeystoreMaintenance";
const PERMISSION_DENIED: i32 = 6;
const INVALID_ARGUMENT: i32 = 20;

fn error(e: io::Error) -> i32 {
    match e.kind() {
        ErrorKind::PermissionDenied => PERMISSION_DENIED,
        ErrorKind::NotFound => 7,
        _ => 4, // SYSTEM_ERROR, including failed envelope authentication
    }
}

fn malformed(e: io::Error) -> i32 {
    if e.kind() == ErrorKind::PermissionDenied {
        PERMISSION_DENIED
    } else {
        INVALID_ARGUMENT
    }
}

fn level(out: &mut Writer, objects: &mut Vec<u64>) {
    push_stable_binder(out, objects, BACKEND, Stability::Vintf);
}

impl Store {
    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        let mut out = Writer::default();
        let mut objects = Vec::new();
        let token = match call.node {
            NODE => SERVICE,
            BACKEND => import::LEVEL,
            MAINTENANCE => MAINTENANCE_TOKEN,
            node if self.operation.as_ref().is_some_and(|op| op.node == node) => operation::TOKEN,
            _ => return Err(PERMISSION_DENIED),
        };
        if !call.objects.is_empty() {
            return Err(INVALID_ARGUMENT);
        }
        match call.code {
            0x5f50_4e47 => return Ok(Parcel::new(Vec::new(), objects)),
            0x5f4e_5446 => {
                out.string(token);
                return Ok(Parcel::new(out.bytes, objects));
            }
            _ => {}
        }
        if call.pid == 0 || call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
            return Err(PERMISSION_DENIED);
        }
        out.i32(0);
        let mut input = Reader::new(call.parcel);
        match (call.node, call.code) {
            (MAINTENANCE, 2) => {
                input.interface(MAINTENANCE_TOKEN).map_err(malformed)?;
                if input.i32().map_err(malformed)? != 0 {
                    return Err(PERMISSION_DENIED);
                }
                // SyntheticPassword v3 derives a 256-bit subkey rendered as hex.
                if input.i32().map_err(malformed)? != 64 {
                    return Err(INVALID_ARGUMENT);
                }
                let password = input.take(64).map_err(malformed)?;
                let allow_existing = match input.i32().map_err(malformed)? {
                    0 => false,
                    1 => true,
                    _ => return Err(INVALID_ARGUMENT),
                };
                if !input.is_empty() || !password.iter().all(u8::is_ascii_hexdigit) {
                    return Err(INVALID_ARGUMENT);
                }
                self.initialize_user(password, allow_existing)
                    .map_err(|_| 4)?;
            }
            (NODE, 1) => {
                input.interface(SERVICE).map_err(malformed)?;
                let route = input.i32().map_err(malformed)?;
                if !input.is_empty() {
                    return Err(INVALID_ARGUMENT);
                }
                // The framework selects the default route, including on the
                // software AVD. Metadata reports the actual SOFTWARE origin.
                if route != 1 {
                    return Err(-68);
                }
                level(&mut out, &mut objects);
            }
            (BACKEND, 1) => {
                let node = self.begin(call.pid, &mut input)?;
                out.parcelable(|response| {
                    push_stable_binder(response, &mut objects, node, Stability::Vintf);
                    response.i32(0).i32(0).i32(-1);
                });
            }
            (4.., _) => return self.complete(call, input),
            (BACKEND, 3) => {
                let key = import::decode(call.parcel).map_err(malformed)?;
                if key.rollback {
                    return Err(-67);
                }
                let (id, ms) = self.install(&key).map_err(error)?;
                self.issued = None;
                self.operation = None;
                import::metadata(&mut out, id, ms);
            }
            (NODE, 2 | 5) => {
                input.interface(SERVICE).map_err(malformed)?;
                let alias = import::descriptor(&mut input).map_err(malformed)?;
                if !input.is_empty() {
                    return Err(INVALID_ARGUMENT);
                }
                if call.code == 5 {
                    self.delete(&alias).map_err(error)?;
                    self.issued = None;
                    self.operation = None;
                } else {
                    let (id, ms) = self.read(&alias).map_err(error)?;
                    self.issued = Some((call.pid, id, alias));
                    out.parcelable(|response| {
                        level(response, &mut objects);
                        import::metadata(response, id, ms);
                    });
                }
            }
            _ => return Err(-100),
        }
        Ok(Parcel::new(out.bytes, objects))
    }
}

impl Service for Store {
    fn released(&mut self, node: u64) {
        if self.operation.as_ref().is_some_and(|op| op.node == node) {
            self.operation = None;
        }
    }

    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let result = self.dispatch(call);
        eprintln!(
            "keystore: node={} method={} status={}",
            call.node,
            call.code,
            result.as_ref().err().copied().unwrap_or(0)
        );
        result.unwrap_or_else(|code| {
            let mut out = Writer::default();
            out.i32(-8).string(SERVICE).i32(0).i32(code);
            Parcel::new(out.bytes, Vec::new())
        })
    }
}

#[doc(hidden)]
pub fn serve(
    channel: UnixStream,
    directory: File,
    identity: [u8; 16],
    provision: bool,
) -> io::Result<()> {
    let mut store = Store::open(directory, identity, provision)?;
    let domain = Domain::remote(channel, FixturePrincipal::Keystore)?;
    let service = HostService::register_with_security_context(domain, NAME, Stability::Vintf)?;
    service.add_service(
        "android.security.maintenance",
        MAINTENANCE,
        Stability::System,
        0x1000,
    )?;
    println!("keystore: registered");
    service.run(&mut store)
}
