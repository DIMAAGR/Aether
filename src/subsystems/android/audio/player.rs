//! `media.player` of a session without audio output (ADR 071). r1 clients
//! wait for the service without a limit. It answers, and every player or
//! retriever it gives out fails on its first use with UNKNOWN_ERROR, which
//! `MediaPlayer` reports to the app as an IOException.
use super::{Call, Domain, HostService, Parcel, Reader, Stability, UnixStream, Writer, io};
use crate::android::binder::{
    FixturePrincipal, STATUS_CODE, host_service, host_service::push_binder,
};

const NAME: &str = "media.player";
const SERVICE: &str = "android.media.IMediaPlayerService";
const PLAYER: &str = "android.media.IMediaPlayer";
const RETRIEVER: &str = "android.media.IMediaMetadataRetriever";
const PLAYER_NODE: u64 = 2;
const RETRIEVER_NODE: u64 = 3;
const CREATE: u32 = 1;
const CREATE_METADATA_RETRIEVER: u32 = 3;
const GET_CODEC_LIST: u32 = 7;
const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const DISCONNECT: u32 = 1;
const UNKNOWN_TRANSACTION: i32 = -74;
const PERMISSION_DENIED: i32 = -1;
const UNKNOWN_ERROR: i32 = i32::MIN;

struct Silent;

impl host_service::Service for Silent {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let descriptor = match call.node {
            PLAYER_NODE => PLAYER,
            RETRIEVER_NODE => RETRIEVER,
            _ => SERVICE,
        };
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(descriptor);
            }
            _ if Reader::new(call.parcel).interface(descriptor).is_err() => {
                reply.i32(PERMISSION_DENIED);
            }
            code if call.node == host_service::NODE => match code {
                CREATE => push_binder(&mut reply, &mut offsets, PLAYER_NODE),
                CREATE_METADATA_RETRIEVER => push_binder(&mut reply, &mut offsets, RETRIEVER_NODE),
                // Null: the client lists the codecs in its own process.
                GET_CODEC_LIST => reply.null_binder(),
                _ => {
                    reply.i32(UNKNOWN_TRANSACTION);
                }
            },
            DISCONNECT => {}
            code => {
                eprintln!("media: no output, node={} code={code}", call.node);
                reply.i32(UNKNOWN_ERROR);
            }
        }
        Parcel::new(reply.bytes, offsets)
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = matches!(
            code,
            CREATE | CREATE_METADATA_RETRIEVER | GET_CODEC_LIST | PING | INTERFACE
        );
        if node == host_service::NODE && !known {
            STATUS_CODE
        } else {
            0
        }
    }
}

pub(super) fn serve(channel: UnixStream) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::MediaServer)?;
    HostService::register_with_security_context(domain, NAME, Stability::System)?.run(&mut Silent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use host_service::Service as _;

    fn ask(node: u64, code: u32, descriptor: &str) -> (Parcel, u32) {
        let mut request = Writer::default();
        request.interface(descriptor);
        let call = Call {
            node,
            pid: 7,
            security_context: b"",
            code,
            uid: 10009,
            parcel: &request.bytes,
            objects: &[],
        };
        (Silent.answer(&call), Silent.reply_flags(node, code))
    }

    #[test]
    fn players_are_given_out_and_fail_on_use() {
        for (code, node, descriptor) in [
            (CREATE, PLAYER_NODE, PLAYER),
            (CREATE_METADATA_RETRIEVER, RETRIEVER_NODE, RETRIEVER),
        ] {
            let (created, flags) = ask(host_service::NODE, code, SERVICE);
            assert_eq!((created.offsets.as_slice(), flags), (&[0u64][..], 0));
            let (failed, _) = ask(node, 2, descriptor);
            assert_eq!(failed.bytes, UNKNOWN_ERROR.to_le_bytes());
            assert!(ask(node, DISCONNECT, descriptor).0.bytes.is_empty());
        }
        let (foreign, _) = ask(PLAYER_NODE, 2, SERVICE);
        assert_eq!(foreign.bytes, PERMISSION_DENIED.to_le_bytes());
        assert_eq!(ask(host_service::NODE, 2, SERVICE).1, STATUS_CODE);
    }
}
