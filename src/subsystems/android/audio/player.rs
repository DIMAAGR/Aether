//! `media.player` of a session without audio output (ADR 071). r1 clients
//! wait for the service without a limit. It answers, and every player or
//! retriever it gives out fails on its first use with UNKNOWN_ERROR, which
//! `MediaPlayer` reports to the app as an IOException.
//!
//! The codec list it gives out is empty. A null list would make the client
//! list the codecs in its own process, and r1 `Codec2Client` aborts there
//! without a hardware service manager.

use crate::core::constants::android::binder::{INTERFACE, PING, UNKNOWN_TRANSACTION};

use super::{Call, Domain, HostService, Parcel, Reader, Stability, UnixStream, Writer, io, note};
use crate::android::binder::{
    FixturePrincipal, STATUS_CODE, host_service, host_service::push_binder,
};

const NAME: &str = "media.player";
const SERVICE: &str = "android.media.IMediaPlayerService";
const PLAYER: &str = "android.media.IMediaPlayer";
const RETRIEVER: &str = "android.media.IMediaMetadataRetriever";
const CODECS: &str = "android.media.IMediaCodecList";
const PLAYER_NODE: u64 = 2;
const RETRIEVER_NODE: u64 = 3;
const CODECS_NODE: u64 = 4;
const CREATE: u32 = 1;
const CREATE_METADATA_RETRIEVER: u32 = 3;
const GET_CODEC_LIST: u32 = 7;
const DISCONNECT: u32 = 1;
const COUNT_CODECS: u32 = 2;
const GET_CODEC_INFO: u32 = 3;
const GET_GLOBAL_SETTINGS: u32 = 4;
const FIND_CODEC_BY_TYPE: u32 = 5;
const FIND_CODEC_BY_NAME: u32 = 6;
use crate::core::constants::android::binder::PERMISSION_DENIED;
use crate::core::constants::android::status::NAME_NOT_FOUND;
const OUT_OF_RANGE: i32 = -34;
const UNKNOWN_ERROR: i32 = i32::MIN;

struct Silent;

impl host_service::Service for Silent {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        let descriptor = match call.node {
            PLAYER_NODE => PLAYER,
            RETRIEVER_NODE => RETRIEVER,
            CODECS_NODE => CODECS,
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
                GET_CODEC_LIST => push_binder(&mut reply, &mut offsets, CODECS_NODE),
                _ => {
                    reply.i32(UNKNOWN_TRANSACTION);
                }
            },
            code if call.node == CODECS_NODE => {
                reply.i32(match code {
                    COUNT_CODECS => 0,
                    GET_CODEC_INFO | GET_GLOBAL_SETTINGS => OUT_OF_RANGE,
                    FIND_CODEC_BY_TYPE | FIND_CODEC_BY_NAME => NAME_NOT_FOUND,
                    _ => UNKNOWN_TRANSACTION,
                });
            }
            DISCONNECT => {}
            code => {
                note(format_args!(
                    "media: no output, node={} code={code}",
                    call.node
                ));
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
        let listed = matches!(
            code,
            COUNT_CODECS
                | GET_CODEC_INFO
                | GET_GLOBAL_SETTINGS
                | FIND_CODEC_BY_TYPE
                | FIND_CODEC_BY_NAME
                | PING
                | INTERFACE
        );
        if (node == host_service::NODE && !known) || (node == CODECS_NODE && !listed) {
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

    #[test]
    fn the_codec_list_is_empty() {
        let (list, flags) = ask(host_service::NODE, GET_CODEC_LIST, SERVICE);
        assert_eq!((list.offsets.as_slice(), flags), (&[0u64][..], 0));
        for (code, expected) in [
            (COUNT_CODECS, 0),
            (GET_CODEC_INFO, OUT_OF_RANGE),
            (GET_GLOBAL_SETTINGS, OUT_OF_RANGE),
            (FIND_CODEC_BY_TYPE, NAME_NOT_FOUND),
            (FIND_CODEC_BY_NAME, NAME_NOT_FOUND),
        ] {
            let (reply, flags) = ask(CODECS_NODE, code, CODECS);
            assert_eq!(
                (reply.bytes.as_slice(), flags),
                (&expected.to_le_bytes()[..], 0)
            );
        }
        assert_eq!(ask(CODECS_NODE, 1, CODECS).1, STATUS_CODE);
    }
}
