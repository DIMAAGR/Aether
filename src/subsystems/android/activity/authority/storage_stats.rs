//! r1 StorageStatsService: the room of the storage, which every app may ask
//! about. What each app occupies is not answered yet.
use super::*;
use crate::platforms::private_files;

pub(super) const DESCRIPTOR: &str = "android.app.usage.IStorageStatsManager";
const IS_QUOTA_SUPPORTED: u32 = 1;
const IS_RESERVED_SUPPORTED: u32 = 2;
const GET_TOTAL_BYTES: u32 = 3;
const GET_FREE_BYTES: u32 = 4;

pub(super) fn answers(code: u32) -> bool {
    (IS_QUOTA_SUPPORTED..=GET_FREE_BYTES).contains(&code)
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn storage_stats_call(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let volume = request.nullable_string().map_err(malformed)?;
        // The caller names itself, and r1 does not look at it here.
        request.nullable_string().map_err(malformed)?;
        finish(request)?;
        if volume.is_some() {
            return Err(unanswered("only the internal storage exists"));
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
            _ => return Err(unanswered("storage statistics of an app")),
        };
        Ok(())
    }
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
    const GB: u64 = 1_000_000_000;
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
