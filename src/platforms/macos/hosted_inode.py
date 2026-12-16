"""Read the Android identity attached to a hosted inode on Darwin."""
import ctypes
import errno
import os

_get = ctypes.CDLL(None, use_errno=True).getxattr
_get.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t,
                 ctypes.c_uint32, ctypes.c_int]
_get.restype = ctypes.c_ssize_t
_XATTR_NOFOLLOW = 1


def inode_identity(path):
    # Each caller owns its buffer through the synchronous call. Darwin rejects
    # undersized buffers. Keep every byte, including any unexpected whitespace.
    data = ctypes.create_string_buffer(1024)
    name = os.fsencode(path)
    if b"\0" in name:
        raise ValueError("embedded NUL in inode path")
    length = _get(name, b"aether.android.inode", data, len(data), 0, _XATTR_NOFOLLOW)
    if length <= 0:
        raise OSError(ctypes.get_errno() if length < 0 else errno.EINVAL,
                      "missing or invalid Android inode metadata", name)
    return data.raw[:length]
