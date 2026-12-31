use std::{fs::File, io};

/// Open for reading without following a final symlink or waiting for a FIFO writer.
/// Parent components resolve normally. Callers check the opened object and own
/// any later change to the nonblocking flag.
pub(crate) fn open_read_nofollow_nonblock(path: impl AsRef<std::path::Path>) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

/// Open an existing directory for reading. Parent components resolve normally,
/// but the final component must itself be a directory. Callers check ownership.
pub(crate) fn open_directory_nofollow(path: impl AsRef<std::path::Path>) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}
