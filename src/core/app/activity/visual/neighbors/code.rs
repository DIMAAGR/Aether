//! The worker uses this endpoint only for code visible to its session.
use crate::core::constants::units::KIB;
use crate::core::constants::android::apk::BASE_APK;
use super::*;

impl CodeServer {
    /// Serves on-demand read-only requests for the verified `base.apk` of a
    /// visible neighbor, and for its libraries, until the worker closes its
    /// end of `stream`.
    pub(in crate::core::app::activity) fn serve(&self, mut stream: UnixStream) -> io::Result<()> {
        let shared = Arc::clone(&self.0);
        std::thread::Builder::new()
            .name("neighbor-code".into())
            .stack_size(256 * KIB as usize)
            .spawn(move || {
                let mut len_buf = [0u8; 2];
                let mut path_buf = vec![0u8; 512];
                while stream.read_exact(&mut len_buf).is_ok() {
                    let len = u16::from_le_bytes(len_buf) as usize;
                    if len == 0 || len > path_buf.len() {
                        let _ = stream.write_all(&[0]);
                        continue;
                    }
                    if stream.read_exact(&mut path_buf[..len]).is_err() {
                        break;
                    }
                    let Ok(guest_path) = std::str::from_utf8(&path_buf[..len]) else {
                        let _ = stream.write_all(&[0]);
                        continue;
                    };
                    let opened = open_neighbor_node(&shared, guest_path);
                    match opened {
                        Ok(Some(node)) => {
                            let (file, late) = match &node {
                                Node::Plain(file) => (file, &[][..]),
                                Node::Library(library) => (&library.file, &library.late[..]),
                            };
                            if stream.write_all(&[1]).is_err()
                                || stream.write_all(late).is_err()
                                || unix_rights::send_marked_file(stream.as_fd(), file).is_err()
                            {
                                break;
                            }
                        }
                        Ok(None) => {
                            if stream.write_all(&[0]).is_err() {
                                break;
                            }
                        }
                        Err(error) => {
                            eprintln!("neighbors: code {guest_path}: {error}");
                            if stream.write_all(&[0]).is_err() {
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(())
    }
}

enum Node {
    Plain(File),
    Library(Arc<Library>),
}

/// `base.apk`, or what the installer of Android leaves in `lib` beside it.
fn open_neighbor_node(shared: &Arc<Shared>, path: &str) -> io::Result<Option<Node>> {
    let Some((directory, inside)) = (path.match_indices('/').nth(4))
        .map(|(at, _)| (&path[..at], &path[at + 1..]))
        .filter(|(_, inside)| *inside != BASE_APK)
    else {
        let Some(other) = visible_neighbor(shared, path)? else {
            return Ok(None);
        };
        return Ok(verified_code(&other)?.map(Node::Plain));
    };
    let base = format!("{directory}/base.apk");
    let Some(package) = parse_neighbor_code_path(&base) else {
        return Ok(None);
    };
    if let "lib" | "lib/arm64" = inside {
        // The linker only looks for names in it, which come one by one.
        if visible_neighbor(shared, &base)?.is_none() {
            return Ok(None);
        }
        let parent = File::open(crate::platforms::memory::file::temporary_directory()?)?;
        let name = format!("aether-{:032x}", container::random()?);
        private_files::make_directory(&parent, name.as_bytes())?;
        let empty = private_files::open_directory(&parent, name.as_bytes());
        private_files::remove_directory(&parent, name.as_bytes())?;
        return Ok(Some(Node::Plain(empty?)));
    }
    let Some(name) = inside.strip_prefix("lib/arm64/").filter(|name| {
        name.len() > 3
            && name.ends_with(".so")
            && (name.bytes()).all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    }) else {
        return Ok(None);
    };
    // Whether the other is still seen is asked each time, after the lock of
    // the opened ones, and its file read again only for a new library.
    let key = (package.to_owned(), name.to_owned());
    let opened = shared.state().libraries.get(&key).cloned();
    let Some(other) = visible_neighbor(shared, &base)? else {
        return Ok(None);
    };
    if let Some(library) = opened {
        return Ok(Some(Node::Library(library)));
    }
    let Some(apk) = verified_code(&other)? else {
        return Ok(None);
    };
    let entry = format!("lib/arm64-v8a/{name}");
    let Some(library) = crate::shared::codecs::zip::ZipArchive::peek(&apk, &entry, LIBRARY_LIMIT)?
    else {
        return Ok(None);
    };
    let (library, late) = package::loadable_library(library);
    let mut place = [0; 24];
    if let Some(late) = late {
        for (at, value) in [late.offset, late.size, late.data].into_iter().enumerate() {
            place[at * 8..][..8].copy_from_slice(&value.to_le_bytes());
        }
    }
    let directory = File::open(crate::platforms::memory::file::temporary_directory()?)?;
    let library = Arc::new(Library {
        file: private_files::readonly_snapshot(&directory, &library)?,
        late: place,
    });
    let mut state = shared.state();
    Ok(Some(Node::Library(state.libraries.entry(key).or_insert(library).clone())))
}

pub(super) fn parse_neighbor_code_path(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/data/app/~~")?;
    let (outer, rest) = rest.split_once('/')?;
    if outer.is_empty() || outer.contains("..") {
        return None;
    }
    let (inner, tail) = rest.split_once('/')?;
    if tail != BASE_APK || inner.contains("..") {
        return None;
    }
    let (pkg, slot) = inner.split_once('-')?;
    if pkg.is_empty()
        || slot.is_empty()
        || !pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
    {
        return None;
    }
    Some(pkg)
}

pub(super) fn neighbor_code_dir(other: &Known) -> io::Result<String> {
    if other.has_runtime {
        Ok(recorded(other)?.package.code_path)
    } else {
        let first: &[u8; 16] = other.digest[..16].try_into().expect("32-byte digest");
        let second: &[u8; 16] = other.digest[16..].try_into().expect("32-byte digest");
        Ok(app_info::code_path(&other.package, first, second))
    }
}

/// The app whose `base.apk` this is, while the app of the session sees it.
fn visible_neighbor(shared: &Arc<Shared>, guest_path: &str) -> io::Result<Option<Arc<Known>>> {
    let Some(pkg) = parse_neighbor_code_path(guest_path) else {
        return Ok(None);
    };
    let own = shared.own()?;
    if pkg == own.package {
        return Ok(None);
    }
    let Some(other) = shared.app(pkg)? else {
        return Ok(None);
    };
    let allowed =
        shared.state().callers.contains(pkg) || shared.sees(&own, &other)?;
    if !allowed {
        return Ok(None);
    }
    let expected = format!("{}/base.apk", neighbor_code_dir(&other)?);
    Ok((guest_path == expected).then_some(other))
}

/// The `base.apk` of an app that `visible_neighbor` has just returned, with
/// the bytes that were verified when it became known.
fn verified_code(other: &Known) -> io::Result<Option<File>> {
    use std::io::{Seek, SeekFrom};
    use std::os::unix::fs::MetadataExt;
    let mut file = container::base_file(&other.package)?;
    let before = file.metadata()?;
    if !before.is_file() || before.nlink() != 1 || before.len() > SOURCE_LIMIT {
        return Ok(None);
    }
    let actual = crate::shared::algorithms::digest::sha256_stream(&file, SOURCE_LIMIT)?;
    file.seek(SeekFrom::Start(0))?;
    private_files::same_version(&before, &file.metadata()?)?;
    if actual != other.digest {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(Some(file))
}
