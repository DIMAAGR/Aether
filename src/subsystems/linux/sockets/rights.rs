//! Explicit per-connection grants for SCM_RIGHTS in the Linux ABI.
use crate::platforms::{unix_rights, unix_stream::Connected};
use std::{
    fs::File,
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::fs::MetadataExt,
    },
};

pub(super) const HEADER: usize = 16;
pub(super) const LIMIT: usize = unix_rights::LIMIT;
pub(super) const MAX_CONTROL: usize = HEADER + LIMIT * 4;

pub(in crate::subsystems::linux) struct Endpoint {
    pub(super) connected: Connected,
    grants: Vec<Grant>,
    pub(super) property_service: bool,
    pub(in crate::subsystems::linux) paired: bool,
}

struct Grant {
    _resource: File,
    device: u64,
    inode: u64,
}

impl Endpoint {
    pub(super) fn pair() -> io::Result<[Self; 2]> {
        Ok(Connected::pair()?.map(Self::pair_end))
    }

    /// The end of a pair that the authority made for this app.
    pub(in crate::subsystems::linux) fn received(
        socket: std::os::fd::OwnedFd,
    ) -> io::Result<Self> {
        Connected::new(socket.into()).map(Self::pair_end)
    }

    pub(super) fn pair_end(connected: Connected) -> Self {
        Self {
            connected,
            grants: Vec::new(),
            property_service: false,
            paired: true,
        }
    }

    pub(in crate::subsystems::linux) fn new(
        connected: Connected,
        files: Vec<File>,
    ) -> io::Result<Self> {
        let grants = files
            .into_iter()
            .map(|resource| {
                let info = resource.metadata()?;
                if !unix_rights::read_only_regular(&resource)? {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                Ok(Grant {
                    device: info.dev(),
                    inode: info.ino(),
                    _resource: resource,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        Ok(Self {
            connected,
            grants,
            paired: false,
            property_service: false,
        })
    }

    pub(in crate::subsystems::linux) fn property_service(connected: Connected) -> Self {
        Self {
            connected,
            grants: Vec::new(),
            paired: false,
            property_service: true,
        }
    }

    pub(in crate::subsystems::linux) fn is_property_service(&self) -> bool {
        self.property_service
    }

    pub(in crate::subsystems::linux) fn send_property(&self, bytes: &[u8]) -> io::Result<usize> {
        self.connected.send(bytes)
    }

    pub(super) fn authorizes(&self, file: &File) -> io::Result<bool> {
        let info = file.metadata()?;
        let same = self.grants.iter().any(|grant| {
            // The grant retains the inode, preventing identity reuse while live.
            grant.device == info.dev() && grant.inode == info.ino()
        });
        Ok(same && unix_rights::read_only_regular(file)?)
    }
}

impl AsFd for Endpoint {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.connected.as_fd()
    }
}

// Single Linux cmsghdr with SOL_SOCKET/SCM_RIGHTS, which may carry no
// descriptor, as in libbase's writes. No native FD appears here.
pub(super) fn decode(bytes: &[u8]) -> Option<Vec<i32>> {
    let header = bytes.get(..HEADER)?;
    let len = super::read_u64(header, 0) as usize;
    if len < HEADER
        || len > bytes.len()
        || bytes.len() > len.next_multiple_of(8)
        || (len - HEADER) % 4 != 0
        || header[8..16] != [1, 0, 0, 0, 1, 0, 0, 0]
    {
        return None;
    }
    Some(
        bytes[HEADER..len]
            .chunks_exact(4)
            .map(|fd| i32::from_le_bytes(fd.try_into().expect("fd")))
            .collect(),
    )
}

pub(super) fn encode(fds: &[i32], capacity: usize) -> Vec<u8> {
    if fds.is_empty() {
        return Vec::new();
    }
    let len = HEADER + fds.len() * 4;
    // cmsg_len excludes the optional padding copied into msg_control.
    let padded = len.next_multiple_of(8).min(capacity);
    let mut data = Vec::with_capacity(padded.max(len));
    data.extend_from_slice(&(len as u64).to_le_bytes());
    data.extend_from_slice(&1i32.to_le_bytes());
    data.extend_from_slice(&1i32.to_le_bytes());
    for fd in fds {
        data.extend_from_slice(&fd.to_le_bytes());
    }
    data.resize(padded, 0);
    data
}
