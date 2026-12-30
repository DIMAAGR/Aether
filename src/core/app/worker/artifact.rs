//! Verified input for the Bionic worker. Opening returns no guest grant.
//! The caller still selects the guest path, owner, mode, mount and RELRO.
#[cfg(feature = "keystore")]
use crate::core::constants::environment as env_keys;
use crate::{
    platforms::private_files::same_version, shared::algorithms::digest::sha256_matches_any,
};
use std::{
    fs::{File, Metadata},
    io::{self, Read, Seek},
    ops::RangeInclusive,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

/// Consumer of a pinned file, for attribution of worker diagnostics only.
#[derive(Clone, Copy, Debug)]
pub enum Artifact {
    Apex,
    Classpath,
    Library,
    Snapshot,
    Asset,
    Apk,
}

const BAD: io::ErrorKind = io::ErrorKind::InvalidData;
/// Files verified at once. Most of the wait is the first read of each file.
const PARALLEL: usize = 4;

impl Artifact {
    /// Verify through EOF and hand off the same open file at offset zero.
    pub fn open(self, path: &Path, digest: &str) -> io::Result<File> {
        self.open_with(path, &[digest], 0..=u64::MAX)
    }

    /// Verify every file as `open` does, a few at a time, and answer in the caller's order.
    ///
    /// Nothing is published here: the caller takes one result at a time, so the first bad file
    /// still stops it before any later one. Every helper thread has ended when this returns.
    /// The CPU of an `artifact-io` line covers the whole process, so in a group it overlaps.
    pub fn open_all(self, files: &[(PathBuf, &str)]) -> Vec<io::Result<File>> {
        let next = AtomicUsize::new(0);
        let work = || {
            let mut done = Vec::new();
            while let Some((index, (path, digest))) = {
                let index = next.fetch_add(1, Ordering::Relaxed);
                files.get(index).map(|file| (index, file))
            } {
                done.push((index, self.open(path, digest)));
            }
            done
        };
        let mut all = std::thread::scope(|scope| {
            // The caller works too: a refused thread only makes this slower.
            let helpers: Vec<_> = (1..PARALLEL.min(files.len()))
                .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok())
                .collect();
            let mut all = work();
            for helper in helpers {
                all.extend(helper.join().expect("artifact verification panicked"));
            }
            all
        });
        all.sort_unstable_by_key(|(index, _)| *index);
        all.into_iter().map(|(_, file)| file).collect()
    }

    /// Open without reading. Only for a publication that checks the content before any use.
    pub fn open_unread(path: &Path) -> io::Result<File> {
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        let version = file.metadata()?;
        finish(path, file, &version)
    }

    /// Accept only the caller's explicit digest alternatives and size range.
    pub fn open_with(
        self,
        path: &Path,
        pins: &[&str],
        sizes: RangeInclusive<u64>,
    ) -> io::Result<File> {
        let mut file = File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        let version = file.metadata()?;
        let len = version.len();
        if !version.is_file() || !sizes.contains(&len) || pins.is_empty() {
            return Err(BAD.into());
        }
        #[cfg(feature = "keystore")]
        let sample = if matches!(
            self,
            Self::Apex | Self::Classpath | Self::Library | Self::Apk
        ) && [env_keys::TEST_ACTIVATION_TRACE, env_keys::TEST_ARTIFACT_IO]
            .iter()
            .any(|key| std::env::var_os(key).as_deref() == Some("1".as_ref()))
        {
            crate::platforms::process::current_usage()
                .ok()
                .map(|usage| (usage, std::time::Instant::now()))
        } else {
            None
        };
        let mut input = Input {
            file: &mut file,
            calls: 0,
            largest: 0,
        };
        if !sha256_matches_any(&mut input, len..=len, pins)? {
            return Err(BAD.into());
        }
        #[cfg(feature = "keystore")]
        if let Some((before, start)) = sample
            && let Ok(after) = crate::platforms::process::current_usage()
        {
            let ticks = |u: &libc::rusage_info_v2| u.ri_user_time + u.ri_system_time;
            let [num, den] = after.timebase;
            let cpu = u128::from(ticks(&after.usage).saturating_sub(ticks(&before.usage)))
                * u128::from(num)
                / u128::from(den);
            let faults = match (before.task, after.task) {
                (Some(a), Some(b)) => i64::from(b.pti_faults) - i64::from(a.pti_faults),
                _ => -1,
            };
            let _ = io::Write::write_all(
                &mut io::stderr().lock(),
                format!(
                    "artifact-io {self:?} {len} {} {} {cpu} {faults} {}\n",
                    input.calls,
                    input.largest,
                    start.elapsed().as_nanos()
                )
                .as_bytes(),
            );
        }
        finish(path, file, &version)
    }
}

fn finish(path: &Path, mut file: File, version: &Metadata) -> io::Result<File> {
    same_version(version, &file.metadata()?)?;
    same_version(version, &path.symlink_metadata()?)?;
    use std::os::fd::AsFd;
    crate::platforms::fd_events::set_nonblocking(file.as_fd(), false)?;
    file.rewind()?;
    Ok(file)
}

struct Input<'a> {
    file: &'a mut File,
    calls: u64,
    largest: usize,
}
impl Read for Input<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        self.largest = self.largest.max(out.len());
        self.file.read(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::algorithms::digest::sha256_hex;
    use std::{fs, os::unix::fs::symlink};

    fn fixture(test: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
        let mut nonce = [0; 16];
        crate::platforms::process::entropy(&mut nonce)?;
        let dir =
            std::env::temp_dir().join(format!("worker-file-{:x}", u128::from_ne_bytes(nonce)));
        fs::create_dir(&dir)?;
        let result = test(&dir.join("archive"));
        fs::remove_dir_all(dir)?;
        result
    }

    #[test]
    fn alternatives_require_exact_size_eof_and_rewind() -> io::Result<()> {
        fixture(|path| {
            for size in [0usize, 1, 65535, 65536, 65537, 262145] {
                let bytes = vec![71u8; size];
                let digest = sha256_hex(&bytes);
                let pins = [sha256_hex(b"alternate"), digest.clone()];
                let len = size as u64;
                fs::write(path, &bytes)?;
                let mut file = Artifact::Apex.open_with(path, &[&pins[0], &pins[1]], len..=len)?;
                assert_eq!(file.stream_position()?, 0);
                let mut actual = Vec::new();
                file.read_to_end(&mut actual)?;
                assert_eq!(actual, bytes);
                assert!(Artifact::Library.open_with(path, &[], 0..=len).is_err());
                assert!(
                    Artifact::Classpath
                        .open_with(path, &[&digest], len + 1..=len + 1)
                        .is_err()
                );
                fs::write(path, [bytes.as_slice(), b"x"].concat())?;
                assert!(Artifact::Apex.open(path, &digest).is_err());
                if size > 0 {
                    fs::write(path, &bytes[..size - 1])?;
                    assert!(Artifact::Apex.open(path, &digest).is_err());
                }
            }
            Ok(())
        })
    }

    #[test]
    fn a_group_keeps_the_order_and_refuses_only_the_bad_files() -> io::Result<()> {
        fixture(|path| {
            assert!(Artifact::Library.open_all(&[]).is_empty());
            let contents: Vec<_> = (0..23usize).map(|n| vec![n as u8; n * 9001]).collect();
            let digests: Vec<_> = contents.iter().map(|bytes| sha256_hex(bytes)).collect();
            let files: Vec<_> = digests
                .iter()
                .enumerate()
                .map(|(n, digest)| (path.with_extension(n.to_string()), digest.as_str()))
                .collect();
            for ((path, _), bytes) in files.iter().zip(&contents) {
                fs::write(path, bytes)?;
            }
            fs::write(&files[7].0, b"changed")?;
            fs::remove_file(&files[11].0)?;
            fs::remove_file(&files[13].0)?;
            symlink(&files[12].0, &files[13].0)?;
            let opened = Artifact::Library.open_all(&files);
            assert_eq!(opened.len(), files.len());
            for (n, file) in opened.into_iter().enumerate() {
                match n {
                    7 => assert_eq!(file.unwrap_err().kind(), BAD),
                    11 => assert_eq!(file.unwrap_err().kind(), io::ErrorKind::NotFound),
                    13 => assert!(file.is_err()),
                    _ => {
                        let mut bytes = Vec::new();
                        file?.read_to_end(&mut bytes)?;
                        assert_eq!(bytes, contents[n], "{n}");
                    }
                }
            }
            Ok(())
        })
    }

    #[test]
    fn descriptor_survives_rename_but_inflight_updates_are_refused() -> io::Result<()> {
        fixture(|path| {
            fs::write(path, b"original")?;
            let mut retained = Artifact::Library.open(path, &sha256_hex(b"original"))?;
            let version = retained.metadata()?;
            fs::rename(path, path.with_extension("previous"))?;
            fs::write(path, b"original")?;
            assert!(finish(path, retained.try_clone()?, &version).is_err());
            fs::write(path, b"modified")?;
            let mut old = Vec::new();
            retained.read_to_end(&mut old)?;
            assert_eq!(old, b"original");
            for update in [b"short".as_slice(), b"changed!", b"extended entry"] {
                fs::write(path, b"original")?;
                let file = File::open(path)?;
                let version = file.metadata()?;
                fs::write(path, update)?;
                file.set_modified(version.modified()?)?;
                assert!(finish(path, file, &version).is_err());
            }
            let alias = path.with_extension("alias");
            symlink(path, &alias)?;
            assert!(
                Artifact::Snapshot
                    .open(&alias, &sha256_hex(b"extended entry"))
                    .is_err()
            );
            assert!(
                Artifact::Asset
                    .open(path.parent().unwrap(), &sha256_hex(b""))
                    .is_err()
            );
            Ok(())
        })
    }

    #[test]
    fn independent_read_only_acquisitions_keep_their_verified_version() -> io::Result<()> {
        use std::{io::Write, os::unix::fs::MetadataExt};

        fixture(|path| {
            fs::write(path, b"original")?;
            let digest = sha256_hex(b"original");
            let mut first = Artifact::Classpath.open(path, &digest)?;
            let mut second = Artifact::Classpath.open(path, &digest)?;
            let version = first.metadata()?;
            let identity = |m: &Metadata| (m.dev(), m.ino());
            assert_eq!(identity(&version), identity(&second.metadata()?));
            let mut prefix = [0; 2];
            first.read_exact(&mut prefix)?;
            assert_eq!(&prefix, b"or");
            assert_eq!(second.stream_position()?, 0);
            assert!(first.write_all(b"x").is_err());

            fs::rename(path, path.with_extension("previous"))?;
            fs::write(path, b"replacement")?;
            assert!(Artifact::Classpath.open(path, &digest).is_err());
            let replacement = Artifact::Classpath.open(path, &sha256_hex(b"replacement"))?;
            assert_ne!(identity(&version), identity(&replacement.metadata()?));
            drop(first);
            let mut content = Vec::new();
            second.read_to_end(&mut content)?;
            assert_eq!(content, b"original");

            let replacement = File::open(path)?;
            let version = replacement.metadata()?;
            fs::hard_link(path, path.with_extension("linked"))?;
            assert!(finish(path, replacement, &version).is_err());
            Ok(())
        })
    }

    #[test]
    fn large_input_requests_at_most_one_block_and_checks_last_byte() -> io::Result<()> {
        fixture(|path| {
            let mut bytes = vec![5u8; 4 * 65536 + 1];
            let digest = sha256_hex(&bytes);
            *bytes.last_mut().unwrap() = 6;
            fs::write(path, &bytes)?;
            let mut file = File::open(path)?;
            let mut input = Input {
                file: &mut file,
                largest: 0,
                calls: 0,
            };
            assert!(!sha256_matches_any(&mut input, 0..=u64::MAX, &[&digest])?);
            assert_eq!(input.largest, 65536);
            assert!(input.calls >= 6);
            Ok(())
        })
    }
}
