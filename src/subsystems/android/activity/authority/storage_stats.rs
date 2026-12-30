//! r1 StorageStatsService: the room of the storage, which every app may ask
//! about, and what an app occupies, which r1 tells to that app alone.
use crate::core::constants::android::identity::PER_USER_RANGE;
use super::*;
use crate::platforms::private_files;

pub(super) const DESCRIPTOR: &str = "android.app.usage.IStorageStatsManager";
const IS_QUOTA_SUPPORTED: u32 = 1;
const IS_RESERVED_SUPPORTED: u32 = 2;
const GET_TOTAL_BYTES: u32 = 3;
const GET_FREE_BYTES: u32 = 4;
const GET_CACHE_BYTES: u32 = 5;
const GET_CACHE_QUOTA_BYTES: u32 = 6;
const QUERY_STATS_FOR_PACKAGE: u32 = 7;
const QUERY_STATS_FOR_UID: u32 = 8;
const QUERY_STATS_FOR_USER: u32 = 9;
const QUERY_EXTERNAL_STATS_FOR_USER: u32 = 10;

use crate::core::constants::android::parcel::EX_PARCELABLE;

/// What `installd` measures of a package, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Occupied {
    pub(crate) code: u64,
    /// With the caches, as `StorageStats.getDataBytes` has it.
    pub(crate) data: u64,
    pub(crate) cache: u64,
    /// The part of `cache` that is in the shared storage.
    pub(crate) external_cache: u64,
}

impl Occupied {
    /// `StorageStats.writeToParcel`. Nothing here is compiled ahead of time
    /// or has a profile, and the parts of the code are not told apart.
    fn write(self, reply: &mut Writer) {
        reply.i32(1);
        for value in [self.code, self.data, self.cache, 0, 0, 0, 0, 0, 0] {
            reply.i64(value as i64);
        }
        reply.i64(self.external_cache as i64);
    }
}

/// `writeException` of a `ParcelableException`, which the client opens to
/// throw its cause.
fn write_cause(reply: &mut Writer, class: &str, message: &str) {
    let mut cause = Writer::default();
    cause.string("android.os.ParcelableException");
    cause.string(class).string(message);
    *reply = Writer::default();
    reply.i32(EX_PARCELABLE).string(message).i32(0);
    reply.i32(cause.bytes.len() as i32 + 4);
    reply.bytes.extend_from_slice(&cause.bytes);
}

pub(super) fn answers(code: u32) -> bool {
    (IS_QUOTA_SUPPORTED..=QUERY_EXTERNAL_STATS_FOR_USER).contains(&code)
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn storage_stats_call(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let volume = request.nullable_string().map_err(malformed)?;
        let mut package = None;
        let mut number = 0;
        if call.code == QUERY_STATS_FOR_PACKAGE {
            package = request.nullable_string().map_err(malformed)?;
        }
        if (GET_CACHE_QUOTA_BYTES..=QUERY_EXTERNAL_STATS_FOR_USER).contains(&call.code) {
            number = request.i32().map_err(malformed)?;
        }
        // The caller names itself. Its UID says who it is.
        request.nullable_string().map_err(malformed)?;
        finish(request)?;
        if volume.is_some() {
            return Err(unanswered("only the internal storage exists"));
        }
        match call.code {
            QUERY_STATS_FOR_PACKAGE => {
                check_user(number)?;
                return self.occupied_by(package.unwrap_or_default(), reply);
            }
            QUERY_STATS_FOR_UID => {
                check_user(number.div_euclid(PER_USER_RANGE as i32))?;
                let own = self.start.uid as i32 == number;
                let package = if own {
                    Some(self.start.bind.package_name.clone())
                } else {
                    let others = self.start.others.as_mut();
                    others.and_then(|others| others.package(number as u32))
                };
                // r1 refuses another UID before it looks for its packages.
                return match package {
                    Some(package) => self.occupied_by(package, reply),
                    None => Err(self.no_statistics()),
                };
            }
            GET_CACHE_BYTES
            | GET_CACHE_QUOTA_BYTES
            | QUERY_STATS_FOR_USER
            | QUERY_EXTERNAL_STATS_FOR_USER => return Err(self.no_statistics()),
            _ => {}
        }
        let root = (self.start.shared_storage.as_ref())
            .ok_or_else(|| unanswered("no shared storage in this session"))?;
        let space = || {
            private_files::space(root).map_err(|error| unanswered(format!("storage room: {error}")))
        };
        match call.code {
            // Both need the quota of ext4 or f2fs.
            IS_QUOTA_SUPPORTED | IS_RESERVED_SUPPORTED => reply.i32(0),
            GET_TOTAL_BYTES => {
                let space = space()?;
                reply.i64(total(space.blocks.saturating_mul(space.block)) as i64)
            }
            GET_FREE_BYTES => {
                let space = space()?;
                reply.i64(space.available.saturating_mul(space.block) as i64)
            }
            _ => return Err(unanswered("storage statistics")),
        };
        Ok(())
    }

    /// `enforceStatsPermission` in `MODE_DEFAULT`.
    fn no_statistics(&self) -> Refusal {
        Refusal::Exception(
            EX_SECURITY,
            format!(
                "Caller does not have android.permission.PACKAGE_USAGE_STATS; \
                 callingPackage={}, callingUid={}",
                self.start.bind.package_name, self.start.uid
            ),
        )
    }

    /// An app asks about itself. A store also learns how big the code of an
    /// app that it sees is, and nothing about its data (ADR 117).
    fn occupied_by(&mut self, package: String, reply: &mut Writer) -> Result<(), Refusal> {
        let own = package == self.start.bind.package_name;
        let store = !own && self.installs_offered() && self.start.permissions.store(self.start.uid);
        let found = match &mut self.start.others {
            Some(others) if own || store => others.occupied(&package),
            Some(others) => {
                if others.sees(&package) {
                    return Err(self.no_statistics());
                }
                Ok(None)
            }
            None if own => return Err(unanswered("this session does not measure its app")),
            None => Ok(None),
        };
        match found {
            Ok(Some(occupied)) if own => occupied.write(reply),
            Ok(Some(Occupied { code, .. })) => Occupied {
                code,
                ..Default::default()
            }
            .write(reply),
            Ok(None) => write_cause(
                reply,
                "android.content.pm.PackageManager$NameNotFoundException",
                &package,
            ),
            Err(error) => {
                eprintln!("storage statistics: {error}");
                write_cause(reply, "java.io.IOException", "the app could not be measured");
            }
        }
        Ok(())
    }
}

/// No app here holds `INTERACT_ACROSS_USERS`.
fn check_user(user: i32) -> Result<(), Refusal> {
    if user == 0 {
        return Ok(());
    }
    Err(Refusal::Exception(
        EX_SECURITY,
        "Neither user nor process has android.permission.INTERACT_ACROSS_USERS.".into(),
    ))
}

/// `FileUtils.roundStorageSize`: the size on the box of the device.
fn rounded(size: u64) -> u64 {
    let (mut value, mut power) = (1_u64, 1_u64);
    while value.saturating_mul(power) < size {
        value <<= 1;
        if value > 512 {
            value = 1;
            power = power.saturating_mul(1000);
        }
    }
    value.saturating_mul(power)
}

/// Above 512 GB r1 rounds only what is at most 3 GB short.
fn total(size: u64) -> u64 {
    use crate::core::constants::units::GB;
    let round = rounded(size);
    if round <= 512 * GB || round - size <= 3 * GB {
        round
    } else {
        size
    }
}

#[cfg(test)]
mod tests {
    use super::total;

    #[test]
    fn the_total_is_the_size_that_r1_reports() {
        const GB: u64 = 1_000_000_000;
        for (size, expected) in [
            // The reference: 6 GB of data and 0.9 GB of system.
            (6_082_144 * 1024 + 856_280 * 1024, 8 * GB),
            (245_107_195_904, 256 * GB),
            (512 * GB, 512 * GB),
            (998 * GB, 1000 * GB),
            (994_662_584_320, 994_662_584_320),
            (1_995 * GB, 1_995 * GB),
            (0, 1),
        ] {
            assert_eq!(total(size), expected, "{size}");
        }
    }
}
