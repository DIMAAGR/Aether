//! AIDL status and presence are outside each typed payload. Reference
//! readers reject trailing bytes even when the payload itself is valid.
use super::{ApplicationInfo, PackageInfo, ServiceInfo, primitives::Out};
use crate::subsystems::android::binder::wire::Writer;
#[cfg(test)]
use {
    super::primitives::{In, bad, unsupported},
    crate::subsystems::android::binder::wire::Reader,
    std::io,
};

pub(crate) fn service_reply(info: Option<&ServiceInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}

#[cfg(test)]
pub(crate) fn read_service_reply(bytes: &[u8]) -> io::Result<Option<ServiceInfo>> {
    reply_of(bytes, ServiceInfo::read)
}

/// An AIDL reply carrying `@nullable` typed results: status, then presence.
#[cfg(test)]
fn reply_of<T>(
    bytes: &[u8],
    read: impl FnOnce(&mut In<'_, '_>) -> io::Result<T>,
) -> io::Result<Option<T>> {
    let mut reader = Reader::new(bytes);
    let mut r = In(&mut reader);
    if r.int()? != 0 {
        return Err(unsupported()); // an exception reply
    }
    let value = if r.flag()? { Some(read(&mut r)?) } else { None };
    if !r.0.is_empty() {
        return Err(bad());
    }
    Ok(value)
}

fn reply_with(write: impl FnOnce(&mut Out<'_>)) -> Vec<u8> {
    let mut writer = Writer::default();
    let mut out = Out(&mut writer);
    out.int(0); // no exception
    write(&mut out);
    writer.bytes
}

#[cfg(test)]
pub(crate) fn read_application_reply(bytes: &[u8]) -> io::Result<Option<ApplicationInfo>> {
    reply_of(bytes, ApplicationInfo::read)
}

pub(crate) fn application_reply(info: Option<&ApplicationInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}

#[cfg(test)]
pub(crate) fn read_package_reply(bytes: &[u8]) -> io::Result<Option<PackageInfo>> {
    reply_of(bytes, PackageInfo::read)
}

pub(crate) fn package_reply(info: Option<&PackageInfo>) -> Vec<u8> {
    reply_with(|w| match info {
        Some(info) => {
            w.int(1);
            info.write(w);
        }
        None => w.int(0),
    })
}
