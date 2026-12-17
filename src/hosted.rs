//! Private hosted worker entry points. The differential harness reuses the
//! adapters with its own dispatch and Android reference transport.
use sha2::{Digest, Sha256};
use std::{fmt::Write, path::Path, process::ExitCode};

const DEVICE_DIR: &str = "/data/local/tmp/aether-diff";
fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}
fn sha256(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}
fn digest_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

// The shared worker currently also defines laboratory-only observers.
// They have no dispatch entries in this binary.
#[allow(dead_code)]
#[path = "../tests/differential/bionic_resources.rs"]
mod bionic_resources;
#[allow(dead_code)]
#[path = "../tests/differential/m03.rs"]
mod m03;

pub(crate) fn run() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let Some((role, rest)) = args.split_first() else {
        return ExitCode::from(2);
    };
    match role.as_str() {
        #[cfg(feature = "native-launch-client")]
        "launch-client" => {
            let [channel, digest] = rest else {
                return ExitCode::from(2);
            };
            match m03::inherited_policy_stream(channel)
                .and_then(|stream| Ok(aether::activity::launch_client(stream, digest)?))
            {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("launch-client: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        "binder-domain" => m03::broker(rest),
        "keystore" => m03::keystore(rest),
        "gatekeeperd" => m03::gatekeeper(rest),
        "audioserver" => m03::audioserver(rest),
        "netd" => m03::netd(rest),
        "storaged" => m03::storaged(rest),
        "vold" => m03::vold(rest),
        "installd" => m03::installd(rest),
        "lmkd" => m03::lmkd(rest),
        "graphics-allocator" => m03::graphics_allocator(rest),
        "health" => m03::health(rest),
        "linux-launch"
            if matches!(
                rest.first().map(String::as_str),
                Some("binder-service-manager" | "dex-high-heap" | "apex-service" | "artd")
            ) =>
        {
            m03::child(rest)
        }
        _ => {
            eprintln!("papel hospedado inválido: {role}");
            ExitCode::from(2)
        }
    }
}
