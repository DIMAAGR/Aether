/* The androidfw proof admits ordinary, fully captured APK files. */
#include <errno.h>
#include <limits.h>
#include <linux/incrementalfs.h>
#include <stdbool.h>
#include <sys/vfs.h>

bool IncFs_IsIncFsFd(int fd) {
    struct statfs filesystem;
    if (fstatfs(fd, &filesystem) < 0) {
        return false;
    }
    return (unsigned long)filesystem.f_type == INCFS_MAGIC_NUMBER;
}

int IncFs_IsFullyLoaded(int fd) {
    struct statfs filesystem;
    if (fstatfs(fd, &filesystem) < 0) {
        return -errno;
    }
    return (unsigned long)filesystem.f_type == INCFS_MAGIC_NUMBER ? -EOPNOTSUPP : -ENOTTY;
}
