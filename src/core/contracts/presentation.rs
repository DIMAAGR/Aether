//! Compositor-to-presenter controls. Window state belongs to the receiver.
use std::io::{self, ErrorKind};

pub(crate) const PACKET_SIZE: usize = 13;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Presented,
    Resize([i32; 2]),
    Close,
}

impl Control {
    pub(crate) fn packet(self, producer: u32) -> [u8; PACKET_SIZE] {
        let (action, [width, height]) = match self {
            Self::Presented => (7, [0, 0]),
            Self::Resize(size) => (8, size),
            Self::Close => (9, [0, 0]),
        };
        let mut bytes = [0; PACKET_SIZE];
        bytes[0] = action;
        bytes[1..5].copy_from_slice(&producer.to_be_bytes());
        bytes[5..9].copy_from_slice(&width.to_be_bytes());
        bytes[9..].copy_from_slice(&height.to_be_bytes());
        bytes
    }

    pub(crate) fn decode(bytes: &[u8; PACKET_SIZE], producer: u32) -> io::Result<Self> {
        if producer == 0 || bytes[1..5] != producer.to_be_bytes() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let width = i32::from_be_bytes(bytes[5..9].try_into().unwrap());
        let height = i32::from_be_bytes(bytes[9..].try_into().unwrap());
        match (bytes[0], width, height) {
            (7, 0, 0) => Ok(Self::Presented),
            // The compositor bounds dimensions against the producer's extent.
            (8, w, h) if w != 0 && h != 0 => Ok(Self::Resize([w, h])),
            (9, 0, 0) => Ok(Self::Close),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
}
